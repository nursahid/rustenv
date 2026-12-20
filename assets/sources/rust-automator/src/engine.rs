//! Workflow engine: antrean job persisten (tabel `execution_logs`) dan worker yang
//! menjalankan agent dengan batas konkurensi.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, bail};
use serde::Serialize;
use tokio::sync::{Mutex, Notify, Semaphore, oneshot};

use crate::config::{AppConfig, SessionMode, TriggerType};
use crate::db::Repository;
use crate::db::repository::ClaimedJob;
use crate::llm::agent_runner::AgentRunner;

#[derive(Debug, Clone, Serialize)]
pub struct JobResult {
    pub job_id: i64,
    pub status: &'static str,
    pub session_id: Option<String>,
    pub output: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct Engine {
    inner: Arc<Inner>,
}

struct Inner {
    cfg: Arc<AppConfig>,
    repo: Repository,
    runner: AgentRunner,
    wake: Notify,
    waiters: Mutex<HashMap<i64, Vec<oneshot::Sender<JobResult>>>>,
    slots: Arc<Semaphore>,
}

impl Engine {
    pub fn new(cfg: Arc<AppConfig>, repo: Repository, runner: AgentRunner) -> Self {
        let slots = Arc::new(Semaphore::new(cfg.engine.max_concurrent_jobs));
        Self {
            inner: Arc::new(Inner {
                cfg,
                repo,
                runner,
                wake: Notify::new(),
                waiters: Mutex::new(HashMap::new()),
                slots,
            }),
        }
    }

    pub fn config(&self) -> &AppConfig {
        &self.inner.cfg
    }

    pub fn repo(&self) -> &Repository {
        &self.inner.repo
    }

    pub fn runner(&self) -> &AgentRunner {
        &self.inner.runner
    }

    /// Memasukkan job ke antrean. Mengembalikan id job (= id baris execution_logs).
    pub async fn submit(
        &self,
        workflow: &str,
        trigger: TriggerType,
        session_id: Option<&str>,
        input: &str,
    ) -> Result<i64> {
        let Some(wf) = self.inner.cfg.workflows.iter().find(|w| w.name == workflow) else {
            bail!("workflow '{workflow}' tidak ditemukan");
        };
        if !wf.enabled {
            bail!("workflow '{workflow}' sedang dinonaktifkan (enabled = false)");
        }
        let id = self
            .inner
            .repo
            .enqueue(workflow, trigger.as_str(), session_id, input)
            .await?;
        tracing::info!(
            job_id = id,
            workflow,
            trigger = trigger.as_str(),
            "job masuk antrean"
        );
        self.inner.wake.notify_one();
        Ok(id)
    }

    /// Menunggu job selesai (dipakai webhook `?wait=true` dan CLI `run`).
    pub async fn wait(&self, job_id: i64, timeout: Duration) -> Result<JobResult> {
        let (tx, rx) = oneshot::channel();
        self.inner
            .waiters
            .lock()
            .await
            .entry(job_id)
            .or_default()
            .push(tx);
        // Job mungkin sudah selesai sebelum waiter terdaftar.
        if let Some(log) = self.inner.repo.get_log(job_id).await?
            && matches!(log.status.as_str(), "success" | "failed")
        {
            self.inner.waiters.lock().await.remove(&job_id);
            return Ok(JobResult {
                job_id,
                status: if log.status == "success" {
                    "success"
                } else {
                    "failed"
                },
                session_id: log.session_id,
                output: log.output_result,
                error: log.error_message,
            });
        }
        match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(r)) => Ok(r),
            Ok(Err(_)) => bail!("worker berhenti sebelum job selesai"),
            Err(_) => bail!(
                "job {job_id} belum selesai setelah {}s (masih berjalan di latar)",
                timeout.as_secs()
            ),
        }
    }

    /// Loop worker: mengambil job dari antrean selama slot konkurensi tersedia.
    pub async fn run_worker(self, shutdown: shutdown::Token) {
        let interrupted = self.inner.repo.fail_interrupted().await.unwrap_or(0);
        if interrupted > 0 {
            tracing::warn!(
                interrupted,
                "job yang terputus saat shutdown sebelumnya ditandai gagal"
            );
        }
        loop {
            let permit = tokio::select! {
                p = self.inner.slots.clone().acquire_owned() => p.expect("semaphore ditutup"),
                _ = shutdown.cancelled() => break,
            };
            match self.inner.repo.claim_next().await {
                Ok(Some(job)) => {
                    let engine = self.clone();
                    tokio::spawn(async move {
                        engine.execute(job).await;
                        drop(permit);
                        engine.inner.wake.notify_one();
                    });
                    continue;
                }
                Ok(None) => drop(permit),
                Err(e) => {
                    drop(permit);
                    tracing::error!(error = %e, "gagal membaca antrean job");
                }
            }
            tokio::select! {
                _ = self.inner.wake.notified() => {}
                _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                _ = shutdown.cancelled() => break,
            }
        }
        // Tunggu job yang sedang berjalan selesai (maks 30 detik).
        let total = self.inner.cfg.engine.max_concurrent_jobs as u32;
        let _ = tokio::time::timeout(
            Duration::from_secs(30),
            self.inner.slots.acquire_many(total),
        )
        .await;
        tracing::info!("worker berhenti");
    }

    async fn execute(&self, job: ClaimedJob) {
        let started = std::time::Instant::now();
        let result = self.execute_inner(&job).await;
        let (outcome, session_id) = match result {
            Ok((out, sid)) => (Ok(out), Some(sid)),
            Err((e, sid)) => (Err(e), sid),
        };
        if let Err(e) = self.inner.repo.finish(job.id, &outcome).await {
            tracing::error!(job_id = job.id, error = %e, "gagal menyimpan hasil job");
        }
        match &outcome {
            Ok(_) => {
                tracing::info!(job_id = job.id, workflow = %job.workflow_name, secs = started.elapsed().as_secs_f32(), "job sukses")
            }
            Err(e) => {
                tracing::error!(job_id = job.id, workflow = %job.workflow_name, error = %e, "job gagal")
            }
        }
        let result = JobResult {
            job_id: job.id,
            status: if outcome.is_ok() { "success" } else { "failed" },
            session_id,
            output: outcome.as_ref().ok().cloned(),
            error: outcome.err(),
        };
        if let Some(waiters) = self.inner.waiters.lock().await.remove(&job.id) {
            for w in waiters {
                let _ = w.send(result.clone());
            }
        }
    }

    async fn execute_inner(
        &self,
        job: &ClaimedJob,
    ) -> std::result::Result<(String, String), (String, Option<String>)> {
        let Some(wf) = self.inner.cfg.workflow(&job.workflow_name) else {
            return Err((
                format!(
                    "workflow '{}' tidak lagi ada di konfigurasi",
                    job.workflow_name
                ),
                None,
            ));
        };
        let session_id = match (&job.session_id, wf.cfg.session) {
            (Some(s), _) => s.clone(),
            (None, SessionMode::Persistent) => format!("wf-{}", wf.cfg.name),
            (None, SessionMode::PerRun) => uuid::Uuid::new_v4().to_string(),
        };
        if let Err(e) = self.inner.repo.set_session(job.id, &session_id).await {
            return Err((e.to_string(), Some(session_id)));
        }
        let input = job.input_payload.clone().unwrap_or_default();
        tracing::info!(job_id = job.id, workflow = %wf.cfg.name, trigger = %job.trigger_type, session = %session_id, "menjalankan job");
        match self.inner.runner.run(&wf, &session_id, &input).await {
            Ok(outcome) => {
                if let Some(p) = &outcome.saved_to {
                    tracing::info!(job_id = job.id, path = %p, "hasil disimpan");
                }
                Ok((outcome.output, session_id))
            }
            Err(e) => Err((format!("{e:#}"), Some(session_id))),
        }
    }
}

/// Token shutdown sederhana berbasis `tokio::sync::watch` (tanpa dependensi tambahan).
pub mod shutdown {
    use tokio::sync::watch;

    #[derive(Clone)]
    pub struct Token(watch::Receiver<bool>);

    pub struct Trigger(watch::Sender<bool>);

    pub fn channel() -> (Trigger, Token) {
        let (tx, rx) = watch::channel(false);
        (Trigger(tx), Token(rx))
    }

    impl Trigger {
        pub fn fire(&self) {
            let _ = self.0.send(true);
        }
    }

    impl Token {
        pub async fn cancelled(&self) {
            let mut rx = self.0.clone();
            while !*rx.borrow_and_update() {
                if rx.changed().await.is_err() {
                    return;
                }
            }
        }
        pub fn is_cancelled(&self) -> bool {
            *self.0.borrow()
        }
    }
}
