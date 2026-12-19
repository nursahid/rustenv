// FlyEnv settings & data importer (sites, project paths, compatible DB data
// folders, Ollama models, and default AI configuration).

use crate::model::{app_base_dir, Site};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct FlyEnvDbItem {
    #[allow(dead_code)]
    pub svc_id: String,
    pub label: String,
    pub src: PathBuf,
    pub dst: PathBuf,
}

#[derive(Clone, Default)]
pub struct FlyEnvScan {
    pub root: PathBuf,
    pub sites: Vec<Site>,
    pub site_certs: HashMap<String, (PathBuf, PathBuf)>,
    pub db_folders: Vec<FlyEnvDbItem>,
    pub ollama_models_src: Option<PathBuf>,
    pub ollama_models_dst: PathBuf,
    pub ai_provider: Option<String>,
}

impl FlyEnvScan {
    pub fn has_anything(&self) -> bool {
        !self.sites.is_empty()
            || !self.db_folders.is_empty()
            || self.ollama_models_src.is_some()
            || self.ai_provider.is_some()
    }
}

/// Auto-detect an existing FlyEnv data directory on Windows.
pub fn detect_flyenv_root() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from(r"D:\FlyEnv-Data"),
        PathBuf::from(r"C:\FlyEnv-Data"),
        PathBuf::from(r"E:\FlyEnv-Data"),
    ];
    if let Ok(profile) = std::env::var("USERPROFILE") {
        candidates.push(PathBuf::from(&profile).join("FlyEnv-Data"));
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(PathBuf::from(&local).join("FlyEnv-Data"));
    }
    candidates
        .into_iter()
        .find(|p| p.join("server").is_dir() || p.join("app").is_dir())
}

/// Scan a FlyEnv data root for sites, compatible database data folders,
/// Ollama models, and default AI provider settings.
pub fn scan_flyenv(root: &Path) -> FlyEnvScan {
    let server_dir = root.join("server");
    let mut sites = Vec::new();
    let mut site_certs: HashMap<String, (PathBuf, PathBuf)> = HashMap::new();
    let vhost_dir = server_dir.join("vhost");

    for (srv_name, sub) in [("Nginx", "nginx"), ("Apache", "apache"), ("Caddy", "caddy")] {
        let dir = vhost_dir.join(sub);
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("conf") {
                    continue;
                }
                if let Ok(text) = std::fs::read_to_string(&path) {
                    if let Some((site, cert_pair)) = parse_flyenv_vhost_with_cert(&text, srv_name) {
                        if !sites
                            .iter()
                            .any(|s: &Site| s.domain.eq_ignore_ascii_case(&site.domain))
                        {
                            if let Some(pair) = cert_pair {
                                site_certs.insert(site.domain.to_ascii_lowercase(), pair);
                            }
                            sites.push(site);
                        }
                    }
                }
            }
        }
    }

    let rustenv_data = app_base_dir().join("data");
    let mut db_folders = Vec::new();
    let db_specs: [(&str, &str, &str, &str); 5] = [
        ("mariadb", "MariaDB", "mariadb", "data"),
        ("mysql", "MySQL", "mysql", "data"),
        ("postgresql", "PostgreSQL", "postgresql", "postgresql"),
        ("mongodb", "MongoDB", "mongodb", "data"),
        ("redis", "Redis", "redis", "db"),
    ];
    for (svc_id, label, sub, prefix) in db_specs {
        let base = server_dir.join(sub);
        if let Some(found) = find_latest_matching_subdir(&base, prefix) {
            db_folders.push(FlyEnvDbItem {
                svc_id: svc_id.to_string(),
                label: label.to_string(),
                src: found,
                dst: rustenv_data.join(svc_id).join("data"),
            });
        }
    }

    let ollama_models_dst = rustenv_data.join("ollama").join("models");
    let ollama_models_src = [
        server_dir.join("ollama").join("models"),
        std::env::var("USERPROFILE")
            .map(|p| PathBuf::from(p).join(".ollama").join("models"))
            .unwrap_or_default(),
    ]
    .into_iter()
    .find(|p| p.is_dir() && dir_has_entries(p));

    let ai_provider = if ollama_models_src.is_some() || server_dir.join("ollama").is_dir() {
        Some("ollama".to_string())
    } else if server_dir.join("llamacpp").is_dir() {
        Some("llamacpp".to_string())
    } else {
        None
    };

    FlyEnvScan {
        root: root.to_path_buf(),
        sites,
        site_certs,
        db_folders,
        ollama_models_src,
        ollama_models_dst,
        ai_provider,
    }
}

fn dir_has_entries(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .ok()
        .and_then(|mut it| it.next())
        .is_some()
}

fn find_latest_matching_subdir(base: &Path, prefix: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(base).ok()?;
    let mut matches: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.to_ascii_lowercase().starts_with(prefix))
                    .unwrap_or(false)
                && dir_has_entries(p)
        })
        .collect();
    matches.sort();
    matches.pop()
}

/// Parse a plain-text FlyEnv Nginx/Apache/Caddy vhost config into a `Site`.
#[allow(dead_code)]
pub fn parse_flyenv_vhost(conf: &str, server: &str) -> Option<Site> {
    parse_flyenv_vhost_with_cert(conf, server).map(|(s, _)| s)
}

/// Parse a FlyEnv vhost config and also extract any existing `ssl_certificate`
/// and `ssl_certificate_key` paths so trusted FlyEnv certs can be reused.
pub fn parse_flyenv_vhost_with_cert(
    conf: &str,
    server: &str,
) -> Option<(Site, Option<(PathBuf, PathBuf)>)> {
    let mut domain: Option<String> = None;
    let mut root: Option<String> = None;
    let mut ssl_crt: Option<PathBuf> = None;
    let mut ssl_key: Option<PathBuf> = None;
    let mut proxy_pass = String::new();
    let mut ssl = false;
    let mut port: u16 = 80;

    for raw in conf.lines() {
        let line = raw.trim().trim_end_matches(';').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let low = line.to_ascii_lowercase();
        if low.starts_with("server_name ") {
            let orig = line[12..].trim();
            if let Some(found) = orig
                .split_whitespace()
                .map(|t| t.trim_matches('"').trim_matches('\''))
                .find(|t| t.contains('.') && !t.starts_with('_'))
            {
                domain = Some(found.to_string());
            }
        } else if let Some(orig) = line
            .strip_prefix("ServerName ")
            .or_else(|| line.strip_prefix("servername "))
        {
            if let Some(found) = orig
                .split_whitespace()
                .map(|t| t.trim_matches('"').trim_matches('\''))
                .find(|t| t.contains('.'))
            {
                domain = Some(found.to_string());
            }
        } else if low.starts_with("proxy_pass ") {
            let val = line
                .split_once(char::is_whitespace)
                .map(|(_, v)| v.trim().trim_matches('"').trim_matches('\''))
                .unwrap_or("");
            if val.starts_with("http://") || val.starts_with("https://") {
                proxy_pass = val.to_string();
            }
        } else if low.starts_with("root ") || low.starts_with("documentroot ") {
            let val = line
                .split_once(char::is_whitespace)
                .map(|(_, v)| v.trim().trim_matches('"').trim_matches('\''))
                .unwrap_or("");
            if !val.is_empty() {
                root = Some(val.to_string());
            }
        } else if low.starts_with("ssl_certificate ") || low.starts_with("sslcertificatefile ") {
            let val = line
                .split_once(char::is_whitespace)
                .map(|(_, v)| v.trim().trim_matches('"').trim_matches('\''))
                .unwrap_or("");
            if !val.is_empty() {
                ssl_crt = Some(PathBuf::from(val));
            }
        } else if low.starts_with("ssl_certificate_key ")
            || low.starts_with("sslcertificatekeyfile ")
        {
            let val = line
                .split_once(char::is_whitespace)
                .map(|(_, v)| v.trim().trim_matches('"').trim_matches('\''))
                .unwrap_or("");
            if !val.is_empty() {
                ssl_key = Some(PathBuf::from(val));
            }
        } else if low.starts_with("listen ") {
            if low.contains("ssl") {
                ssl = true;
            }
            for tok in line.split_whitespace().skip(1) {
                if let Ok(p) = tok.parse::<u16>() {
                    port = p;
                    break;
                }
            }
        }
    }

    let domain = domain?;
    let root = root.unwrap_or_else(|| format!("./www/{}", domain));
    if ssl && port == 80 {
        port = 443;
    }
    let cert_pair = match (ssl_crt, ssl_key) {
        (Some(c), Some(k)) if c.is_file() && k.is_file() => Some((c, k)),
        _ => None,
    };
    Some((
        Site {
            domain,
            root,
            port,
            server: server.to_string(),
            ssl,
            enabled: true,
            remark: "FlyEnv".to_string(),
            proxy_pass,
        },
        cert_pair,
    ))
}

/// Copy (or move if `move_files == true`) a directory recursively from FlyEnv
/// into RustEnv's own `data/` tree.
pub fn transfer_folder(src: &Path, dst: &Path, move_files: bool) -> Result<usize, String> {
    if !src.is_dir() {
        return Err(format!("source folder not found: {}", src.display()));
    }
    if src == dst {
        return Ok(0);
    }
    let copied = copy_dir_count(src, dst)
        .map_err(|e| format!("failed transferring {}: {}", src.display(), e))?;
    if move_files {
        let _ = std::fs::remove_dir_all(src);
    }
    Ok(copied)
}

fn copy_dir_count(src: &Path, dst: &Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(dst)?;
    let mut count = 0usize;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            count += copy_dir_count(&path, &target)?;
        } else if !target.exists() {
            std::fs::copy(&path, &target)?;
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flyenv_nginx_vhost_with_ssl_and_root() {
        let sample = r#"
server
{
    listen 80;
    listen 443 ssl;
    server_name myapp.local myapp.test;
    root "D:/Projects/myapp/public";
}
"#;
        let site = parse_flyenv_vhost(sample, "Nginx").expect("should parse vhost");
        assert_eq!(site.domain, "myapp.local");
        assert_eq!(site.root, "D:/Projects/myapp/public");
        assert_eq!(site.port, 443);
        assert!(site.ssl);
    }
}
