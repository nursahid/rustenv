//! Server HTTP (Axum): `POST /webhook/{workflow_id}` + API status job, dilindungi Bearer token.

use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::config::TriggerType;
use crate::engine::Engine;

#[derive(Clone)]
pub struct HttpState {
    pub engine: Engine,
    pub token: Option<String>,
}

pub fn router(state: HttpState) -> Router {
    let protected = Router::new()
        .route("/webhook/{workflow_id}", post(trigger_workflow))
        .route("/api/workflows", get(list_workflows))
        .route("/api/tools", get(list_tools))
        .route("/api/jobs", get(list_jobs))
        .route("/api/jobs/{id}", get(get_job))
        .route("/api/sessions/{id}/messages", get(session_messages))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_token));

    Router::new()
        .route("/health", get(health))
        .merge(protected)
        .with_state(state)
}

// ---------------------------------------------------------------------------

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error": self.1}))).into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}"))
    }
}

type ApiResult<T> = Result<T, ApiError>;

/// Membandingkan token dalam waktu konstan agar tidak bocor lewat timing.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn require_token(State(state): State<HttpState>, req: Request, next: Next) -> Response {
    let Some(expected) = state.token.as_deref() else {
        return ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "WEBHOOK_TOKEN belum diatur di .env; endpoint terproteksi dinonaktifkan".into(),
        )
        .into_response();
    };
    let provided = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim);
    match provided {
        Some(t) if constant_time_eq(t.as_bytes(), expected.as_bytes()) => next.run(req).await,
        _ => ApiError(
            StatusCode::UNAUTHORIZED,
            "token tidak valid atau tidak ada (Authorization: Bearer <token>)".into(),
        )
        .into_response(),
    }
}

// ---------------------------------------------------------------------------

async fn health(State(state): State<HttpState>) -> Json<Value> {
    let db_ok = state.engine.repo().ping().await.is_ok();
    Json(json!({
        "status": if db_ok { "ok" } else { "degraded" },
        "version": env!("CARGO_PKG_VERSION"),
        "database": db_ok,
    }))
}

#[derive(Deserialize)]
struct TriggerQuery {
    /// Tunggu job selesai dan kembalikan hasilnya langsung.
    #[serde(default)]
    wait: bool,
    /// Batas waktu menunggu (detik), default 300.
    timeout: Option<u64>,
}

/// Mengubah body webhook menjadi pesan untuk agent.
/// Jika body JSON berisi `input`/`message`/`prompt` (string), itu yang dipakai;
/// selain itu seluruh payload diteruskan sebagai JSON.
fn extract_input(body: &[u8]) -> (String, Option<String>) {
    if body.is_empty() {
        return (
            "Workflow dipicu melalui webhook tanpa payload.".into(),
            None,
        );
    }
    match serde_json::from_slice::<Value>(body) {
        Ok(v) => {
            let session = v
                .get("session_id")
                .and_then(Value::as_str)
                .map(String::from);
            let text = ["input", "message", "prompt"]
                .iter()
                .find_map(|k| v.get(*k).and_then(Value::as_str))
                .map(String::from)
                .unwrap_or_else(|| {
                    format!(
                        "Payload webhook:\n```json\n{}\n```",
                        serde_json::to_string_pretty(&v).unwrap_or_default()
                    )
                });
            (text, session)
        }
        Err(_) => (String::from_utf8_lossy(body).to_string(), None),
    }
}

async fn trigger_workflow(
    State(state): State<HttpState>,
    Path(workflow_id): Path<String>,
    Query(q): Query<TriggerQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Response> {
    if state
        .engine
        .config()
        .workflows
        .iter()
        .all(|w| w.name != workflow_id)
    {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            format!("workflow '{workflow_id}' tidak ditemukan"),
        ));
    }
    let (input, body_session) = extract_input(&body);
    let session = headers
        .get("x-session-id")
        .and_then(|v| v.to_str().ok())
        .map(String::from)
        .or(body_session);
    if let Some(s) = &session
        && (s.len() > 128
            || !s
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.:".contains(c)))
    {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "session_id tidak valid".into(),
        ));
    }

    let job_id = state
        .engine
        .submit(
            &workflow_id,
            TriggerType::Webhook,
            session.as_deref(),
            &input,
        )
        .await
        .map_err(|e| ApiError(StatusCode::CONFLICT, format!("{e:#}")))?;

    if q.wait {
        let timeout = Duration::from_secs(q.timeout.unwrap_or(300).clamp(1, 3600));
        let result = state.engine.wait(job_id, timeout).await?;
        let code = if result.status == "success" {
            StatusCode::OK
        } else {
            StatusCode::UNPROCESSABLE_ENTITY
        };
        return Ok((code, Json(json!(result))).into_response());
    }
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({
            "job_id": job_id,
            "status": "queued",
            "status_url": format!("/api/jobs/{job_id}"),
        })),
    )
        .into_response())
}

async fn list_workflows(State(state): State<HttpState>) -> Json<Value> {
    let cfg = state.engine.config();
    let items: Vec<Value> = cfg
        .workflows
        .iter()
        .map(|w| {
            let r = cfg.resolve(w);
            json!({
                "name": w.name,
                "enabled": w.enabled,
                "trigger": w.trigger.as_str(),
                "schedule": w.schedule,
                "watch_path": w.watch_path,
                "model": r.model,
                "tools": r.tools,
            })
        })
        .collect();
    Json(json!({"workflows": items}))
}

async fn list_tools(State(state): State<HttpState>) -> Json<Value> {
    let reg = state.engine.runner().tools();
    Json(json!({"tools": reg.names(), "mcp_groups": reg.groups()}))
}

#[derive(Deserialize)]
struct JobsQuery {
    workflow: Option<String>,
    limit: Option<i64>,
}

async fn list_jobs(
    State(state): State<HttpState>,
    Query(q): Query<JobsQuery>,
) -> ApiResult<Json<Value>> {
    let logs = state
        .engine
        .repo()
        .recent_logs(q.workflow.as_deref(), q.limit.unwrap_or(50).clamp(1, 500))
        .await?;
    Ok(Json(json!({"jobs": logs})))
}

async fn get_job(State(state): State<HttpState>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    match state.engine.repo().get_log(id).await? {
        Some(log) => Ok(Json(json!(log))),
        None => Err(ApiError(
            StatusCode::NOT_FOUND,
            format!("job {id} tidak ditemukan"),
        )),
    }
}

async fn session_messages(
    State(state): State<HttpState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let msgs = state.engine.repo().session_messages(&id).await?;
    Ok(Json(json!({"session_id": id, "messages": msgs})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_compare() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
    }

    #[test]
    fn input_extraction() {
        assert_eq!(
            extract_input(br#"{"message":"halo","session_id":"s1"}"#),
            ("halo".into(), Some("s1".into()))
        );
        assert!(extract_input(br#"{"order":5}"#).0.contains("\"order\": 5"));
        assert_eq!(extract_input(b"teks biasa").0, "teks biasa");
    }
}
