// Flutter SDK inspector and Command Center runner.
//
// Collects live Flutter/Dart version, channel, engine revision, environment
// variables, ADB device count, and `flutter doctor` snapshot off the UI thread.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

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
    pub adb_ready: bool,
    pub adb_path: String,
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

fn run_hidden(exe: &Path, args: &[&str], java_home_override: Option<&Path>) -> Option<String> {
    run_hidden_timeout(exe, args, java_home_override, Duration::from_secs(20))
}

fn run_hidden_timeout(
    exe: &Path,
    args: &[&str],
    java_home_override: Option<&Path>,
    timeout: Duration,
) -> Option<String> {
    let mut extra = Vec::new();
    if let Some(dir) = exe.parent() {
        extra.push(dir.to_path_buf());
    }
    if let Some(jh) = java_home_override {
        extra.push(jh.join("bin"));
    }
    let mut cmd = if cfg!(windows)
        && exe
            .extension()
            .map(|e| e.eq_ignore_ascii_case("bat") || e.eq_ignore_ascii_case("cmd"))
            .unwrap_or(false)
    {
        let cmd_exe = if Path::new(r"C:\Windows\System32\cmd.exe").is_file() {
            r"C:\Windows\System32\cmd.exe"
        } else {
            "cmd.exe"
        };
        let mut c = Command::new(cmd_exe);
        c.arg("/C").arg(exe);
        c
    } else {
        Command::new(exe)
    };
    if let Some(jh) = java_home_override {
        cmd.env("JAVA_HOME", jh);
    }
    cmd.env("FLUTTER_SUPPRESS_ANALYTICS", "true")
        .env("CI", "true")
        .env("BOT", "true");
    #[cfg(windows)]
    cmd.env("PATH", crate::infra::env_path::enriched_windows_path(&extra));
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().ok()?;
    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut s) = stdout_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut s) = stderr_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });

    let start = Instant::now();
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }
        if start.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(Duration::from_millis(60));
    }

    let out_bytes = out_handle.join().unwrap_or_default();
    let err_bytes = err_handle.join().unwrap_or_default();
    let mut combined = String::from_utf8_lossy(&out_bytes).to_string();
    let err = String::from_utf8_lossy(&err_bytes);
    if !err.trim().is_empty() {
        if !combined.is_empty() && !combined.ends_with('\n') {
            combined.push('\n');
        }
        combined.push_str(&err);
    }
    Some(combined)
}

/// Run a Flutter or Dart command from Command Center and return formatted console output.
pub fn run_flutter_command(
    configured_exe: &Path,
    program: &str,
    args: &[String],
    rustenv_java_home: Option<&Path>,
) -> String {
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
    match run_hidden(&exe, &arg_refs, rustenv_java_home) {
        Some(output) if !output.trim().is_empty() => format!("{}{}", header, output),
        Some(_) => format!("{}(completed with no output)\n", header),
        None => format!("{}Error: failed to execute {}\n", header, exe.display()),
    }
}

/// Inspect Flutter SDK details, environment variables, ADB devices, and `flutter doctor`.
/// When RustEnv's own Java service is active, `JAVA_HOME` is pointed to `rustenv_java_home`.
pub fn scan_flutter_info(configured_exe: &Path, rustenv_java_home: Option<&Path>) -> FlutterInfo {
    let java_home = rustenv_java_home
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| env_or_dash("JAVA_HOME"));
    let mut info = FlutterInfo {
        scanned: true,
        android_home: env_or_dash("ANDROID_HOME"),
        android_sdk_root: env_or_dash("ANDROID_SDK_ROOT"),
        java_home,
        flutter_root: env_or_dash("FLUTTER_ROOT"),
        build_date: "—".to_string(),
        ..Default::default()
    };

    let (exe_opt, source) = resolve_flutter_exe(configured_exe);
    info.source = source;

    if let Some(exe) = exe_opt {
        info.binary = exe.display().to_string();
        // 1. Read cached SDK metadata files FIRST (<1ms) so FLUTTER, DART, and CHANNEL
        //    populate immediately even if `flutter.bat --version` is slow or offline.
        let sdk_root = exe
            .parent()
            .and_then(|d| d.parent())
            .map(|p| p.to_path_buf())
            .or_else(|| {
                if info.flutter_root != "—" {
                    Some(PathBuf::from(&info.flutter_root))
                } else {
                    None
                }
            });
        if let Some(ref root) = sdk_root {
            fill_from_sdk_files(root, &mut info);
        }
        // 2. Only invoke `flutter --version` (with bounded timeout) if any key field is still missing.
        if info.flutter_ver.is_empty() || info.dart_ver.is_empty() || info.channel.is_empty() {
            if let Some(ver_out) =
                run_hidden_timeout(&exe, &["--version"], rustenv_java_home, Duration::from_secs(12))
            {
                parse_flutter_version(&ver_out, &mut info);
            }
        }
        // 3. Run `flutter doctor` with a bounded timeout so it never stalls the UI scan.
        if let Some(doc_out) =
            run_hidden_timeout(&exe, &["doctor"], rustenv_java_home, Duration::from_secs(15))
        {
            parse_doctor_output(&doc_out, &mut info);
        }
    } else {
        info.binary = "—".to_string();
    }

    let (adb_ready, adb_devices, adb_path) = inspect_adb(&info.android_home, &info.android_sdk_root);
    info.adb_ready = adb_ready;
    info.adb_devices = adb_devices;
    info.adb_path = adb_path;
    info
}

fn extract_json_str<'a>(raw: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{}\"", key);
    let idx = raw.find(&needle)?;
    let rest = &raw[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after_colon = rest[colon + 1..].trim_start();
    let after_quote = after_colon.strip_prefix('"')?;
    let end = after_quote.find('"')?;
    Some(&after_quote[..end])
}

fn fill_from_sdk_files(sdk_root: &Path, info: &mut FlutterInfo) {
    let ver_json = sdk_root.join("bin").join("cache").join("flutter.version.json");
    if let Ok(raw) = std::fs::read_to_string(&ver_json) {
        if info.flutter_ver.is_empty() {
            if let Some(s) = extract_json_str(&raw, "frameworkVersion") {
                info.flutter_ver = s.trim().to_string();
            }
        }
        if info.channel.is_empty() {
            if let Some(s) = extract_json_str(&raw, "channel") {
                info.channel = s.trim().to_string();
            }
        }
        if info.dart_ver.is_empty() {
            if let Some(s) = extract_json_str(&raw, "dartSdkVersion") {
                info.dart_ver = s.split_whitespace().next().unwrap_or(s).trim().to_string();
            }
        }
        if info.engine.is_empty() {
            if let Some(s) = extract_json_str(&raw, "engineRevision") {
                info.engine = s.chars().take(10).collect();
            }
        }
        if info.build_date == "—" || info.build_date.is_empty() {
            if let Some(s) = extract_json_str(&raw, "frameworkCommitDate") {
                if s.len() >= 10 {
                    info.build_date = s[..10].to_string();
                }
            }
        }
    }
    if info.flutter_ver.is_empty() {
        if let Ok(v) = std::fs::read_to_string(sdk_root.join("version")) {
            let t = v.trim();
            if !t.is_empty() {
                info.flutter_ver = t.to_string();
            }
        }
    }
    if info.dart_ver.is_empty() {
        let dart_ver = sdk_root.join("bin").join("cache").join("dart-sdk").join("version");
        if let Ok(v) = std::fs::read_to_string(dart_ver) {
            let t = v.trim();
            if !t.is_empty() {
                info.dart_ver = t.split_whitespace().next().unwrap_or(t).to_string();
            }
        }
    }
    if info.channel.is_empty() {
        if let Ok(head) = std::fs::read_to_string(sdk_root.join(".git").join("HEAD")) {
            if let Some(branch) = head.trim().strip_prefix("ref: refs/heads/") {
                info.channel = branch.trim().to_string();
            }
        }
    }
}

fn find_adb_exe(android_home: &str, android_sdk_root: &str) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) { "adb.exe" } else { "adb" };
    let mut candidates: Vec<PathBuf> = Vec::new();
    for root in [android_home, android_sdk_root] {
        if root != "—" && !root.trim().is_empty() {
            candidates.push(PathBuf::from(root.trim()).join("platform-tools").join(exe_name));
        }
    }
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            candidates.push(
                PathBuf::from(local)
                    .join("Android")
                    .join("Sdk")
                    .join("platform-tools")
                    .join(exe_name),
            );
        }
        candidates.push(PathBuf::from(r"E:\android-sdk\platform-tools").join(exe_name));
        candidates.push(PathBuf::from(r"C:\Android\Sdk\platform-tools").join(exe_name));
    }
    let path_env = crate::infra::env_path::enriched_windows_path(&[]);
    for dir in std::env::split_paths(&path_env) {
        let p = dir.join(exe_name);
        if p.is_file() {
            candidates.push(p);
            break;
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn inspect_adb(android_home: &str, android_sdk_root: &str) -> (bool, usize, String) {
    let Some(adb) = find_adb_exe(android_home, android_sdk_root) else {
        return (false, 0, String::new());
    };
    let adb_path = adb.display().to_string();
    let Some(out) = run_hidden(&adb, &["devices"], None) else {
        return (false, 0, adb_path);
    };
    let count = out
        .lines()
        .skip(1)
        .filter(|l| {
            let parts: Vec<&str> = l.split_whitespace().collect();
            parts.len() >= 2 && parts[1] == "device"
        })
        .count();
    (true, count, adb_path)
}

/// Auto-fix Flutter PATH, SDK metadata (Dart / Channel), and ADB server status.
/// Returns a human-readable diagnostic log for the Console Output panel.
pub fn run_flutter_fix(configured_exe: &Path, rustenv_java_home: Option<&Path>) -> String {
    let mut log = String::from("=== RustEnv Flutter Auto-Fix (SDK, Dart, Channel & ADB) ===\n");

    if let Some(jh) = rustenv_java_home {
        let jh_str = jh.display().to_string();
        let _ = crate::infra::env_path::set_user_env_var("JAVA_HOME", &jh_str);
        log.push_str(&format!("[FIX] Active RustEnv Java detected — JAVA_HOME = {}\n", jh_str));
    }

    // 1. Check Flutter executable & auto-set FLUTTER_ROOT if empty
    let (exe_opt, src) = resolve_flutter_exe(configured_exe);
    match &exe_opt {
        Some(exe) => {
            log.push_str(&format!("[OK] Flutter binary ({}): {}\n", src, exe.display()));
            if env_or_dash("FLUTTER_ROOT") == "—" {
                if let Some(root) = exe.parent().and_then(|d| d.parent()) {
                    let root_str = root.display().to_string();
                    match crate::infra::env_path::set_user_env_var("FLUTTER_ROOT", &root_str) {
                        Ok(()) => log.push_str(&format!("[FIX] Set FLUTTER_ROOT = {}\n", root_str)),
                        Err(e) => log.push_str(&format!("[WARN] Could not set FLUTTER_ROOT: {}\n", e)),
                    }
                }
            }
        }
        None => {
            log.push_str("[ERR] Flutter binary not found. Install Flutter or set its Binary path first.\n");
            return log;
        }
    }

    // 2. Verify Windows System32 (WHERE) & Git availability — persist to User PATH if missing
    #[cfg(windows)]
    {
        for must_dir in [
            Path::new(r"C:\Windows\System32"),
            Path::new(r"C:\Program Files\Git\cmd"),
        ] {
            if must_dir.is_dir() {
                let _ = crate::infra::env_path::add_to_user_env(must_dir);
            }
        }
    }
    let enriched = crate::infra::env_path::enriched_windows_path(&[]);
    let has_git = std::env::split_paths(&enriched)
        .any(|d| d.join(if cfg!(windows) { "git.exe" } else { "git" }).is_file());
    if has_git {
        log.push_str("[OK] Git & System32 (WHERE) verified & added to User PATH.\n");
    } else {
        log.push_str("[WARN] Git not found in standard directories. Install Git service in RustEnv.\n");
    }

    // 3. Verify Flutter / Dart / Channel via `flutter --version`
    if let Some(ref exe) = exe_opt {
        log.push_str("\n$ flutter --version\n");
        if let Some(ver_out) = run_hidden(exe, &["--version"], rustenv_java_home) {
            log.push_str(&ver_out);
            if !ver_out.ends_with('\n') {
                log.push('\n');
            }
            let mut probe = FlutterInfo::default();
            parse_flutter_version(&ver_out, &mut probe);
            if probe.channel.is_empty() || probe.channel.eq_ignore_ascii_case("unknown") {
                log.push_str("\n[FIX] Channel missing/unknown — switching to stable channel...\n$ flutter channel stable\n");
                if let Some(ch_out) = run_hidden(exe, &["channel", "stable"], rustenv_java_home) {
                    log.push_str(&ch_out);
                    if !ch_out.ends_with('\n') {
                        log.push('\n');
                    }
                }
            }
        } else {
            log.push_str("[ERR] Failed to execute flutter --version\n");
        }
    }

    // 4. Restart ADB daemon & detect Android devices / emulators
    let android_home = env_or_dash("ANDROID_HOME");
    let android_sdk_root = env_or_dash("ANDROID_SDK_ROOT");
    if let Some(adb) = find_adb_exe(&android_home, &android_sdk_root) {
        log.push_str(&format!("\n[OK] ADB found: {}\n", adb.display()));
        if android_home == "—" {
            if let Some(sdk_dir) = adb.parent().and_then(|d| d.parent()) {
                let s = sdk_dir.display().to_string();
                let _ = crate::infra::env_path::set_user_env_var("ANDROID_HOME", &s);
                let _ = crate::infra::env_path::set_user_env_var("ANDROID_SDK_ROOT", &s);
                log.push_str(&format!("[FIX] Set ANDROID_HOME & ANDROID_SDK_ROOT = {}\n", s));
            }
        }
        log.push_str("$ adb kill-server && adb start-server && adb devices\n");
        let _ = run_hidden(&adb, &["kill-server"], None);
        if let Some(start_out) = run_hidden(&adb, &["start-server"], None) {
            if !start_out.trim().is_empty() {
                log.push_str(&start_out);
                if !start_out.ends_with('\n') {
                    log.push('\n');
                }
            }
        }
        if let Some(dev_out) = run_hidden(&adb, &["devices", "-l"], None) {
            log.push_str(&dev_out);
            if !dev_out.ends_with('\n') {
                log.push('\n');
            }
        }
    } else {
        log.push_str("\n[ERR] adb.exe not found. Set ANDROID_HOME to your Android SDK folder (containing platform-tools\\adb.exe).\n");
    }

    // 5. List Flutter devices & emulators
    if let Some(ref exe) = exe_opt {
        log.push_str("\n$ flutter devices\n");
        if let Some(dev_out) = run_hidden(exe, &["devices"], rustenv_java_home) {
            log.push_str(&dev_out);
            if !dev_out.ends_with('\n') {
                log.push('\n');
            }
        }
    }

    log.push_str("\n=== Auto-Fix complete. Refreshing SDK & ADB status... ===\n");
    log
}

fn env_or_dash(key: &str) -> String {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "—".to_string())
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
