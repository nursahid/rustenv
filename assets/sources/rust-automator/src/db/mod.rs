//! Koneksi pool SQLx SQLite.

pub mod repository;

use std::str::FromStr;
use std::time::Duration;

use anyhow::{Context, Result};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

pub use repository::Repository;

/// Membuka (atau membuat) database SQLite dan menjalankan migrasi.
pub async fn connect(database_url: &str) -> Result<SqlitePool> {
    let in_memory = database_url.contains(":memory:");
    if !in_memory {
        // Pastikan folder induk file database ada.
        let path = database_url
            .trim_start_matches("sqlite://")
            .trim_start_matches("sqlite:");
        let path = path.split('?').next().unwrap_or(path);
        if let Some(parent) = std::path::Path::new(path).parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("gagal membuat folder {}", parent.display()))?;
        }
    }

    let mut opts = SqliteConnectOptions::from_str(database_url)
        .with_context(|| format!("DATABASE_URL tidak valid: {database_url}"))?
        .create_if_missing(true)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(10));
    if !in_memory {
        opts = opts
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal);
    }

    // Database in-memory hanya hidup selama koneksinya ada: pakai satu koneksi.
    let pool = SqlitePoolOptions::new()
        .max_connections(if in_memory { 1 } else { 5 })
        .connect_with(opts)
        .await
        .context("gagal membuka database SQLite")?;

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("gagal menjalankan migrasi database")?;
    Ok(pool)
}
