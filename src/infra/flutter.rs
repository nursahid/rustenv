// Flutter SDK inspector and Command Center runner.
//
// Collects live Flutter/Dart version, channel, engine revision, environment
// variables, ADB device count, and `flutter doctor` snapshot off the UI thread.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DoctorStatus {
    Ok,
    Warn,
    Error,
}

#[derive(Clone, Debug)]
pub struct DoctorItem {
    pub status: DoctorStatus,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct FlutterInfo {
    pub scanned: bool,
    pub flutter_ver: String,
    pub dart_ver: String,
    pub channel: String,
    pub source: String,
    pub engine: String,
    pub build_date: String,
    pub binary: String,
    pub android_home: String,
    pub android_sdk_root: String,
    pub java_home: String,
    pub flutter_root: String,
    pub adb_devices: usize,
    pub doctor_ok: usize,
    pub doctor_warn: usize,
    pub doctor_err: usize,
    pub doctor_items: Vec<DoctorItem>,
}

/// Resolve the active `flutter` executable (configured binary first, then System PATH).
pub fn resolve_flutter_exe(configured: &Path) -> (Option<PathBuf>, String) {
    if configured.is_file() {
        let src = if crate::bins::custom_path("flutter").is_some() {
            "Custom"
        } else {
            "RustEnv"
        };
        return (Some(configured.to_path_buf()), src.to_string());
    }
    if let Ok(path_env) = std::env::var("PATH") {
        let names: &[&str] = if cfg!(windows) {
            &["flutter.bat", "flutter.exe"]
        } else {
            &["flutter"]
        };
        for dir in std::env::split_paths(&path_env) {
            for name in names {
                let p = dir.join(name);
                if p.is_file() {
                    return (Some(p), "System PATH".to_string());
                }
            }
        }
    }
    (None, "Not found".to_string())
}

fn run_hidden(exe: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = if cfg!(windows)
        && exe
            .extension()
            .map(|e| e.eq_ignore_ascii_case("bat") || e.eq_ignore_ascii_case("cmd"))
            .unwrap_or(false)
    {
        let mut c = Command::new("cmd.exe");
        c.arg("/C").arg(exe);
        c
    } else {
        Command::new(exe)
    };
    cmd.args(args).stdin(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    let mut combined = String::from_utf8_lossy(&out.stdout).to_string();
    let err = String::from_utf8_lossy(&out.stderr);
    if !err.trim().is_empty() {
        if !combined.is_empty() && !combined.ends_with('\n') {
            combined.push('\n');
        }
        combined.push_str(&err);
    }
    Some(combined)
}

/// Run a Flutter or Dart command from Command Center and return formatted console output.
pub fn run_flutter_command(configured_exe: &Path, program: &str, args: &[String]) -> String {
    let (exe_opt, _) = resolve_flutter_exe(configured_exe);
    let target_exe = if program.eq_ignore_ascii_case("dart") {
        exe_opt
            .as_ref()
            .and_then(|p| p.parent())
            .map(|d| d.join(if cfg!(windows) { "dart.bat" } else { "dart" }))
            .filter(|p| p.is_file())
            .or_else(|| Some(PathBuf::from("dart")))
    } else {
        exe_opt
    };

    let Some(exe) = target_exe else {
        return "Error: flutter binary not found. Install Flutter or set its Binary path first."
            .to_string();
    };

    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let header = format!("$ {} {}\n", program, args.join(" "));
    match run_hidden(&exe, &arg_refs) {
        Some(output) if !output.trim().is_empty() => format!("{}{}", header, output),
        Some(_) => format!("{}(completed with no output)\n", header),
        None => format!("{}Error: failed to execute {}\n", header, exe.display()),
    }
}

/// Inspect Flutter SDK details, environment variables, ADB devices, and `flutter doctor`.
pub fn scan_flutter_info(configured_exe: &Path) -> FlutterInfo {
    let mut info = FlutterInfo {
        scanned: true,
        android_home: env_or_dash("ANDROID_HOME"),
        android_sdk_root: env_or_dash("ANDROID_SDK_ROOT"),
        java_home: env_or_dash("JAVA_HOME"),
        flutter_root: env_or_dash("FLUTTER_ROOT"),
        build_date: "—".to_string(),
        ..Default::default()
    };

    let (exe_opt, source) = resolve_flutter_exe(configured_exe);
    info.source = source;

    if let Some(exe) = exe_opt {
        info.binary = exe.display().to_string();
        if let Some(ver_out) = run_hidden(&exe, &["--version"]) {
            parse_flutter_version(&ver_out, &mut info);
        }
        if let Some(doc_out) = run_hidden(&exe, &["doctor"]) {
            parse_doctor_output(&doc_out, &mut info);
        }
    } else {
        info.binary = "—".to_string();
    }

    info.adb_devices = count_adb_devices(&info.android_home);
    info
}

fn env_or_dash(key: &str) -> String {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "—".to_string())
}

fn count_adb_devices(android_home: &str) -> usize {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if android_home != "—" {
        candidates.push(
            PathBuf::from(android_home)
                .join("platform-tools")
                .join(if cfg!(windows) { "adb.exe" } else { "adb" }),
        );
    }
    if let Ok(path_env) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_env) {
            let p = dir.join(if cfg!(windows) { "adb.exe" } else { "adb" });
            if p.is_file() {
                candidates.push(p);
                break;
            }
        }
    }
    let Some(adb) = candidates.into_iter().find(|p| p.is_file()) else {
        return 0;
    };
    let Some(out) = run_hidden(&adb, &["devices"]) else {
        return 0;
    };
    out.lines()
        .skip(1)
        .filter(|l| {
            let parts: Vec<&str> = l.split_whitespace().collect();
            parts.len() >= 2 && parts[1] == "device"
        })
        .count()
}

pub fn parse_flutter_version(text: &str, info: &mut FlutterInfo) {
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix("Flutter ") {
            if let Some(v) = rest.split_whitespace().next() {
                info.flutter_ver = v.to_string();
            }
            if let Some(idx) = line.find("channel ") {
                let after = &line[idx + 8..];
                if let Some(ch) = after.split_whitespace().next() {
                    info.channel = ch.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
                }
            }
        } else if let Some(rest) = line.strip_prefix("Engine ") {
            // e.g. "Engine • revision 371f77202a"
            if let Some(idx) = rest.find("revision ") {
                if let Some(rev) = rest[idx + 9..].split_whitespace().next() {
                    info.engine = rev.to_string();
                }
            }
        } else if let Some(rest) = line.strip_prefix("Tools ") {
            // e.g. "Tools • Dart 3.14.0 • DevTools 2.40.0"
            if let Some(idx) = rest.find("Dart ") {
                if let Some(v) = rest[idx + 5..].split_whitespace().next() {
                    info.dart_ver = v.to_string();
                }
            }
        } else if let Some(rest) = line.strip_prefix("Framework ") {
            // e.g. "Framework • revision abc (3 weeks ago) • 2026-01-12 10:00:00 -0800"
            for seg in rest.split('•').map(|s| s.trim()) {
                if seg.len() >= 10
                    && seg.as_bytes().get(4) == Some(&b'-')
                    && seg.as_bytes().get(7) == Some(&b'-')
                {
                    info.build_date = seg[..10].to_string();
                    break;
                }
            }
        }
    }
}

pub fn parse_doctor_output(text: &str, info: &mut FlutterInfo) {
    info.doctor_items.clear();
    info.doctor_ok = 0;
    info.doctor_warn = 0;
    info.doctor_err = 0;

    for raw in text.lines() {
        let line = raw.trim();
        let (status, rest) = if let Some(r) = line
            .strip_prefix("[✓]")
            .or_else(|| line.strip_prefix("[√]"))
            .or_else(|| line.strip_prefix("[v]"))
        {
            info.doctor_ok += 1;
            (DoctorStatus::Ok, r.trim())
        } else if let Some(r) = line.strip_prefix("[!]") {
            info.doctor_warn += 1;
            (DoctorStatus::Warn, r.trim())
        } else if let Some(r) = line
            .strip_prefix("[✗]")
            .or_else(|| line.strip_prefix("[X]"))
            .or_else(|| line.strip_prefix("[x]"))
        {
            info.doctor_err += 1;
            (DoctorStatus::Error, r.trim())
        } else {
            continue;
        };
        if !rest.is_empty() {
            info.doctor_items.push(DoctorItem {
                status,
                text: rest.to_string(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flutter_version_and_doctor() {
        let sample = "\
Flutter 3.50.0 • channel stable • https://github.com/flutter/flutter.git
Framework • revision abcdef1234 (2 days ago) • 2026-12-10 12:00:00 -0800
Engine • revision 371f77202a
Tools • Dart 3.14.0 • DevTools 2.45.0";
        let mut info = FlutterInfo::default();
        parse_flutter_version(sample, &mut info);
        assert_eq!(info.flutter_ver, "3.50.0");
        assert_eq!(info.channel, "stable");
        assert_eq!(info.engine, "371f77202a");
        assert_eq!(info.dart_ver, "3.14.0");
        assert_eq!(info.build_date, "2026-12-10");

        let doc = "\
Doctor summary (to see all details, run flutter doctor -v):
[√] Flutter (Channel stable, 3.50.0, on Microsoft Windows)
[√] Windows Version (Windows 11 or higher)
[!] Android toolchain - develop for Android devices
[X] Visual Studio - develop Windows apps";
        parse_doctor_output(doc, &mut info);
        assert_eq!(info.doctor_ok, 2);
        assert_eq!(info.doctor_warn, 1);
        assert_eq!(info.doctor_err, 1);
        assert_eq!(info.doctor_items.len(), 4);
    }
}
