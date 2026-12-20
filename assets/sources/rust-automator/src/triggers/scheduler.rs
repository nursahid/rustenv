//! Worker penjadwalan berbasis ekspresi cron (6 kolom: detik menit jam tgl bln hari), waktu lokal.

use anyhow::{Context, Result};
use tokio_cron_scheduler::{Job, JobScheduler};

use crate::config::TriggerType;
use crate::engine::Engine;

pub async fn start(engine: Engine) -> Result<Option<JobScheduler>> {
    let workflows: Vec<_> = engine
        .config()
        .workflows
        .iter()
        .filter(|w| w.enabled && w.trigger == TriggerType::Cron)
        .cloned()
        .collect();
    if workflows.is_empty() {
        return Ok(None);
    }

    let sched = JobScheduler::new()
        .await
        .context("gagal membuat scheduler")?;
    for wf in workflows {
        let schedule = wf.schedule.clone().unwrap_or_default();
        let name = wf.name.clone();
        let prompt = wf
            .prompt
            .clone()
            .unwrap_or_else(|| "Jalankan tugas terjadwal sesuai instruksi sistem.".into());
        let engine = engine.clone();
        let job = Job::new_async_tz(schedule.as_str(), chrono::Local, move |_id, _lock| {
            let engine = engine.clone();
            let name = name.clone();
            let prompt = prompt.clone();
            Box::pin(async move {
                let input = format!(
                    "{prompt}\n\n(Dipicu otomatis oleh jadwal cron pada {})",
                    chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
                );
                if let Err(e) = engine.submit(&name, TriggerType::Cron, None, &input).await {
                    tracing::error!(workflow = %name, error = %e, "gagal menjadwalkan job cron");
                }
            })
        })
        .with_context(|| {
            format!(
                "ekspresi cron tidak valid pada workflow '{}': {schedule}",
                wf.name
            )
        })?;
        sched.add(job).await?;
        tracing::info!(workflow = %wf.name, schedule = %schedule, "jadwal cron terdaftar");
    }
    sched.start().await.context("gagal menjalankan scheduler")?;
    Ok(Some(sched))
}
