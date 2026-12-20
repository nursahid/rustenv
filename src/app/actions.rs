// App actions and state mutations (Fase 1 + Fase 2 + Fase 3).

use crate::app::{Act, App, LogLevel, LogLine, Page};
use crate::bins;
use crate::chat;
use crate::infra::{env_path, installer, os_open};
use crate::localserve;
use crate::model::{
    app_base_dir, clock_now, default_config, port_is_open, port_is_open_timeout, Site, SvcLink,
    SvcState,
};
use std::path::PathBuf;

pub fn vhost_path_for(site: &Site) -> PathBuf {
    let srv = site.server.to_ascii_lowercase();
    let base = crate::model::binary_dir();
    if srv == "nginx" {
        base.join("nginx")
            .join("common")
            .join("conf")
            .join("vhost")
            .join(format!("{}.conf", site.domain))
    } else {
        base.join(srv)
            .join("vhost")
            .join(format!("{}.conf", site.domain))
    }
}

pub fn write_vhost(site: &Site) -> Result<PathBuf, String> {
    let path = vhost_path_for(site);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut root_path = {
        let trimmed = site.root.trim();
        let p = std::path::Path::new(trimmed);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            let rel = trimmed
                .trim_start_matches("./")
                .trim_start_matches(".\\");
            app_base_dir().join(rel)
        }
    };
    if site.proxy_pass.trim().is_empty()
        && !root_path.join("index.php").is_file()
        && !root_path.join("index.html").is_file()
        && (root_path.join("public").join("index.php").is_file()
            || root_path.join("public").join("index.html").is_file())
    {
        root_path = root_path.join("public");
    }
    let root_fwd = root_path.display().to_string().replace('\\', "/");

    let content = if site.server.eq_ignore_ascii_case("caddy") {
        format!(
            "{scheme}://{domain}:{port} {{\n    root * \"{root}\"\n    file_server\n}}\n",
            scheme = if site.ssl { "https" } else { "http" },
            domain = site.domain,
            port = site.port,
            root = root_fwd,
        )
    } else if site.server.eq_ignore_ascii_case("apache") {
        format!(
            "<VirtualHost *:{port}>\n    ServerName {domain}\n    DocumentRoot \"{root}\"\n</VirtualHost>\n",
            port = site.port,
            domain = site.domain,
            root = root_fwd,
        )
    } else {
        if site.ssl {
            let _ = ensure_site_ssl_cert(&site.domain);
        }
        let certs_dir = crate::model::binary_dir().join("certs");
        let domain_crt = certs_dir.join(format!("{}.crt", site.domain));
        let domain_key = certs_dir.join(format!("{}.key", site.domain));
        let (crt, key) = if domain_crt.is_file() && domain_key.is_file() {
            (domain_crt, domain_key)
        } else {
            (certs_dir.join("api.test.crt"), certs_dir.join("api.test.key"))
        };
        let ssl_block = if site.ssl {
            format!(
                "    ssl_certificate \"{}\";\n    ssl_certificate_key \"{}\";\n",
                crt.display().to_string().replace('\\', "/"),
                key.display().to_string().replace('\\', "/")
            )
        } else {
            String::new()
        };
        let fastcgi_params = crate::model::binary_dir()
            .join("nginx")
            .join("bin")
            .join("conf")
            .join("fastcgi_params")
            .display()
            .to_string()
            .replace('\\', "/");
        let listen_block = if site.ssl && site.port == 443 {
            "    listen 80;\n    listen 443 ssl;\n".to_string()
        } else if site.ssl {
            format!("    listen {} ssl;\n", site.port)
        } else {
            format!("    listen {};\n", site.port)
        };
        let location_block = if !site.proxy_pass.trim().is_empty() {
            format!(
                "    location / {{\n\
                 \x20       proxy_pass {upstream};\n\
                 \x20       proxy_set_header Host $http_host;\n\
                 \x20       proxy_set_header X-Real-IP $remote_addr;\n\
                 \x20       proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n\
                 \x20       proxy_set_header X-Forwarded-Proto $scheme;\n\
                 \x20   }}\n",
                upstream = site.proxy_pass.trim()
            )
        } else {
            format!(
                "    location / {{\n\
                 \x20       try_files $uri $uri/ /index.php?$query_string;\n\
                 \x20   }}\n\n\
                 \x20   location ~ \\.php$ {{\n\
                 \x20       include \"{fastcgi_params}\";\n\
                 \x20       fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;\n\
                 \x20       fastcgi_pass 127.0.0.1:9001;\n\
                 \x20   }}\n",
                fastcgi_params = fastcgi_params
            )
        };
        format!(
            "server {{\n{listen_block}    server_name {domain};\n{ssl_block}    root \"{root}\";\n    index index.php index.html index.htm;\n\n{location_block}}}\n",
            listen_block = listen_block,
            domain = site.domain,
            ssl_block = ssl_block,
            root = root_fwd,
            location_block = location_block,
        )
    };
    std::fs::write(&path, content).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Pick `preferred` if bindable on Windows/OS; otherwise choose the next free
/// loopback fallback port (e.g. 443 -> 8443/8444/9443, 80 -> 8080/8081).
pub fn find_available_port(preferred: u16) -> u16 {
    if std::net::TcpListener::bind(("0.0.0.0", preferred)).is_ok()
        || std::net::TcpListener::bind(("127.0.0.1", preferred)).is_ok()
    {
        return preferred;
    }
    let candidates: &[u16] = match preferred {
        443 => &[8443, 8444, 8445, 9443, 4443],
        80 => &[8080, 8081, 8082, 8888],
        _ => &[],
    };
    for &p in candidates {
        if std::net::TcpListener::bind(("127.0.0.1", p)).is_ok() {
            return p;
        }
    }
    preferred
}

/// Locate an `openssl.exe` binary on Windows (bundled Git for Windows or PATH).
#[cfg(windows)]
fn find_openssl_exe() -> Option<PathBuf> {
    let candidates = [
        r"C:\Program Files\Git\usr\bin\openssl.exe",
        r"C:\Program Files\Git\mingw64\bin\openssl.exe",
        r"C:\Program Files (x86)\Git\usr\bin\openssl.exe",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(path_env) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_env) {
            let p = dir.join("openssl.exe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Ensure a local RustEnv Root CA exists in `data/certs/rustenv-ca.{crt,key}`
/// and is trusted in the current user's Windows Root certificate store.
#[cfg(windows)]
fn ensure_local_root_ca(openssl: &std::path::Path, certs_dir: &std::path::Path) -> Option<(PathBuf, PathBuf)> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let ca_crt = certs_dir.join("rustenv-ca.crt");
    let ca_key = certs_dir.join("rustenv-ca.key");
    if !ca_crt.is_file() || !ca_key.is_file() {
        let st = std::process::Command::new(openssl)
            .args([
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-days",
                "3650",
                "-subj",
                "/CN=RustEnv Local Dev Root CA/O=RustEnv",
                "-keyout",
            ])
            .arg(&ca_key)
            .arg("-out")
            .arg(&ca_crt)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .ok()?;
        if !st.success() {
            return None;
        }
        // Install RustEnv Root CA into CurrentUser\Root (trusted by Chrome/Edge, no admin prompt).
        let _ = std::process::Command::new(r"C:\Windows\System32\certutil.exe")
            .args(["-user", "-addstore", "Root"])
            .arg(&ca_crt)
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
    Some((ca_crt, ca_key))
}

/// Ensure a TLS certificate & key pair exist in `data/certs/<domain>.{crt,key}`.
/// Generates a real SAN certificate (`DNS:<domain>`) signed by RustEnv Local Root CA
/// when OpenSSL is available so Chrome/Edge does not show "Your connection is not private".
pub fn ensure_site_ssl_cert(domain: &str) -> Result<(), String> {
    let certs_dir = crate::model::binary_dir().join("certs");
    let _ = std::fs::create_dir_all(&certs_dir);
    let crt = certs_dir.join(format!("{}.crt", domain));
    let key = certs_dir.join(format!("{}.key", domain));
    let fallback_crt = certs_dir.join("api.test.crt");
    let fallback_key = certs_dir.join("api.test.key");

    // If a real domain-specific cert already exists (not just a copy of api.test.crt), keep it.
    let is_stale_copy = domain != "api.test"
        && crt.is_file()
        && fallback_crt.is_file()
        && std::fs::read(&crt).ok() == std::fs::read(&fallback_crt).ok();

    if crt.is_file() && key.is_file() && !is_stale_copy {
        return Ok(());
    }

    #[cfg(windows)]
    if let Some(openssl) = find_openssl_exe() {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Some((ca_crt, ca_key)) = ensure_local_root_ca(&openssl, &certs_dir) {
            let csr = certs_dir.join(format!("{}.csr", domain));
            let ext = certs_dir.join(format!("{}.ext", domain));
            let ext_body = format!(
                "authorityKeyIdentifier=keyid,issuer\n\
                 basicConstraints=CA:FALSE\n\
                 keyUsage=digitalSignature,nonRepudiation,keyEncipherment,dataEncipherment\n\
                 extendedKeyUsage=serverAuth\n\
                 subjectAltName=DNS:{d},DNS:*.{d}\n",
                d = domain
            );
            let _ = std::fs::write(&ext, ext_body);
            let gen_csr = std::process::Command::new(&openssl)
                .args([
                    "req",
                    "-newkey",
                    "rsa:2048",
                    "-nodes",
                    "-subj",
                    &format!("/CN={}", domain),
                    "-keyout",
                ])
                .arg(&key)
                .arg("-out")
                .arg(&csr)
                .creation_flags(CREATE_NO_WINDOW)
                .status();
            if gen_csr.map(|s| s.success()).unwrap_or(false) {
                let sign = std::process::Command::new(&openssl)
                    .args(["x509", "-req", "-days", "825", "-CAcreateserial", "-in"])
                    .arg(&csr)
                    .arg("-CA")
                    .arg(&ca_crt)
                    .arg("-CAkey")
                    .arg(&ca_key)
                    .arg("-extfile")
                    .arg(&ext)
                    .arg("-out")
                    .arg(&crt)
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
                let _ = std::fs::remove_file(&csr);
                let _ = std::fs::remove_file(&ext);
                if sign.map(|s| s.success()).unwrap_or(false) && crt.is_file() && key.is_file() {
                    return Ok(());
                }
            }
        }
    }

    if fallback_crt.is_file() && fallback_key.is_file() {
        let _ = std::fs::copy(&fallback_crt, &crt);
        let _ = std::fs::copy(&fallback_key, &key);
        return Ok(());
    }
    Ok(())
}

#[cfg(windows)]
fn sync_os_hosts(domains: &[String]) -> Result<(), String> {
    let mut block = String::from("#RUSTENV-HOSTS-BEGIN#\r\n");
    for d in domains {
        block.push_str(&format!("127.0.0.1     {}\r\n", d));
        block.push_str(&format!("::1           {}\r\n", d));
    }
    block.push_str("#RUSTENV-HOSTS-END#\r\n");

    let script_path = std::env::temp_dir().join("rustenv-sync-hosts.ps1");
    let block_path = std::env::temp_dir().join("rustenv-hosts-block.txt");
    std::fs::write(&block_path, block).map_err(|e| e.to_string())?;

    let ps = format!(
        "$hosts = 'C:\\Windows\\System32\\drivers\\etc\\hosts'\r\n\
         $raw = if (Test-Path $hosts) {{ Get-Content $hosts -Raw }} else {{ '' }}\r\n\
         $clean = [regex]::Replace($raw, '(?s)\\r?\\n?#RUSTENV-HOSTS-BEGIN#.*?#RUSTENV-HOSTS-END#\\r?\\n?', '')\r\n\
         $block = Get-Content '{}' -Raw\r\n\
         $final = $clean.TrimEnd() + \"`r`n\" + $block\r\n\
         Set-Content -Path $hosts -Value $final -Encoding ASCII -NoNewline\r\n\
         & 'C:\\Windows\\System32\\ipconfig.exe' /flushdns | Out-Null\r\n",
        block_path.display().to_string().replace('\'', "''")
    );
    std::fs::write(&script_path, ps).map_err(|e| e.to_string())?;

    let ps_exe = if std::path::Path::new(
        r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
    )
    .is_file()
    {
        r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
    } else {
        "powershell.exe"
    };

    let status = std::process::Command::new(ps_exe)
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "$p = Start-Process -FilePath '{}' -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','{}' -Verb RunAs -PassThru -Wait; exit $p.ExitCode",
                ps_exe.replace('\'', "''"),
                script_path.display().to_string().replace('\'', "''")
            ),
        ])
        .status()
        .map_err(|e| e.to_string())?;

    let _ = std::fs::remove_file(&script_path);
    let _ = std::fs::remove_file(&block_path);

    if status.success() {
        Ok(())
    } else {
        Err("administrator permission was declined or hosts write failed".to_string())
    }
}

#[cfg(not(windows))]
fn sync_os_hosts(_domains: &[String]) -> Result<(), String> {
    Err("edit /etc/hosts with sudo to map local .test domains".to_string())
}

impl App {
    /// If Nginx is currently running, reload its configuration so added,
    /// edited, toggled, deleted, or FlyEnv-imported vhosts take effect right away.
    pub fn reload_nginx_if_running(&mut self) {
        let Some(idx) = self.services.iter().position(|s| s.id == "nginx") else {
            return;
        };
        if self.services[idx].state != SvcState::Running {
            return;
        }
        let svc = self.services[idx].clone();
        match self.procs.reload_nginx(&svc) {
            Ok(()) => {
                self.add_app_log(LogLevel::Info, "Reloaded Nginx vhost configuration");
            }
            Err(e) => {
                self.add_app_log(
                    LogLevel::Warn,
                    &format!("Nginx reload failed ({}); restarting Nginx", e),
                );
                self.apply(Act::Restart(idx));
            }
        }
    }

    pub fn add_app_log(&mut self, level: LogLevel, text: &str) {
        let prefix = match level {
            LogLevel::Error => "error",
            LogLevel::Warn => "warn ",
            LogLevel::Info => "info ",
        };
        self.app_log.push_back(LogLine {
            time: clock_now(),
            level,
            text: format!("{} {}", prefix, text),
        });
        while self.app_log.len() > 500 {
            self.app_log.pop_front();
        }
    }

    pub fn finish_open(&mut self, i: usize) {
        let Some(s) = self.services.get(i) else { return };
        let name = s.name.clone();
        let port = s.port;
        let Some(url) = s.gui_url() else { return };

        if bins::state(s) != bins::State::Ready {
            self.gui_hint = Some(i);
            let folder = bins::folder(s);
            self.add_app_log(
                LogLevel::Warn,
                &format!(
                    "{} has no program in {}: install it first, {} was not opened",
                    name,
                    folder.display(),
                    url
                ),
            );
            return;
        }
        if !port_is_open_timeout(port, 400) {
            self.gui_hint = Some(i);
            self.add_app_log(
                LogLevel::Warn,
                &format!(
                    "Nothing answers on 127.0.0.1:{} yet, so {} was not opened",
                    port, url
                ),
            );
            self.toast(&format!("Nothing listening on port {} yet", port));
            return;
        }
        let is_n8n = s.id == "n8n";
        let open_res = if is_n8n {
            os_open::open_app_window(&url)
        } else {
            os_open::open_in_browser(&url)
        };
        match open_res {
            Ok(()) => {
                self.add_app_log(
                    LogLevel::Info,
                    &format!("Opened the {} web UI at {}", name, url),
                );
                self.toast(&format!("{} web UI at {}", name, url));
            }
            Err(e) => {
                self.add_app_log(LogLevel::Error, &format!("Could not open {}: {}", url, e));
                self.toast(&format!("Could not open {}: {}", url, e));
            }
        }
    }

    pub fn start_service(&mut self, i: usize) {
        let Some(svc) = self.services.get(i) else { return };
        if svc.link != SvcLink::Detail {
            return;
        }
        if matches!(svc.state, SvcState::Running | SvcState::Starting) {
            return;
        }
        // Lazily ensure bin folder and launcher exist on first start (DOC-02).
        bins::prepare_one(svc);

        let name = svc.name.clone();
        let exe = bins::program_name(svc);
        let folder = bins::folder(svc);

        // Fase 3 #1 + BL-02: Only start a real executable on disk; if missing and an
        // automatic package source exists, install it first and auto-start once ready.
        if bins::state(svc) != bins::State::Ready {
            if installer::source_for(&svc.id).is_some() {
                let id = svc.id.clone();
                self.auto_start_after_install.insert(id.clone());
                if !self.installing.contains(&id) {
                    self.apply(Act::InstallBinary(i));
                }
                return;
            }
            let msg = format!(
                "{} cannot start: '{}' not found in {}",
                name,
                exe,
                folder.display()
            );
            self.services[i]
                .log
                .push(format!("[{}] warn  {}", clock_now(), msg));
            self.add_app_log(LogLevel::Warn, &msg);
            self.toast(&format!("{} binary missing ({})", name, exe));
            self.bins_cached_at = -10.0;
            return;
        }

        // For llama.cpp, automatically download the default 4GB-RAM GGUF model into `models/llamacpp/`
        // if missing before launching llama-server.exe.
        if svc.id == "llamacpp" && !installer::llamacpp_has_model(svc) {
            let svc_clone = svc.clone();
            let models_dir = crate::model::models_dir("llamacpp");
            let _ = std::fs::create_dir_all(&models_dir);
            let proxy = self.proxy_url();
            self.auto_start_after_install.insert("llamacpp".to_string());
            if !self.installing.contains("llamacpp") {
                self.installing.insert("llamacpp".to_string());
                self.install_status.insert(
                    "llamacpp".to_string(),
                    (
                        format!("Downloading {}…", installer::DEFAULT_LLAMACPP_MODEL_NAME),
                        Some(0.02),
                    ),
                );
                self.services[i].log.push(format!(
                    "[{}] info  Downloading {} into {}",
                    clock_now(),
                    installer::DEFAULT_LLAMACPP_MODEL_NAME,
                    models_dir.display()
                ));
                self.add_app_log(
                    LogLevel::Info,
                    &format!(
                        "Downloading {} for llama.cpp…",
                        installer::DEFAULT_LLAMACPP_MODEL_NAME
                    ),
                );
                self.toast(&format!(
                    "Downloading {} for llama.cpp…",
                    installer::DEFAULT_LLAMACPP_MODEL_NAME
                ));
                self.installer
                    .download_llamacpp_model(&svc_clone, models_dir, proxy);
            }
            return;
        }

        // If starting Nginx, resolve port 443 conflicts ONCE and sync all enabled vhost configs uniformly.
        if svc.id == "nginx" {
            let ssl_port = find_available_port(443);
            let mut switched: Vec<(String, u16, u16)> = Vec::new();
            for site in &mut self.sites {
                if site.enabled && site.server.eq_ignore_ascii_case("nginx") {
                    if site.ssl && site.port == 443 && ssl_port != 443 {
                        let old = site.port;
                        site.port = ssl_port;
                        switched.push((site.domain.clone(), old, ssl_port));
                    }
                    if site.ssl {
                        let _ = ensure_site_ssl_cert(&site.domain);
                    }
                    let _ = write_vhost(site);
                }
            }
            if !switched.is_empty() {
                for (dom, old, new_p) in switched {
                    self.add_app_log(
                        LogLevel::Info,
                        &format!(
                            "Port {} in use; switched {} to https://{}:{}/",
                            old, dom, dom, new_p
                        ),
                    );
                }
                self.save_settings();
            }
        }

        // Dynamic port 3306 sharing between MySQL and MariaDB:
        // - If only one of them is active (and port 3306 is free), always bind port 3306.
        // - If both run concurrently, keep the active one on its port and assign 3307 (or 3308).
        if self.services[i].id == "mysql" || self.services[i].id == "mariadb" {
            let other_id = if self.services[i].id == "mysql" {
                "mariadb"
            } else {
                "mysql"
            };
            let other_active = self.services.iter().any(|s| {
                s.id == other_id && matches!(s.state, SvcState::Running | SvcState::Starting)
            });
            let other_port = self
                .services
                .iter()
                .find(|s| s.id == other_id)
                .map(|s| s.port)
                .unwrap_or(3306);
            let desired_port = if (!other_active || other_port != 3306)
                && !port_is_open_timeout(3306, 80)
            {
                3306
            } else if !port_is_open_timeout(3307, 80) {
                3307
            } else {
                3308
            };
            if self.services[i].port != desired_port {
                let old_p = self.services[i].port;
                self.services[i].port = desired_port;
                let reason = if other_active {
                    format!("{} active on port {}", other_id, other_port)
                } else {
                    "single active SQL server uses 3306".to_string()
                };
                self.services[i].log.push(format!(
                    "[{}] info  Port auto-switched {} -> {} ({})",
                    clock_now(),
                    old_p,
                    desired_port,
                    reason
                ));
                self.add_app_log(
                    LogLevel::Info,
                    &format!("{} port set to {} ({})", name, desired_port, reason),
                );
            }
        }

        let svc_clone = self.services[i].clone();
        match self.procs.start(&svc_clone) {
            Ok(real_pid) => {
                let since = self.now;
                self.services[i].state = SvcState::Starting;
                self.services[i].since = since;
                self.services[i].pid = real_pid;
                self.services[i].restart_pending = false;
                if svc_clone.id == "java" {
                    if let Some(java_root) =
                        bins::program_path(&svc_clone).parent().and_then(|d| d.parent())
                    {
                        std::env::set_var("JAVA_HOME", java_root);
                    }
                    if self.flutter_info.scanned {
                        if let Some(fl) = self.services.iter().find(|s| s.id == "flutter").cloned() {
                            self.trigger_flutter_scan(&fl);
                        }
                    }
                }
                self.services[i].log.push(format!(
                    "[{}] info  Launched {} (pid {})",
                    clock_now(),
                    name,
                    real_pid
                ));
                self.add_app_log(
                    LogLevel::Info,
                    &format!("Launched {} (pid {})", name, real_pid),
                );
            }
            Err(err) => {
                self.services[i]
                    .log
                    .push(format!("[{}] error {}", clock_now(), err));
                self.add_app_log(LogLevel::Error, &err);
                self.toast(&format!("Failed to start {}", name));
            }
        }
    }

    pub fn stop_service(&mut self, i: usize) {
        let Some(svc) = self.services.get(i) else { return };
        if matches!(svc.state, SvcState::Stopped | SvcState::Stopping) {
            return;
        }
        if self.pending_open == Some(i) {
            self.pending_open = None;
        }
        let id = svc.id.clone();
        let name = svc.name.clone();
        self.procs.stop(&id);

        let since = self.now;
        self.services[i].state = SvcState::Stopping;
        self.services[i].since = since;
        self.services[i].log.push(format!(
            "[{}] info  Stopping {} service",
            clock_now(),
            name
        ));
        self.add_app_log(LogLevel::Info, &format!("Stopping {} service", name));
    }

    pub fn apply(&mut self, act: Act) {
        match act {
            Act::Go(p) => {
                if let Page::Service(i) = p {
                    if i >= self.services.len() {
                        return;
                    }
                    if self.cfg_for != Some(i) {
                        self.cfg_draft = self.services[i].config.clone();
                        self.cfg_for = Some(i);
                    }
                    self.svc_tab = if self.services[i].id == "flutter" {
                        5
                    } else {
                        0
                    };
                }
                self.page = p;
            }
            Act::GoTab(i, tab) => {
                if i < self.services.len() {
                    self.svc_tab = tab;
                    if tab == 2 && self.cfg_for != Some(i) {
                        self.cfg_draft = self.services[i].config.clone();
                        self.cfg_for = Some(i);
                    }
                    self.page = Page::Service(i);
                }
            }
            Act::Start(i) => self.start_service(i),
            Act::Stop(i) => {
                if let Some(s) = self.services.get_mut(i) {
                    s.restart_pending = false;
                }
                self.stop_service(i);
            }
            Act::Restart(i) => {
                // BL-09: Bounds-checked, refuses Chat/Stopped, stops cleanly first.
                let Some(s) = self.services.get(i) else { return };
                if s.link != SvcLink::Detail {
                    return;
                }
                if s.state == SvcState::Stopped {
                    self.toast(&format!("{} is stopped; press Start instead", s.name));
                    return;
                }
                self.services[i].restart_pending = true;
                self.stop_service(i);
            }
            Act::StartAll => {
                let mut started = 0usize;
                for i in 0..self.services.len() {
                    if self.services[i].state == SvcState::Stopped
                        && self.services[i].link == SvcLink::Detail
                        && bins::state(&self.services[i]) == bins::State::Ready
                    {
                        self.start_service(i);
                        started += 1;
                    }
                }
                if started == 0 {
                    self.toast("No ready service binaries found to start");
                } else {
                    self.toast(&format!("Starting {} ready service(s)", started));
                }
            }
            Act::StopAll => {
                for i in 0..self.services.len() {
                    self.services[i].restart_pending = false;
                    self.stop_service(i);
                }
                self.toast("Stopping running services");
            }
            Act::Install(i, v) => {
                if let Some(svc) = self.services.get_mut(i) {
                    if let Some(ver) = svc.versions.get_mut(v) {
                        ver.installed = true;
                        svc.current = v;
                    }
                }
                self.save_settings();
                self.apply(Act::InstallBinary(i));
            }
            Act::InstallBinary(i) => {
                let Some(svc) = self.services.get(i).cloned() else {
                    return;
                };
                if svc.link != SvcLink::Detail {
                    return;
                }
                if self.installing.contains(&svc.id) {
                    self.toast(&format!("{} is already installing…", svc.name));
                    return;
                }
                let target_dir = bins::folder(&svc);
                let proxy = self.proxy_url();
                self.installing.insert(svc.id.clone());
                self.install_status.insert(
                    svc.id.clone(),
                    (format!("Preparing {}…", svc.name), Some(0.08)),
                );
                self.services[i].log.push(format!(
                    "[{}] info  Starting installation of {} into {}",
                    clock_now(),
                    svc.name,
                    target_dir.display()
                ));
                self.add_app_log(
                    LogLevel::Info,
                    &format!(
                        "Installing {} into {}…",
                        svc.name,
                        target_dir.display()
                    ),
                );
                self.toast(&format!("Installing {}…", svc.name));
                self.installer.install(&svc, target_dir, proxy);
            }
            Act::UninstallBinary(i) => {
                let Some(svc) = self.services.get(i).cloned() else {
                    return;
                };
                if svc.state != SvcState::Stopped {
                    self.toast(&format!(
                        "Stop {} first before uninstalling",
                        svc.name
                    ));
                    return;
                }
                let bin_dir = bins::folder(&svc);
                match installer::uninstall_service(&svc) {
                    Ok(msg) => {
                        if env_path::contains_dir(&self.user_env_paths, &bin_dir) {
                            let _ = env_path::remove_from_user_env(&bin_dir);
                            self.user_env_paths = env_path::list_user_path();
                        }
                        self.bin_states = bins::scan(&self.services);
                        self.bins_cached_at = self.now;
                        self.svc_bin_for = None;
                        self.save_settings();
                        self.services[i]
                            .log
                            .push(format!("[{}] info  {}", clock_now(), msg));
                        self.add_app_log(LogLevel::Info, &msg);
                        self.toast(&msg);
                    }
                    Err(e) => {
                        self.services[i]
                            .log
                            .push(format!("[{}] error {}", clock_now(), e));
                        self.add_app_log(LogLevel::Error, &e);
                        self.toast(&e);
                    }
                }
            }
            Act::SetEnv(i) => {
                let Some(svc) = self.services.get(i).cloned() else {
                    return;
                };
                if svc.link != SvcLink::Detail {
                    return;
                }
                let dir = bins::folder(&svc);
                match env_path::add_to_user_env(&dir) {
                    Ok(updated) => {
                        self.user_env_paths = updated;
                        self.services[i].log.push(format!(
                            "[{}] info  Added {} to User PATH",
                            clock_now(),
                            dir.display()
                        ));
                        self.add_app_log(
                            LogLevel::Info,
                            &format!("Added {} ({}) to User PATH", svc.name, dir.display()),
                        );
                        self.toast(&format!(
                            "{} added to User PATH (reopen terminal to apply)",
                            svc.name
                        ));
                    }
                    Err(e) => {
                        self.add_app_log(
                            LogLevel::Error,
                            &format!("Failed adding {} to PATH: {}", svc.name, e),
                        );
                        self.toast(&format!("Set to ENV failed: {}", e));
                    }
                }
            }
            Act::UnsetEnv(i) => {
                let Some(svc) = self.services.get(i).cloned() else {
                    return;
                };
                let dir = bins::folder(&svc);
                match env_path::remove_from_user_env(&dir) {
                    Ok(updated) => {
                        self.user_env_paths = updated;
                        self.services[i].log.push(format!(
                            "[{}] info  Removed {} from User PATH",
                            clock_now(),
                            dir.display()
                        ));
                        self.add_app_log(
                            LogLevel::Info,
                            &format!("Removed {} ({}) from User PATH", svc.name, dir.display()),
                        );
                        self.toast(&format!("{} removed from User PATH", svc.name));
                    }
                    Err(e) => {
                        self.add_app_log(
                            LogLevel::Error,
                            &format!("Failed removing {} from PATH: {}", svc.name, e),
                        );
                        self.toast(&format!("Remove ENV failed: {}", e));
                    }
                }
            }
            Act::Switch(i, v) => {
                let Some(svc) = self.services.get(i) else { return };
                let Some(ver) = svc.versions.get(v) else { return };
                if !ver.installed {
                    self.toast("Mark or install that version first");
                    return;
                }
                let was_running = svc.state == SvcState::Running;
                let old_default = default_config(svc);
                let is_default_cfg = svc.config == old_default;
                let name = svc.name.clone();
                let label = ver.label.clone();

                self.services[i].current = v;
                // LB-09: refresh default config (e.g. MySQL datadir) when unmodified.
                if is_default_cfg {
                    let fresh = default_config(&self.services[i]);
                    self.services[i].config = fresh.clone();
                    if self.cfg_for == Some(i) {
                        self.cfg_draft = fresh;
                    }
                }
                self.services[i].log.push(format!(
                    "[{}] info  Switched {} to version {}",
                    clock_now(),
                    name,
                    label
                ));
                self.add_app_log(
                    LogLevel::Info,
                    &format!("{} switched to {}", name, label),
                );
                self.save_settings();
                if was_running {
                    self.toast(&format!(
                        "{} switched to {} — restart required to apply",
                        name, label
                    ));
                } else {
                    self.toast(&format!("{} now uses {}", name, label));
                }
            }
            Act::ClearSvcLog(i) => {
                if let Some(s) = self.services.get_mut(i) {
                    s.log.clear();
                }
            }
            Act::SaveConf(i) => {
                let Some(svc) = self.services.get_mut(i) else { return };
                svc.config = self.cfg_draft.clone();
                let path_str = svc.cfg_path.clone();
                let path = std::path::Path::new(&path_str);
                let write_res = path
                    .parent()
                    .map(std::fs::create_dir_all)
                    .transpose()
                    .and_then(|_| std::fs::write(path, &svc.config));
                match write_res {
                    Ok(()) => {
                        svc.log.push(format!(
                            "[{}] info  Configuration file written: {}",
                            clock_now(),
                            path_str
                        ));
                        self.add_app_log(
                            LogLevel::Info,
                            &format!("Configuration file written: {}", path_str),
                        );
                        self.toast("Configuration saved to disk");
                    }
                    Err(e) => {
                        svc.log.push(format!(
                            "[{}] error Failed writing {}: {}",
                            clock_now(),
                            path_str,
                            e
                        ));
                        self.add_app_log(
                            LogLevel::Error,
                            &format!("Failed writing {}: {}", path_str, e),
                        );
                        self.toast(&format!("Save failed: {}", e));
                    }
                }
            }
            Act::RevertConf(i) => {
                if let Some(svc) = self.services.get(i) {
                    self.cfg_draft = svc.config.clone();
                    self.toast("Changes reverted");
                }
            }
            Act::DelSite(i) => {
                if i < self.sites.len() {
                    let removed = self.sites.remove(i);
                    let vhost = vhost_path_for(&removed);
                    let _ = std::fs::remove_file(&vhost);
                    self.save_settings();
                    self.reload_nginx_if_running();
                    self.add_app_log(
                        LogLevel::Info,
                        &format!(
                            "Site {} removed (vhost {} deleted; OS hosts file unchanged)",
                            removed.domain,
                            vhost.display()
                        ),
                    );
                    self.toast(&format!("Site {} removed", removed.domain));
                }
            }
            Act::ToggleSite(i) => {
                if i < self.sites.len() {
                    self.sites[i].enabled = !self.sites[i].enabled;
                    let site = self.sites[i].clone();
                    if site.enabled {
                        let _ = write_vhost(&site);
                    } else {
                        let _ = std::fs::remove_file(vhost_path_for(&site));
                    }
                    self.save_settings();
                    self.reload_nginx_if_running();
                    self.add_app_log(
                        LogLevel::Info,
                        &format!(
                            "Site {} {} (vhost updated)",
                            site.domain,
                            if site.enabled { "enabled" } else { "disabled" }
                        ),
                    );
                }
            }
            Act::OpenSite(i) => {
                if let Some(s) = self.sites.get(i) {
                    let scheme = if s.ssl { "https" } else { "http" };
                    let url = if (s.ssl && s.port == 443) || (!s.ssl && s.port == 80) {
                        format!("{}://{}/", scheme, s.domain)
                    } else {
                        format!("{}://{}:{}/", scheme, s.domain, s.port)
                    };
                    match os_open::open_in_browser(&url) {
                        Ok(()) => self.toast(&format!("Opening {}", url)),
                        Err(e) => self.toast(&format!("Could not open {}: {}", url, e)),
                    }
                }
            }
            Act::OpenSiteConfig(i) => {
                if let Some(s) = self.sites.get(i).cloned() {
                    let path = vhost_path_for(&s);
                    if !path.is_file() {
                        if let Err(e) = write_vhost(&s) {
                            self.toast(&format!("Could not write vhost: {}", e));
                            return;
                        }
                    }
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    self.site_cfg_idx = Some(i);
                    self.site_cfg_path = path;
                    self.site_cfg_draft = text;
                    self.site_cfg_modal = true;
                }
            }
            Act::AutoConfigSite(i) => {
                if self.auto_cfg_busy.is_some() {
                    self.toast("Auto Config is already running…");
                    return;
                }
                let Some(s) = self.sites.get(i).cloned() else {
                    return;
                };
                // Ensure llama.cpp + default model are ready/started if AI assistance is needed.
                let mut llama_port: u16 = 8080;
                let mut allow_ai = false;
                if let Some(li) = self.services.iter().position(|sv| sv.id == "llamacpp") {
                    llama_port = self.services[li].port;
                    if self.services[li].state == SvcState::Running {
                        allow_ai = true;
                    } else if self.cached_bin_state(li) == bins::State::Ready {
                        // Auto-start llama.cpp (will also download default GGUF model if missing).
                        self.apply(Act::Start(li));
                        allow_ai = true;
                    } else {
                        // Trigger llama.cpp install + default model download for future AI runs.
                        self.apply(Act::Start(li));
                    }
                }
                let domain = s.domain.clone();
                let (tx, rx) = std::sync::mpsc::channel();
                self.auto_cfg_busy = Some(i);
                self.auto_cfg_rx = Some(rx);
                self.toast(&format!("Auto Config running for {}…", domain));
                std::thread::spawn(move || {
                    let res = crate::infra::autoconfig::run_auto_config(i, s, llama_port, allow_ai);
                    let _ = tx.send(res);
                });
            }
            Act::SyncHosts => {
                let domains: Vec<String> = self
                    .sites
                    .iter()
                    .filter(|s| s.enabled && !s.domain.trim().is_empty())
                    .map(|s| s.domain.trim().to_string())
                    .collect();
                match sync_os_hosts(&domains) {
                    Ok(()) => {
                        self.add_app_log(
                            LogLevel::Info,
                            &format!("Synced {} site domain(s) to OS hosts file", domains.len()),
                        );
                        self.toast("OS hosts file synced (DNS cache flushed)");
                    }
                    Err(e) => {
                        self.add_app_log(
                            LogLevel::Warn,
                            &format!("Hosts sync cancelled or failed: {}", e),
                        );
                        self.toast(&format!("Hosts sync failed: {}", e));
                    }
                }
            }
            Act::DelCron(i) => {
                if i < self.cron.len() {
                    self.cron.remove(i);
                    self.save_settings();
                    self.toast("Job deleted");
                }
            }
            Act::ToggleCron(i) => {
                if i < self.cron.len() {
                    self.cron[i].enabled = !self.cron[i].enabled;
                    self.save_settings();
                }
            }
            Act::PullModel(i, m) => {
                let Some(svc) = self.services.get_mut(i) else { return };
                let Some(model) = svc.models.get_mut(m) else { return };
                let svc_id = svc.id.clone();
                let name = model.name.clone();
                model.installed = true;
                model.pulling = false;
                model.progress = 1.0;
                let hint = if svc_id == "ollama" {
                    format!("Marked {} in panel — run `ollama pull {}` to download weights", name, name)
                } else {
                    format!("Marked {} in panel — place the .gguf file in your models folder", name)
                };
                svc.log.push(format!("[{}] info  {}", clock_now(), hint));
                self.add_app_log(LogLevel::Info, &hint);
                self.toast(&hint);
            }
            Act::DelModel(i, m) => {
                let Some(svc) = self.services.get_mut(i) else { return };
                let Some(model) = svc.models.get_mut(m) else { return };
                let svc_name = svc.name.clone();
                let name = model.name.clone();
                model.installed = false;
                model.pulling = false;
                model.progress = 0.0;
                svc.log
                    .push(format!("[{}] info  Unmarked model {}", clock_now(), name));
                self.add_app_log(
                    LogLevel::Info,
                    &format!("Unmarked {} from {}", name, svc_name),
                );
                self.toast(&format!("{} removed from list", name));
            }
            Act::SendChat => {
                let text = self.chat_input.trim().to_string();
                if text.is_empty() || self.chat_busy {
                    return;
                }
                self.chat_input.clear();
                self.chat.push_back((true, text, None));
                while self.chat.len() > 200 {
                    self.chat.pop_front();
                }

                let chosen_svc = self
                    .services
                    .iter()
                    .find(|s| s.id == self.chat_provider && s.port != 0)
                    .or_else(|| {
                        self.services
                            .iter()
                            .find(|s| s.state == SvcState::Running && s.port != 0 && !s.models.is_empty())
                    });

                match chosen_svc {
                    Some(svc) => {
                        let port = svc.port;
                        let name = svc.name.clone();
                        let model = if !self.chat_model.trim().is_empty() {
                            self.chat_model.trim().to_string()
                        } else {
                            svc.models
                                .first()
                                .map(|m| m.name.clone())
                                .unwrap_or_default()
                        };
                        let history: Vec<(String, String)> = self
                            .chat
                            .iter()
                            .skip(1)
                            .map(|(mine, body, _)| {
                                (
                                    if *mine { "user" } else { "assistant" }.to_string(),
                                    body.clone(),
                                )
                            })
                            .collect();
                        let (tx, rx) = std::sync::mpsc::channel();
                        std::thread::spawn(move || {
                            let refs: Vec<(&str, &str)> = history
                                .iter()
                                .map(|(r, c)| (r.as_str(), c.as_str()))
                                .collect();
                            chat::stream_messages(port, &model, &refs, &tx);
                        });
                        self.chat_rx = Some(rx);
                        self.chat_busy = true;
                        self.chat_streaming_started = false;
                        self.chat_started_at = self.now;
                        self.add_app_log(
                            LogLevel::Info,
                            &format!("Streaming from {} on port {} ({})", name, port, self.chat_model),
                        );
                    }
                    None => {
                        self.chat.push_back((
                            false,
                            "No local AI provider is configured. Start Ollama or llama.cpp, then ask again.".to_string(),
                            None,
                        ));
                    }
                }
            }
            Act::ServePage => {
                if let Some(url) = &self.served {
                    let _ = os_open::open_in_browser(url);
                    self.toast(&format!("Already serving at {}", url));
                } else {
                    match localserve::start(localserve::DEFAULT_PORT) {
                        Ok(url) => {
                            self.add_app_log(
                                LogLevel::Info,
                                &format!("Preview served at {}", url),
                            );
                            self.toast(&format!("Preview at {}", url));
                            self.served = Some(url);
                        }
                        Err(e) => {
                            self.add_app_log(
                                LogLevel::Warn,
                                &format!("Preview not started: {}", e),
                            );
                            self.toast(&format!("Preview not started: {}", e));
                        }
                    }
                }
            }
            Act::ClearChat => {
                self.chat.clear();
                self.toast("Chat cleared");
            }
            Act::PrepareBins => {
                let (folders, written) = bins::prepare(&self.services);
                self.bin_states = bins::scan(&self.services);
                self.bins_cached_at = self.now;
                let (ready, launcher_only, missing, _pages) = bins::tally(&self.bin_states);
                self.add_app_log(
                    LogLevel::Info,
                    &format!(
                        "Bin folders prepared: {} folder(s), {} launcher(s) written",
                        folders, written
                    ),
                );
                self.toast(&format!(
                    "{} folder(s), {} launcher(s) written · {} ready, {} launcher only, {} missing",
                    folders, written, ready, launcher_only, missing
                ));
            }
            Act::OpenGui(i) => {
                let picked = self
                    .services
                    .get(i)
                    .map(|s| (s.name.clone(), s.state, s.gui_url(), bins::state(s)));
                match picked {
                    Some((name, state, Some(_url), bin)) => {
                        if bin != bins::State::Ready {
                            self.gui_hint = Some(i);
                            self.add_app_log(
                                LogLevel::Warn,
                                &format!(
                                    "{} is not installed yet: showing its install step instead of opening a page",
                                    name
                                ),
                            );
                        } else if state != SvcState::Running {
                            self.start_service(i);
                            self.pending_open = Some(i);
                            self.toast(&format!(
                                "Starting {} — its page opens when the port answers",
                                name
                            ));
                        } else {
                            self.finish_open(i);
                        }
                    }
                    Some((name, _, None, _)) => {
                        self.toast(&format!("{} has no web UI to open", name));
                    }
                    None => {}
                }
            }
            Act::Scan => {
                // PF-03: Run port scanning on a background thread so UI never freezes.
                if self.port_scan_rx.is_some() {
                    return;
                }
                let mut ports: Vec<u16> = self
                    .services
                    .iter()
                    .filter(|s| s.port != 0)
                    .map(|s| s.port)
                    .collect();
                ports.extend([443, 8025, 15672]);
                ports.sort_unstable();
                ports.dedup();

                let owners: Vec<(u16, String)> = self
                    .services
                    .iter()
                    .filter(|s| s.state == SvcState::Running && s.port != 0)
                    .map(|s| (s.port, s.name.clone()))
                    .collect();

                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let rows: Vec<(u16, bool, String)> = ports
                        .into_iter()
                        .map(|p| {
                            let open = port_is_open(p);
                            let owner = owners
                                .iter()
                                .find(|(port, _)| *port == p)
                                .map(|(_, n)| n.clone())
                                .unwrap_or_else(|| {
                                    if open {
                                        "another process".to_string()
                                    } else {
                                        String::new()
                                    }
                                });
                            (p, open, owner)
                        })
                        .collect();
                    let _ = tx.send(rows);
                });
                self.port_scan_rx = Some(rx);
                self.toast("Scanning loopback ports…");
            }
            Act::RevealHosts => {
                let hosts_dir = if cfg!(windows) {
                    PathBuf::from(r"C:\Windows\System32\drivers\etc")
                } else {
                    PathBuf::from("/etc")
                };
                match os_open::open_folder(&hosts_dir) {
                    Ok(()) => self.toast(&format!("Opened {}", hosts_dir.display())),
                    Err(e) => self.toast(&format!("Could not open hosts folder: {}", e)),
                }
            }
            Act::RevealDataDir => {
                let dir = crate::model::binary_dir();
                let _ = std::fs::create_dir_all(&dir);
                match os_open::open_folder(&dir) {
                    Ok(()) => self.toast(&format!("Opened {}", dir.display())),
                    Err(e) => self.toast(&format!("Could not open binary folder: {}", e)),
                }
            }
            Act::RevealCertsDir => {
                let dir = crate::model::binary_dir().join("certs");
                let _ = std::fs::create_dir_all(&dir);
                match os_open::open_folder(&dir) {
                    Ok(()) => self.toast(&format!("Opened {}", dir.display())),
                    Err(e) => self.toast(&format!("Could not open certs folder: {}", e)),
                }
            }
            Act::BackupConfig => {
                self.save_settings();
                if let Some(p) = crate::app::settings_path() {
                    let bak = p.with_extension("ini.bak");
                    match std::fs::copy(&p, &bak) {
                        Ok(_) => {
                            self.add_app_log(
                                LogLevel::Info,
                                &format!("Settings backed up to {}", bak.display()),
                            );
                            self.toast(&format!("Backed up to {}", bak.display()));
                        }
                        Err(e) => {
                            self.add_app_log(
                                LogLevel::Error,
                                &format!("Backup failed: {}", e),
                            );
                            self.toast(&format!("Backup failed: {}", e));
                        }
                    }
                } else {
                    self.toast("No settings directory found");
                }
            }
        }
    }
}
