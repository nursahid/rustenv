//! Pemantau folder masuk (inbox): setiap file baru memicu workflow `file_watch`.
//!
//! Event dari `notify` di-*debounce*: file baru diproses setelah ukurannya stabil
//! (tidak berubah selama ±1,5 detik), sehingga file yang masih disalin tidak terbaca setengah.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::mpsc;

use crate::config::{TriggerType, WorkflowConfig};
use crate::engine::Engine;

const SETTLE: Duration = Duration::from_millis(1500);
const MAX_INLINE_BYTES: u64 = 256 * 1024;

/// Menyimpan watcher agar tetap aktif selama aplikasi berjalan.
pub struct FileWatchers {
    _watchers: Vec<RecommendedWatcher>,
}

pub fn start(engine: Engine) -> Result<FileWatchers> {
    let mut watchers = Vec::new();
    let workflows: Vec<WorkflowConfig> = engine
        .config()
        .workflows
        .iter()
        .filter(|w| w.enabled && w.trigger == TriggerType::FileWatch)
        .cloned()
        .collect();

    for wf in workflows {
        let dir = wf.watch_path.clone().expect("divalidasi saat load config");
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("gagal membuat folder {}", dir.display()))?;
        if let Some(a) = &wf.archive_path {
            std::fs::create_dir_all(a)?;
        }
        let dir = dir.canonicalize()?;

        let (tx, rx) = mpsc::unbounded_channel::<PathBuf>();
        let mut watcher =
            notify::recommended_watcher(move |res: notify::Result<Event>| match res {
                Ok(ev) if is_interesting(&ev.kind) => {
                    for p in ev.paths {
                        let _ = tx.send(p);
                    }
                }
                Ok(_) => {}
                Err(e) => tracing::warn!(error = %e, "error file watcher"),
            })?;
        watcher.watch(&dir, RecursiveMode::NonRecursive)?;
        tracing::info!(workflow = %wf.name, path = %dir.display(), "memantau folder");

        let initial = if wf.process_existing {
            existing_files(&dir)
        } else {
            Vec::new()
        };
        tokio::spawn(debounce_loop(engine.clone(), wf, rx, initial));
        watchers.push(watcher);
    }
    Ok(FileWatchers {
        _watchers: watchers,
    })
}

fn is_interesting(kind: &EventKind) -> bool {
    matches!(kind, EventKind::Create(_) | EventKind::Modify(_))
}

fn existing_files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .collect()
        })
        .unwrap_or_default()
}

/// File sementara/tersembunyi yang tidak perlu diproses.
fn is_ignored(p: &Path) -> bool {
    let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
        return true;
    };
    let lower = name.to_ascii_lowercase();
    name.starts_with('.')
        || name.starts_with("~$")
        || name.ends_with('~')
        || [".tmp", ".part", ".crdownload", ".swp", ".download"]
            .iter()
            .any(|s| lower.ends_with(s))
}

async fn debounce_loop(
    engine: Engine,
    wf: WorkflowConfig,
    mut rx: mpsc::UnboundedReceiver<PathBuf>,
    initial: Vec<PathBuf>,
) {
    // path → (waktu event terakhir, ukuran terakhir)
    let mut pending: HashMap<PathBuf, (Instant, u64)> = HashMap::new();
    let mut done: HashSet<(PathBuf, Option<SystemTime>)> = HashSet::new();
    let old = Instant::now()
        .checked_sub(SETTLE)
        .unwrap_or_else(Instant::now);
    for p in initial {
        pending.insert(p, (old, u64::MAX));
    }
    let mut tick = tokio::time::interval(Duration::from_millis(500));

    loop {
        tokio::select! {
            msg = rx.recv() => match msg {
                Some(p) if !is_ignored(&p) => {
                    let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                    pending.insert(p, (Instant::now(), size));
                }
                Some(_) => {}
                None => break,
            },
            _ = tick.tick() => {
                let ready: Vec<PathBuf> = pending
                    .iter()
                    .filter(|(_, (t, _))| t.elapsed() >= SETTLE)
                    .map(|(p, _)| p.clone())
                    .collect();
                for p in ready {
                    let (_, last_size) = pending.remove(&p).unwrap_or((Instant::now(), 0));
                    let Ok(meta) = std::fs::metadata(&p) else { continue };
                    if !meta.is_file() {
                        continue;
                    }
                    if meta.len() != last_size && last_size != u64::MAX {
                        // Masih bertambah: tunggu lagi.
                        pending.insert(p, (Instant::now(), meta.len()));
                        continue;
                    }
                    let key = (p.clone(), meta.modified().ok());
                    if !done.insert(key) {
                        continue;
                    }
                    if let Err(e) = handle_file(&engine, &wf, &p, meta.len()).await {
                        tracing::error!(workflow = %wf.name, file = %p.display(), error = %format!("{e:#}"), "gagal memproses file");
                    }
                }
                if done.len() > 10_000 {
                    done.clear();
                }
            }
        }
    }
}

async fn handle_file(engine: &Engine, wf: &WorkflowConfig, path: &Path, size: u64) -> Result<()> {
    let content = if size <= MAX_INLINE_BYTES {
        tokio::fs::read(path)
            .await
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
    } else {
        None
    };

    // Pindahkan ke arsip lebih dulu agar file tidak diproses dua kali setelah restart.
    let final_path = match &wf.archive_path {
        Some(archive) => {
            let name = path.file_name().context("nama file tidak valid")?;
            let mut target = archive.join(name);
            if target.exists() {
                target = archive.join(format!(
                    "{}_{}",
                    chrono::Local::now().format("%Y%m%d%H%M%S"),
                    name.to_string_lossy()
                ));
            }
            move_file(path, &target).await?;
            target
        }
        None => path.to_path_buf(),
    };

    let file_name = final_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut input = format!(
        "File baru terdeteksi.\n- Nama: {file_name}\n- Path: {}\n- Ukuran: {size} byte\n",
        final_path.display()
    );
    match content {
        Some(text) => input.push_str(&format!("\nIsi file:\n-----\n{text}\n-----\n")),
        None => input.push_str("\nIsi file tidak disertakan (biner atau terlalu besar); baca dengan tool bila perlu.\n"),
    }
    let job_id = engine
        .submit(&wf.name, TriggerType::FileWatch, None, &input)
        .await?;
    tracing::info!(workflow = %wf.name, file = %file_name, job_id, "file masuk antrean");
    Ok(())
}

async fn move_file(from: &Path, to: &Path) -> Result<()> {
    if tokio::fs::rename(from, to).await.is_err() {
        // Beda drive/partisi: salin lalu hapus.
        tokio::fs::copy(from, to).await?;
        tokio::fs::remove_file(from).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_temp_files() {
        assert!(is_ignored(Path::new("/x/.hidden")));
        assert!(is_ignored(Path::new("/x/laporan.docx.part")));
        assert!(is_ignored(Path::new("/x/~$laporan.docx")));
        assert!(!is_ignored(Path::new("/x/laporan.txt")));
    }
}
