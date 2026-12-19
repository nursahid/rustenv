// Smart + llama.cpp AI Auto-Config engine for Sites.
//
// Inspects a site's directory, FlyEnv original vhosts (if any), and project
// manifests to detect PHP (Laravel/CI4/WP), Node.js, Rust, Python, or Static
// stacks and rewrite a working Nginx vhost + trusted SSL cert. When the stack
// is ambiguous, queries the bundled local `llama.cpp` server for guidance.

use crate::app::actions::{ensure_site_ssl_cert, write_vhost};
use crate::infra::flyenv::{detect_flyenv_root, scan_flyenv};
use crate::model::{app_base_dir, port_is_open_timeout, Site};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone)]
pub struct AutoConfigResult {
    pub site_idx: usize,
    pub updated: Site,
    #[allow(dead_code)]
    pub stack: String,
    #[allow(dead_code)]
    pub used_ai: bool,
    pub summary: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DetectedStack {
    PhpLaravel,
    PhpCi4,
    PhpGeneric,
    NodeJs,
    Rust,
    Python,
    StaticHtml,
    Unknown,
}

impl DetectedStack {
    fn label(self) -> &'static str {
        match self {
            Self::PhpLaravel => "PHP / Laravel",
            Self::PhpCi4 => "PHP / CodeIgniter 4",
            Self::PhpGeneric => "PHP",
            Self::NodeJs => "Node.js",
            Self::Rust => "Rust",
            Self::Python => "Python",
            Self::StaticHtml => "Static / SPA",
            Self::Unknown => "Custom",
        }
    }
}

/// Resolve a site's configured root (absolute or relative to app_base_dir).
fn resolve_root(root: &str) -> PathBuf {
    let trimmed = root.trim();
    let p = Path::new(trimmed);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        let rel = trimmed
            .trim_start_matches("./")
            .trim_start_matches(".\\");
        app_base_dir().join(rel)
    }
}

/// Return both the configured root and its project parent (when root ends in `public`/`dist`/`build`).
fn project_base_dir(root: &Path) -> PathBuf {
    if let Some(name) = root.file_name().and_then(|n| n.to_str()) {
        if matches!(
            name.to_ascii_lowercase().as_str(),
            "public" | "dist" | "build" | "web" | "www"
        ) {
            if let Some(parent) = root.parent() {
                if parent.is_dir() {
                    return parent.to_path_buf();
                }
            }
        }
    }
    root.to_path_buf()
}

/// Extract a port number from a `.env` file (`PORT=`, `APP_PORT=`, `ROCKET_PORT=`).
fn read_env_port(dir: &Path) -> Option<u16> {
    let text = std::fs::read_to_string(dir.join(".env")).ok()?;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim().to_ascii_uppercase();
            if matches!(key.as_str(), "PORT" | "APP_PORT" | "SERVER_PORT" | "ROCKET_PORT") {
                if let Ok(p) = v.trim().trim_matches('"').trim_matches('\'').parse::<u16>() {
                    if p > 0 {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

/// Extract a port hint from `src/main.rs` (e.g. `127.0.0.1:8080` or `0.0.0.0:3000`).
fn read_rust_port(dir: &Path) -> Option<u16> {
    let main_rs = std::fs::read_to_string(dir.join("src").join("main.rs")).ok()?;
    for needle in ["127.0.0.1:", "0.0.0.0:", "localhost:"] {
        if let Some(idx) = main_rs.find(needle) {
            let after = &main_rs[idx + needle.len()..];
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(p) = digits.parse::<u16>() {
                if p >= 1024 {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Detect the stack and suggested `(root_override, proxy_pass)` from project files.
#[allow(dead_code)]
pub fn detect_project_stack(root: &Path) -> (String, Option<String>, String) {
    let (stack, root_ov, proxy) = detect_stack_inner(root);
    (stack.label().to_string(), root_ov, proxy)
}

fn detect_stack_inner(root: &Path) -> (DetectedStack, Option<String>, String) {
    let base = project_base_dir(root);

    // 1. Rust (Cargo.toml)
    if base.join("Cargo.toml").is_file() {
        let port = read_env_port(&base)
            .or_else(|| read_rust_port(&base))
            .unwrap_or(8080);
        return (
            DetectedStack::Rust,
            None,
            format!("http://127.0.0.1:{}", port),
        );
    }

    // 2. PHP Laravel / CodeIgniter 4
    if base.join("artisan").is_file() {
        let pub_dir = base.join("public");
        let ov = if pub_dir.is_dir() {
            Some(pub_dir.display().to_string().replace('\\', "/"))
        } else {
            None
        };
        return (DetectedStack::PhpLaravel, ov, String::new());
    }
    if base.join("spark").is_file() {
        let pub_dir = base.join("public");
        let ov = if pub_dir.is_dir() {
            Some(pub_dir.display().to_string().replace('\\', "/"))
        } else {
            None
        };
        return (DetectedStack::PhpCi4, ov, String::new());
    }

    // 3. Python (Django / FastAPI / Flask)
    if base.join("manage.py").is_file()
        || base.join("pyproject.toml").is_file()
        || base.join("requirements.txt").is_file()
        || base.join("app.py").is_file()
        || base.join("main.py").is_file()
    {
        let default_port = if base.join("app.py").is_file()
            && !base.join("manage.py").is_file()
            && !base.join("main.py").is_file()
        {
            5000
        } else {
            8000
        };
        let port = read_env_port(&base).unwrap_or(default_port);
        return (
            DetectedStack::Python,
            None,
            format!("http://127.0.0.1:{}", port),
        );
    }

    // 4. Generic PHP (composer.json, wp-config.php, index.php)
    if root.join("index.php").is_file()
        || base.join("index.php").is_file()
        || base.join("wp-config.php").is_file()
        || base.join("composer.json").is_file()
    {
        let ov = if !root.join("index.php").is_file() && base.join("public").join("index.php").is_file() {
            Some(base.join("public").display().to_string().replace('\\', "/"))
        } else {
            None
        };
        return (DetectedStack::PhpGeneric, ov, String::new());
    }

    // 5. Node.js (package.json)
    if base.join("package.json").is_file() {
        let pkg = std::fs::read_to_string(base.join("package.json")).unwrap_or_default();
        let pkg_low = pkg.to_ascii_lowercase();
        let is_backend = pkg_low.contains("express")
            || pkg_low.contains("@nestjs")
            || pkg_low.contains("fastify")
            || pkg_low.contains("hono")
            || pkg_low.contains("koa")
            || pkg_low.contains("next")
            || pkg_low.contains("nuxt");
        if is_backend || !base.join("dist").join("index.html").is_file() {
            let default_port = if pkg_low.contains("vite") {
                5173
            } else if pkg_low.contains("nest") || base.to_string_lossy().to_ascii_lowercase().contains("backend") {
                8000
            } else {
                3000
            };
            let port = read_env_port(&base).unwrap_or(default_port);
            return (
                DetectedStack::NodeJs,
                None,
                format!("http://127.0.0.1:{}", port),
            );
        }
        return (
            DetectedStack::StaticHtml,
            Some(base.join("dist").display().to_string().replace('\\', "/")),
            String::new(),
        );
    }

    // 6. Static HTML / SPA
    if root.join("index.html").is_file() {
        return (DetectedStack::StaticHtml, None, String::new());
    }
    if base.join("dist").join("index.html").is_file() {
        return (
            DetectedStack::StaticHtml,
            Some(base.join("dist").display().to_string().replace('\\', "/")),
            String::new(),
        );
    }
    if base.join("build").join("index.html").is_file() {
        return (
            DetectedStack::StaticHtml,
            Some(base.join("build").display().to_string().replace('\\', "/")),
            String::new(),
        );
    }

    (DetectedStack::Unknown, None, String::new())
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

/// Ask local `llama.cpp` server (`http://127.0.0.1:<port>/v1/chat/completions`)
/// over plain HTTP/1.1 TCP to recommend stack & proxy_pass when deterministic
/// detection is ambiguous.
fn query_llamacpp_suggestion(
    domain: &str,
    root: &Path,
    llama_port: u16,
) -> Option<(String, String)> {
    // Wait up to 10s if llama.cpp was just started.
    let mut alive = false;
    for _ in 0..20 {
        if port_is_open_timeout(llama_port, 250) {
            alive = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    if !alive {
        return None;
    }

    let mut entries = Vec::new();
    if let Ok(rd) = std::fs::read_dir(root) {
        for e in rd.flatten().take(25) {
            if let Some(n) = e.file_name().to_str() {
                entries.push(n.to_string());
            }
        }
    }
    let prompt = format!(
        "Analyze this local web project for Nginx vhost. Domain: {}. Folder: {}. Files: {}. \
         Reply in one line ONLY with format: STACK=<php|node|rust|python|static>;PROXY=<http://127.0.0.1:PORT or none>",
        domain,
        root.display(),
        entries.join(", ")
    );
    let body = format!(
        "{{\"model\":\"qwen2.5\",\"messages\":[{{\"role\":\"system\",\"content\":\"You are a concise Nginx configuration expert. Reply strictly in the requested single-line format.\"}},{{\"role\":\"user\",\"content\":\"{}\"}}],\"temperature\":0.1,\"max_tokens\":64}}",
        escape_json(&prompt)
    );

    let addr: SocketAddr = format!("127.0.0.1:{}", llama_port).parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let req = format!(
        "POST /v1/chat/completions HTTP/1.1\r\n\
         Host: 127.0.0.1:{}\r\n\
         Content-Type: application/json\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n{}",
        llama_port,
        body.len(),
        body
    );
    stream.write_all(req.as_bytes()).ok()?;
    let mut resp_bytes = Vec::new();
    let _ = stream.read_to_end(&mut resp_bytes);
    let text = String::from_utf8_lossy(&resp_bytes);

    // Extract `"content":"..."` from the OpenAI-compatible JSON response.
    let marker = "\"content\":\"";
    let start = text.find(marker)? + marker.len();
    let rest = &text[start..];
    let mut content = String::new();
    let mut escaped = false;
    for ch in rest.chars() {
        if escaped {
            match ch {
                'n' => content.push('\n'),
                '"' => content.push('"'),
                '\\' => content.push('\\'),
                other => content.push(other),
            }
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            break;
        } else {
            content.push(ch);
        }
    }

    let mut stack = String::new();
    let mut proxy = String::new();
    for part in content.split([';', '\n']) {
        let p = part.trim();
        let up = p.to_ascii_uppercase();
        if let Some(idx) = up.find("STACK=") {
            stack = p[idx + 6..].trim().to_string();
        } else if let Some(idx) = up.find("PROXY=") {
            let val = p[idx + 6..].trim();
            if val.starts_with("http://") || val.starts_with("https://") {
                proxy = val.to_string();
            }
        }
    }
    if stack.is_empty() && proxy.is_empty() {
        return None;
    }
    Some((
        if stack.is_empty() {
            "AI Configured".to_string()
        } else {
            format!("AI ({})", stack)
        },
        proxy,
    ))
}

/// Run Auto Config for `site` (safe to run on a background worker thread).
pub fn run_auto_config(
    site_idx: usize,
    site: Site,
    llama_port: u16,
    allow_ai: bool,
) -> Result<AutoConfigResult, String> {
    let mut updated = site.clone();
    updated.server = "Nginx".to_string();
    updated.enabled = true;

    // 1. Cross-check FlyEnv's original Nginx vhost for this domain (if present).
    let mut flyenv_proxy: Option<String> = None;
    if let Some(fly_root) = detect_flyenv_root() {
        let scan = scan_flyenv(&fly_root);
        if let Some(fsite) = scan
            .sites
            .iter()
            .find(|s| s.domain.eq_ignore_ascii_case(&updated.domain))
        {
            if !fsite.root.trim().is_empty() && resolve_root(&fsite.root).is_dir() {
                updated.root = fsite.root.clone();
            }
            if fsite.ssl {
                updated.ssl = true;
                if updated.port == 80 {
                    updated.port = 443;
                }
            }
            if !fsite.proxy_pass.is_empty() {
                flyenv_proxy = Some(fsite.proxy_pass.clone());
            }
            if let Some((src_crt, src_key)) =
                scan.site_certs.get(&updated.domain.to_ascii_lowercase())
            {
                let certs_dir = app_base_dir().join("data").join("certs");
                let _ = std::fs::create_dir_all(&certs_dir);
                let _ = std::fs::copy(src_crt, certs_dir.join(format!("{}.crt", updated.domain)));
                let _ = std::fs::copy(src_key, certs_dir.join(format!("{}.key", updated.domain)));
            }
        }
    }

    // 2. Deterministic project inspection (PHP/Laravel/CI4, Node.js, Rust, Python, Static).
    let root_path = resolve_root(&updated.root);
    let (mut stack_kind, root_ov, mut detected_proxy) = detect_stack_inner(&root_path);
    if let Some(ov) = root_ov {
        updated.root = ov;
    }
    if let Some(fp) = flyenv_proxy {
        detected_proxy = fp;
    }

    let mut stack_label = stack_kind.label().to_string();
    let mut used_ai = false;

    // 3. If stack is ambiguous/unknown and llama.cpp AI is available, ask llama.cpp.
    if stack_kind == DetectedStack::Unknown && allow_ai {
        if let Some((ai_stack, ai_proxy)) =
            query_llamacpp_suggestion(&updated.domain, &root_path, llama_port)
        {
            stack_label = ai_stack;
            if !ai_proxy.is_empty() {
                detected_proxy = ai_proxy;
            }
            used_ai = true;
            stack_kind = DetectedStack::Unknown;
        }
    }
    let _ = stack_kind;

    updated.proxy_pass = detected_proxy;

    if updated.ssl {
        let _ = ensure_site_ssl_cert(&updated.domain);
    }
    write_vhost(&updated)?;

    let detail = if !updated.proxy_pass.is_empty() {
        format!("proxy → {}", updated.proxy_pass)
    } else {
        format!("root → {}", updated.root)
    };
    let summary = format!(
        "Auto Config {} [{} · {}]{}",
        updated.domain,
        stack_label,
        detail,
        if used_ai { " (via llama.cpp)" } else { "" }
    );

    Ok(AutoConfigResult {
        site_idx,
        updated,
        stack: stack_label,
        used_ai,
        summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_rust_project_and_default_port() {
        let dir = std::env::temp_dir().join("rustenv_test_autoconfig_rust");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(dir.join("src"));
        let _ = std::fs::write(dir.join("Cargo.toml"), "[package]\nname=\"demo\"\n");
        let _ = std::fs::write(
            dir.join("src").join("main.rs"),
            "fn main() { let addr = \"127.0.0.1:4500\"; }",
        );
        let (label, _, proxy) = detect_project_stack(&dir);
        assert_eq!(label, "Rust");
        assert_eq!(proxy, "http://127.0.0.1:4500");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_python_project_and_env_port() {
        let dir = std::env::temp_dir().join("rustenv_test_autoconfig_py");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("requirements.txt"), "fastapi\nuvicorn\n");
        let _ = std::fs::write(dir.join(".env"), "PORT=8123\n");
        let (label, _, proxy) = detect_project_stack(&dir);
        assert_eq!(label, "Python");
        assert_eq!(proxy, "http://127.0.0.1:8123");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
