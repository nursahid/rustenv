//! Query penyimpanan memori percakapan, log eksekusi, dan antrean job.

use anyhow::Result;
use serde::Serialize;
use sqlx::{FromRow, SqlitePool};

#[derive(Clone)]
pub struct Repository {
    pool: SqlitePool,
}

/// Satu baris `execution_logs`.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ExecutionLog {
    pub id: i64,
    pub workflow_name: String,
    pub trigger_type: String,
    pub status: String,
    pub session_id: Option<String>,
    pub input_payload: Option<String>,
    pub output_result: Option<String>,
    pub error_message: Option<String>,
    pub queued_at: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

/// Job yang diambil dari antrean oleh worker.
#[derive(Debug, Clone, FromRow)]
pub struct ClaimedJob {
    pub id: i64,
    pub workflow_name: String,
    pub trigger_type: String,
    pub session_id: Option<String>,
    pub input_payload: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct StoredMessage {
    pub role: String,
    pub content: String,
}

macro_rules! log_columns {
    () => {
        "id, workflow_name, trigger_type, status, session_id, input_payload, \
     output_result, error_message, CAST(queued_at AS TEXT) AS queued_at, \
     CAST(started_at AS TEXT) AS started_at, CAST(finished_at AS TEXT) AS finished_at"
    };
}

impl Repository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    // ---------- Sesi & memori ----------

    pub async fn ensure_session(&self, id: &str, workflow: &str) -> Result<()> {
        sqlx::query("INSERT OR IGNORE INTO sessions (id, workflow_name) VALUES (?, ?)")
            .bind(id)
            .bind(workflow)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn add_message(
        &self,
        session_id: &str,
        role: &str,
        content: &str,
        meta: Option<&serde_json::Value>,
    ) -> Result<()> {
        sqlx::query("INSERT INTO messages (session_id, role, content, meta) VALUES (?, ?, ?, ?)")
            .bind(session_id)
            .bind(role)
            .bind(content)
            .bind(meta.map(|m| m.to_string()))
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Riwayat percakapan (hanya pesan user & jawaban akhir assistant) untuk memori agen.
    /// Pesan tool dan langkah perantara tidak dimuat agar urutan tool call tetap valid.
    pub async fn conversation_history(
        &self,
        session_id: &str,
        limit: i64,
    ) -> Result<Vec<StoredMessage>> {
        let mut rows: Vec<StoredMessage> = sqlx::query_as(
            "SELECT role, content FROM messages
             WHERE session_id = ? AND role IN ('user', 'assistant') AND meta IS NULL AND content <> ''
             ORDER BY id DESC LIMIT ?",
        )
        .bind(session_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        rows.reverse();
        Ok(rows)
    }

    pub async fn session_messages(&self, session_id: &str) -> Result<Vec<serde_json::Value>> {
        let rows: Vec<(String, String, Option<String>, String)> = sqlx::query_as(
            "SELECT role, content, meta, CAST(created_at AS TEXT) FROM messages
             WHERE session_id = ? ORDER BY id",
        )
        .bind(session_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(role, content, meta, at)| {
                serde_json::json!({
                    "role": role,
                    "content": content,
                    "meta": meta.and_then(|m| serde_json::from_str::<serde_json::Value>(&m).ok()),
                    "created_at": at,
                })
            })
            .collect())
    }

    // ---------- Antrean job & log eksekusi ----------

    pub async fn enqueue(
        &self,
        workflow: &str,
        trigger: &str,
        session_id: Option<&str>,
        input: &str,
    ) -> Result<i64> {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO execution_logs (workflow_name, trigger_type, status, session_id, input_payload)
             VALUES (?, ?, 'queued', ?, ?) RETURNING id",
        )
        .bind(workflow)
        .bind(trigger)
        .bind(session_id)
        .bind(input)
        .fetch_one(&self.pool)
        .await?;
        Ok(id)
    }

    /// Mengambil satu job `queued` tertua secara atomik dan menandainya `running`.
    pub async fn claim_next(&self) -> Result<Option<ClaimedJob>> {
        let job = sqlx::query_as(
            "UPDATE execution_logs
             SET status = 'running', started_at = CURRENT_TIMESTAMP
             WHERE id = (SELECT id FROM execution_logs WHERE status = 'queued' ORDER BY id LIMIT 1)
               AND status = 'queued'
             RETURNING id, workflow_name, trigger_type, session_id, input_payload",
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(job)
    }

    pub async fn set_session(&self, job_id: i64, session_id: &str) -> Result<()> {
        sqlx::query("UPDATE execution_logs SET session_id = ? WHERE id = ?")
            .bind(session_id)
            .bind(job_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn finish(
        &self,
        job_id: i64,
        outcome: &std::result::Result<String, String>,
    ) -> Result<()> {
        let (status, output, error) = match outcome {
            Ok(out) => ("success", Some(out.as_str()), None),
            Err(err) => ("failed", None, Some(err.as_str())),
        };
        sqlx::query(
            "UPDATE execution_logs
             SET status = ?, output_result = ?, error_message = ?, finished_at = CURRENT_TIMESTAMP
             WHERE id = ?",
        )
        .bind(status)
        .bind(output)
        .bind(error)
        .bind(job_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Dipanggil saat start: job yang masih `running` berarti terputus oleh restart.
    /// Tidak dijalankan ulang otomatis karena tool mungkin sudah menimbulkan efek samping.
    pub async fn fail_interrupted(&self) -> Result<u64> {
        let res = sqlx::query(
            "UPDATE execution_logs
             SET status = 'failed', error_message = 'terputus karena aplikasi berhenti/restart',
                 finished_at = CURRENT_TIMESTAMP
             WHERE status = 'running'",
        )
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected())
    }

    pub async fn get_log(&self, id: i64) -> Result<Option<ExecutionLog>> {
        const SQL: &str = concat!(
            "SELECT ",
            log_columns!(),
            " FROM execution_logs WHERE id = ?"
        );
        Ok(sqlx::query_as(SQL)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?)
    }

    pub async fn recent_logs(
        &self,
        workflow: Option<&str>,
        limit: i64,
    ) -> Result<Vec<ExecutionLog>> {
        const SQL: &str = concat!(
            "SELECT ",
            log_columns!(),
            " FROM execution_logs WHERE (?1 IS NULL OR workflow_name = ?1) ORDER BY id DESC LIMIT ?2"
        );
        Ok(sqlx::query_as(SQL)
            .bind(workflow)
            .bind(limit)
            .fetch_all(&self.pool)
            .await?)
    }

    pub async fn ping(&self) -> Result<()> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn repo() -> Repository {
        Repository::new(crate::db::connect("sqlite::memory:").await.unwrap())
    }

    #[tokio::test]
    async fn queue_roundtrip() {
        let r = repo().await;
        let a = r.enqueue("wf", "manual", None, "satu").await.unwrap();
        let b = r.enqueue("wf", "manual", None, "dua").await.unwrap();
        let j = r.claim_next().await.unwrap().unwrap();
        assert_eq!(j.id, a);
        r.finish(a, &Ok("ok".into())).await.unwrap();
        let j2 = r.claim_next().await.unwrap().unwrap();
        assert_eq!(j2.id, b);
        assert!(r.claim_next().await.unwrap().is_none());
        r.finish(b, &Err("gagal".into())).await.unwrap();
        let log = r.get_log(b).await.unwrap().unwrap();
        assert_eq!(log.status, "failed");
        assert_eq!(log.error_message.as_deref(), Some("gagal"));
        assert_eq!(r.recent_logs(Some("wf"), 10).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn history_skips_tool_messages() {
        let r = repo().await;
        r.ensure_session("s1", "wf").await.unwrap();
        r.add_message("s1", "user", "halo", None).await.unwrap();
        let meta = serde_json::json!({"tool_calls": []});
        r.add_message("s1", "assistant", "", Some(&meta))
            .await
            .unwrap();
        r.add_message(
            "s1",
            "tool",
            "hasil",
            Some(&serde_json::json!({"tool_call_id": "1"})),
        )
        .await
        .unwrap();
        r.add_message("s1", "assistant", "jawaban", None)
            .await
            .unwrap();
        let h = r.conversation_history("s1", 10).await.unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!(h[1].content, "jawaban");
    }

    #[tokio::test]
    async fn interrupted_jobs_marked_failed() {
        let r = repo().await;
        r.enqueue("wf", "cron", None, "").await.unwrap();
        r.claim_next().await.unwrap();
        assert_eq!(r.fail_interrupted().await.unwrap(), 1);
    }
}
