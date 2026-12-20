//! Koordinator seluruh pemicu otomasi: webhook (Axum), cron, dan file watcher.

pub mod file_watcher;
pub mod scheduler;
pub mod webhook;

use anyhow::{Context, Result};

use crate::engine::{Engine, shutdown};

/// Menjalankan semua trigger dan menunggu sampai sinyal shutdown.
pub async fn run_all(engine: Engine, token: shutdown::Token) -> Result<()> {
    let cfg = engine.config().clone();

    let mut sched = scheduler::start(engine.clone()).await?;
    let _watchers = file_watcher::start(engine.clone())?;

    if cfg.server.enabled {
        if cfg.env.webhook_token.is_none() {
            tracing::warn!(
                "WEBHOOK_TOKEN kosong: endpoint /webhook dan /api akan menolak semua permintaan"
            );
        }
        let state = webhook::HttpState {
            engine: engine.clone(),
            token: cfg.env.webhook_token.clone(),
        };
        let app = webhook::router(state);
        let listener = tokio::net::TcpListener::bind(&cfg.server.bind)
            .await
            .with_context(|| format!("gagal bind ke {}", cfg.server.bind))?;
        tracing::info!(addr = %cfg.server.bind, "server HTTP aktif");
        let t = token.clone();
        axum::serve(listener, app)
            .with_graceful_shutdown(async move { t.cancelled().await })
            .await?;
    } else {
        token.cancelled().await;
    }

    if let Some(s) = sched.as_mut() {
        let _ = s.shutdown().await;
    }
    Ok(())
}
