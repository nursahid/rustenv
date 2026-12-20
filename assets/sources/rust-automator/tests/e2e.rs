//! Uji end-to-end dengan server LLM tiruan (kompatibel OpenAI) — tanpa model sungguhan.
//! Alur: webhook → antrean → agent → tool call (tulis file) → jawaban akhir → log DB.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::{Json, Router, routing::post};
use serde_json::{Value, json};

use rust_automator::app::App;
use rust_automator::config::AppConfig;
use rust_automator::engine::shutdown;
use rust_automator::triggers;

/// LLM tiruan: bila belum ada hasil tool di percakapan → minta tool `local_file_writer`;
/// bila sudah → kembalikan jawaban akhir yang memuat isi hasil tool.
async fn spawn_mock_llm(calls: Arc<AtomicUsize>) -> String {
    let app = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(body): Json<Value>| {
            let calls = calls.clone();
            async move {
                calls.fetch_add(1, Ordering::SeqCst);
                let msgs = body["messages"].as_array().cloned().unwrap_or_default();
                let tool_result = msgs.iter().rev().find(|m| m["role"] == "tool");
                let has_tools = body.get("tools").is_some();
                let message = match tool_result {
                    None if has_tools => json!({
                        "role": "assistant",
                        "content": "",
                        "tool_calls": [{
                            "id": "call_1",
                            "type": "function",
                            "function": {
                                "name": "local_file_writer",
                                "arguments": "{\"path\":\"hasil/ringkasan.md\",\"content\":\"# Ringkasan\\n- poin 1\"}"
                            }
                        }]
                    }),
                    Some(t) => json!({
                        "role": "assistant",
                        "content": format!("<think>internal</think>Selesai. Tool: {}", t["content"].as_str().unwrap_or(""))
                    }),
                    None => {
                        let last = msgs.last().and_then(|m| m["content"].as_str()).unwrap_or("");
                        json!({"role": "assistant", "content": format!("echo: {last}")})
                    }
                };
                Json(json!({"choices": [{"index": 0, "message": message, "finish_reason": "stop"}]}))
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn webhook_to_tool_call_to_answer() {
    let calls = Arc::new(AtomicUsize::new(0));
    let llm_url = spawn_mock_llm(calls.clone()).await;
    let tmp = std::env::temp_dir().join(format!("ra-e2e-{}", uuid::Uuid::new_v4()));
    let sandbox = tmp.join("ws");
    let inbox = tmp.join("inbox");
    let port = free_port();

    let toml = format!(
        r#"
[llm]
provider = "openai"
base_url = "{llm_url}"
model = "mock"

[server]
bind = "127.0.0.1:{port}"

[sandbox]
allowed_paths = ["{sandbox}"]

[[workflows]]
name = "tulis"
trigger = "webhook"
system_prompt = "Tulis ringkasan."
tools = ["local_file_writer"]

[[workflows]]
name = "chat"
trigger = "webhook"
system_prompt = "Asisten."
tools = []
session = "persistent"

[[workflows]]
name = "inbox"
trigger = "file_watch"
watch_path = "{inbox}"
archive_path = "{inbox}/selesai"
system_prompt = "Ringkas file."
tools = []
output_dir = "{out}"
"#,
        sandbox = sandbox.display().to_string().replace('\\', "/"),
        inbox = inbox.display().to_string().replace('\\', "/"),
        out = tmp.join("out").display().to_string().replace('\\', "/"),
    );
    let mut cfg = AppConfig::from_toml_str(&toml).unwrap();
    cfg.env.webhook_token = Some("rahasia".into());

    let App { engine, .. } = App::build(cfg).await.unwrap();
    let (trigger, token) = shutdown::channel();
    tokio::spawn(engine.clone().run_worker(token.clone()));
    tokio::spawn(triggers::run_all(engine.clone(), token.clone()));
    tokio::time::sleep(Duration::from_millis(300)).await;

    let http = reqwest::Client::new();
    let base = format!("http://127.0.0.1:{port}");

    // 1. Tanpa token → 401
    let r = http
        .post(format!("{base}/webhook/tulis"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);

    // 2. Health tanpa token
    let r: Value = http
        .get(format!("{base}/health"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(r["status"], "ok");

    // 3. Webhook dengan tool call, tunggu hasil
    let r = http
        .post(format!("{base}/webhook/tulis?wait=true"))
        .bearer_auth("rahasia")
        .json(&json!({"message": "ringkas ini"}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let body: Value = r.json().await.unwrap();
    assert_eq!(body["status"], "success", "{body}");
    let out = body["output"].as_str().unwrap();
    assert!(
        out.starts_with("Selesai."),
        "think block harus dibuang: {out}"
    );
    assert!(out.contains("\"ok\":true"));
    let written = std::fs::read_to_string(sandbox.join("hasil/ringkasan.md")).unwrap();
    assert!(written.contains("poin 1"));

    // 4. Riwayat sesi menyimpan pesan user, assistant (tool call), tool, assistant akhir
    let sid = body["session_id"].as_str().unwrap();
    let s: Value = http
        .get(format!("{base}/api/sessions/{sid}/messages"))
        .bearer_auth("rahasia")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let roles: Vec<&str> = s["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["role"].as_str().unwrap())
        .collect();
    assert_eq!(roles, ["user", "assistant", "tool", "assistant"]);

    // 5. Mode async → 202 + status_url
    let r: Value = http
        .post(format!("{base}/webhook/chat"))
        .bearer_auth("rahasia")
        .body("halo pertama")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let job_id = r["job_id"].as_i64().unwrap();
    let res = engine.wait(job_id, Duration::from_secs(10)).await.unwrap();
    assert_eq!(res.output.as_deref(), Some("echo: halo pertama"));
    assert_eq!(res.session_id.as_deref(), Some("wf-chat"));

    // 6. Workflow tidak dikenal → 404
    let r = http
        .post(format!("{base}/webhook/tidak_ada"))
        .bearer_auth("rahasia")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404);

    // 7. File watcher: file baru di inbox → job → output_dir + file diarsipkan
    std::fs::write(inbox.join("catatan.txt"), "isi catatan rapat").unwrap();
    let mut found = None;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let logs = engine.repo().recent_logs(Some("inbox"), 5).await.unwrap();
        if let Some(l) = logs.iter().find(|l| l.status == "success") {
            found = Some(l.clone());
            break;
        }
    }
    let log = found.expect("job file_watch tidak selesai");
    assert_eq!(log.trigger_type, "file_watch");
    assert!(log.input_payload.unwrap().contains("isi catatan rapat"));
    assert!(inbox.join("selesai/catatan.txt").exists());
    assert!(!inbox.join("catatan.txt").exists());
    let outs: Vec<_> = std::fs::read_dir(tmp.join("out")).unwrap().collect();
    assert_eq!(outs.len(), 1);

    // 8. API jobs
    let jobs: Value = http
        .get(format!("{base}/api/jobs?limit=10"))
        .bearer_auth("rahasia")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(jobs["jobs"].as_array().unwrap().len(), 3);

    trigger.fire();
    tokio::time::sleep(Duration::from_millis(200)).await;
    std::fs::remove_dir_all(&tmp).ok();
}
