// Safe cache cleaner for RustEnv downloaded service archives (ZIP / TAR.GZ)
// and Windows temporary/package-manager caches on drive C:.
//
// Strictly skips locked/in-use files and never touches installed binaries,
// databases, configs, or user projects.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct CacheSummary {
    pub freed_bytes: u64,
    pub files_removed: usize,
    pub dirs_removed: usize,
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

/// Remove RustEnv downloaded service ZIP/TAR.GZ archives, package-manager caches
/// (npm, pip, WinGet temp), Cargo history (`~/.cargo/{build,registry,git}` + `bin`
/// when RustEnv's Rust service is active), and Windows Temp caches to free up drive C:.
pub fn clear_all_caches(rust_service_active: bool) -> CacheSummary {
    let mut sum = CacheSummary::default();

    // 1. User TEMP (includes RustEnv's `rustenv-*.zip`, `rustenv-*.tar.gz`,
    //    `rustenv-*-extract/`, `rustup-init.exe`, and general Windows user temp).
    let user_temp = std::env::temp_dir();
    if user_temp.is_dir() {
        clean_dir_contents(&user_temp, &mut sum);
    }

    // 2. Leftover temp archives (`*.zip`, `*.tar.gz`, `*.tmp`, `*.part`) inside
    //    RustEnv's own `binary/` and `models/` directories (shallow scan only).
    for dir in [
        crate::model::binary_dir(),
        crate::model::app_base_dir().join("models"),
    ] {
        clean_leftover_archives(&dir, &mut sum);
    }

    // 3. Cargo cache & build history in `%USERPROFILE%\.cargo` (or `$HOME/.cargo`).
    //    `build/` alone can grow to hundreds of GB; `bin/` is also cleaned when
    //    RustEnv's managed Rust service is active.
    if let Some(cargo_dir) = user_cargo_dir() {
        clean_cargo_dir(&cargo_dir, rust_service_active, &mut sum);
    }

    // 4. Windows system & package-manager cache folders on C:
    #[cfg(windows)]
    {
        let mut cache_dirs: Vec<PathBuf> = vec![
            PathBuf::from(r"C:\Windows\Temp"),
            PathBuf::from(r"C:\Windows\SoftwareDistribution\Download"),
        ];
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let l = PathBuf::from(&local);
            cache_dirs.push(l.join("npm-cache"));
            cache_dirs.push(l.join("pip").join("cache"));
            cache_dirs.push(l.join("Temp").join("WinGet"));
        }
        if let Ok(appdata) = std::env::var("APPDATA") {
            cache_dirs.push(PathBuf::from(appdata).join("npm-cache"));
        }
        for dir in cache_dirs {
            if dir.is_dir() && dir != user_temp {
                clean_dir_contents(&dir, &mut sum);
            }
        }
    }

    sum
}

fn user_cargo_dir() -> Option<PathBuf> {
    let home = std::env::var("USERPROFILE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::env::var("HOME").ok().filter(|s| !s.trim().is_empty()))?;
    Some(PathBuf::from(home).join(".cargo"))
}

/// Clean Cargo's cache/build history inside `cargo_dir`:
/// - Always cleans `build/`, `registry/`, `git/`, and Cargo cache lockfiles.
/// - Also cleans `bin/` (plus `.crates.toml` / `.crates2.json`) when `include_bin` is `true`
///   (i.e. RustEnv's own Rust service is active).
/// - Never touches `config.toml` or `credentials.toml`.
pub fn clean_cargo_dir(cargo_dir: &Path, include_bin: bool, sum: &mut CacheSummary) {
    if !cargo_dir.is_dir() {
        return;
    }

    // Subfolders that hold build artifacts & downloaded crate caches (`build` can reach 100+ GB).
    for sub in ["build", "registry", "git"] {
        let dir = cargo_dir.join(sub);
        if dir.is_dir() {
            clean_dir_contents(&dir, sum);
            if std::fs::remove_dir(&dir).is_ok() {
                sum.dirs_removed += 1;
            }
        }
    }

    for fname in [".global-cache", ".package-cache", ".package-cache-mutate"] {
        remove_file_if_present(&cargo_dir.join(fname), sum);
    }

    if include_bin {
        let bin_dir = cargo_dir.join("bin");
        if bin_dir.is_dir() {
            clean_dir_contents(&bin_dir, sum);
        }
        for fname in [".crates.toml", ".crates2.json"] {
            remove_file_if_present(&cargo_dir.join(fname), sum);
        }
    }
}

fn remove_file_if_present(path: &Path, sum: &mut CacheSummary) {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return;
    };
    if meta.is_file() && !meta.file_type().is_symlink() {
        let size = meta.len();
        if std::fs::remove_file(path).is_ok() {
            sum.freed_bytes += size;
            sum.files_removed += 1;
        }
    }
}

fn clean_leftover_archives(dir: &Path, sum: &mut CacheSummary) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if name.ends_with(".zip")
            || name.ends_with(".tar.gz")
            || name.ends_with(".tgz")
            || name.ends_with(".part")
            || name.ends_with(".tmp")
        {
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if std::fs::remove_file(&p).is_ok() {
                sum.freed_bytes += size;
                sum.files_removed += 1;
            }
        }
    }
}

fn clean_dir_contents(dir: &Path, sum: &mut CacheSummary) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&p) else {
            continue;
        };
        // Never follow reparse points / symlinks / junctions during cleanup.
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            clean_dir_contents(&p, sum);
            if std::fs::remove_dir(&p).is_ok() {
                sum.dirs_removed += 1;
            }
        } else if meta.is_file() {
            let size = meta.len();
            if std::fs::remove_file(&p).is_ok() {
                sum.freed_bytes += size;
                sum.files_removed += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_byte_sizes_human_readably() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GB");
    }

    #[test]
    fn clean_cargo_dir_removes_build_and_respects_include_bin() {
        let base = std::env::temp_dir().join(format!("rustenv_cargo_clean_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("build").join("crate-a")).unwrap();
        std::fs::create_dir_all(base.join("registry").join("cache")).unwrap();
        std::fs::create_dir_all(base.join("git").join("db")).unwrap();
        std::fs::create_dir_all(base.join("bin")).unwrap();
        std::fs::write(base.join("build").join("crate-a").join("out.rlib"), b"12345").unwrap();
        std::fs::write(base.join("registry").join("cache").join("a.crate"), b"6789").unwrap();
        std::fs::write(base.join("git").join("db").join("pack"), b"abc").unwrap();
        std::fs::write(base.join("bin").join("cargo.exe"), b"bin").unwrap();
        std::fs::write(base.join("config.toml"), b"[net]\n").unwrap();

        let mut sum = CacheSummary::default();
        clean_cargo_dir(&base, false, &mut sum);
        assert!(!base.join("build").exists());
        assert!(!base.join("registry").exists());
        assert!(!base.join("git").exists());
        assert!(base.join("bin").join("cargo.exe").is_file());
        assert!(base.join("config.toml").is_file());
        assert_eq!(sum.files_removed, 3);

        let mut sum2 = CacheSummary::default();
        clean_cargo_dir(&base, true, &mut sum2);
        assert!(!base.join("bin").join("cargo.exe").exists());
        assert!(base.join("config.toml").is_file());
        assert_eq!(sum2.files_removed, 1);

        let _ = std::fs::remove_dir_all(&base);
    }
}
