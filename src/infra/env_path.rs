// Manages the current user's PATH environment variable (HKCU\Environment on Windows)
// without requiring administrator privileges.

use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn powershell_exe() -> &'static str {
    if Path::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe").is_file() {
        r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
    } else {
        "powershell.exe"
    }
}

pub fn normalize_entry(p: &str) -> String {
    let trimmed = p.trim().trim_end_matches(['\\', '/']);
    if cfg!(windows) {
        trimmed.replace('/', "\\").to_ascii_lowercase()
    } else {
        trimmed.to_string()
    }
}

pub fn split_entries(raw: &str) -> Vec<String> {
    let sep = if cfg!(windows) { ';' } else { ':' };
    raw.split(sep)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn join_entries(entries: &[String]) -> String {
    let sep = if cfg!(windows) { ";" } else { ":" };
    entries.join(sep)
}

pub fn contains_dir(entries: &[String], dir: &Path) -> bool {
    let target = normalize_entry(&dir.display().to_string());
    if target.is_empty() {
        return false;
    }
    entries.iter().any(|e| normalize_entry(e) == target)
}

/// Set or clear a persistent User-level environment variable (`HKCU\Environment`
/// on Windows) and mirror it into the current process immediately.
pub fn set_user_env_var(key: &str, value: &str) -> Result<(), String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        std::env::remove_var(key);
    } else {
        std::env::set_var(key, trimmed);
    }
    #[cfg(windows)]
    {
        let k = key.replace('\'', "''");
        let v = trimmed.replace('\'', "''");
        let script = if trimmed.is_empty() {
            format!(
                "[Environment]::SetEnvironmentVariable('{}', $null, 'User')",
                k
            )
        } else {
            format!(
                "[Environment]::SetEnvironmentVariable('{}', '{}', 'User')",
                k, v
            )
        };
        let mut cmd = Command::new(powershell_exe());
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW);
        let out = cmd
            .output()
            .map_err(|e| format!("failed to update {}: {}", key, e))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if err.is_empty() {
                format!("failed to save {} to User environment", key)
            } else {
                err
            });
        }
    }
    Ok(())
}

/// Build a sanitized `PATH` string for spawned child processes on Windows/Unix.
/// Guarantees `C:\Windows\System32` (for `WHERE.exe`, `cmd.exe`, etc.), PowerShell,
/// Git (`binary\git\cmd`, `C:\Program Files\Git\cmd`, etc.), Flutter (`FLUTTER_ROOT\bin`),
/// Android platform-tools, and `JAVA_HOME\bin` are present alongside the existing `PATH`.
pub fn enriched_windows_path(extra_dirs: &[PathBuf]) -> String {
    let mut entries: Vec<String> = Vec::new();
    let mut push_dir = |p: PathBuf, require_exists: bool| {
        if require_exists && !p.is_dir() {
            return;
        }
        if !contains_dir(&entries, &p) {
            entries.push(p.display().to_string());
        }
    };

    for dir in extra_dirs {
        push_dir(dir.clone(), false);
    }

    #[cfg(windows)]
    {
        let bins = crate::model::binary_dir();
        for rel in [
            bins.join("git").join("cmd"),
            bins.join("git").join("bin"),
            bins.join("git").join("mingw64").join("bin"),
            bins.join("flutter").join("bin"),
            PathBuf::from(r"C:\Windows\System32"),
            PathBuf::from(r"C:\Windows\System32\Wbem"),
            PathBuf::from(r"C:\Windows\System32\WindowsPowerShell\v1.0"),
            PathBuf::from(r"C:\Program Files\Git\cmd"),
            PathBuf::from(r"C:\Program Files\Git\bin"),
            PathBuf::from(r"C:\Program Files\Git\mingw64\bin"),
            PathBuf::from(r"C:\Program Files (x86)\Git\cmd"),
            PathBuf::from(r"C:\Program Files (x86)\Git\bin"),
        ] {
            push_dir(rel, true);
        }

        for (env_key, sub) in [
            ("FLUTTER_ROOT", "bin"),
            ("ANDROID_HOME", "platform-tools"),
            ("ANDROID_SDK_ROOT", "platform-tools"),
            ("ANDROID_HOME", "emulator"),
            ("JAVA_HOME", "bin"),
        ] {
            if let Ok(val) = std::env::var(env_key) {
                let t = val.trim();
                if !t.is_empty() {
                    push_dir(PathBuf::from(t).join(sub), true);
                }
            }
        }
    }

    if let Ok(existing) = std::env::var("PATH") {
        for e in split_entries(&existing) {
            push_dir(PathBuf::from(e), false);
        }
    }

    join_entries(&entries)
}

pub fn add_entry(entries: &[String], dir: &Path) -> Vec<String> {
    let mut out = entries.to_vec();
    if !contains_dir(&out, dir) {
        out.push(dir.display().to_string());
    }
    out
}

pub fn remove_entry(entries: &[String], dir: &Path) -> Vec<String> {
    let target = normalize_entry(&dir.display().to_string());
    entries
        .iter()
        .filter(|e| normalize_entry(e) != target)
        .cloned()
        .collect()
}

/// Read the current user's persistent PATH entries.
pub fn list_user_path() -> Vec<String> {
    #[cfg(windows)]
    {
        let mut cmd = Command::new(powershell_exe());
        cmd.args([
            "-NoProfile",
            "-Command",
            "[Environment]::GetEnvironmentVariable('Path','User')",
        ]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                let raw = String::from_utf8_lossy(&out.stdout);
                return split_entries(raw.trim());
            }
        }
        Vec::new()
    }
    #[cfg(not(windows))]
    {
        std::env::var("PATH")
            .map(|v| split_entries(&v))
            .unwrap_or_default()
    }
}

#[cfg(windows)]
fn write_user_path(new_path: &str) -> Result<(), String> {
    let escaped = new_path.replace('\'', "''");
    let script = format!(
        "[Environment]::SetEnvironmentVariable('Path', '{}', 'User')",
        escaped
    );
    let mut cmd = Command::new(powershell_exe());
    cmd.args(["-NoProfile", "-Command", &script]);
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd
        .output()
        .map_err(|e| format!("failed to update User PATH: {}", e))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            "could not update User PATH".to_string()
        } else {
            err
        })
    }
}

/// Add `dir` to the user's persistent PATH (idempotent) and return the updated list.
pub fn add_to_user_env(dir: &Path) -> Result<Vec<String>, String> {
    let current = list_user_path();
    if contains_dir(&current, dir) {
        return Ok(current);
    }
    let updated = add_entry(&current, dir);
    #[cfg(windows)]
    write_user_path(&join_entries(&updated))?;
    Ok(updated)
}

/// Remove `dir` from the user's persistent PATH and return the updated list.
pub fn remove_from_user_env(dir: &Path) -> Result<Vec<String>, String> {
    let current = list_user_path();
    let updated = remove_entry(&current, dir);
    #[cfg(windows)]
    write_user_path(&join_entries(&updated))?;
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn add_and_remove_entries_are_idempotent_and_case_insensitive_on_windows() {
        let base = vec![r"C:\Tools\bin".to_string()];
        let dir = PathBuf::from(r"F:\rust-projects\rustenv\data\php\bin");
        let after_add = add_entry(&base, &dir);
        assert_eq!(after_add.len(), 2);
        assert!(contains_dir(&after_add, &dir));

        // Adding again with trailing slash does not duplicate
        let dup = add_entry(&after_add, Path::new(r"f:\rust-projects\rustenv\data\php\bin\"));
        assert_eq!(dup.len(), 2);

        let after_rm = remove_entry(&dup, &dir);
        assert_eq!(after_rm, base);
    }
}
