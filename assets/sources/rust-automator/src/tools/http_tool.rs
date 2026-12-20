//! Tool pemanggil REST API eksternal (dan webhook notifikasi).

use std::time::Duration;

use anyhow::{Result, bail};
use async_trait::async_trait;
use serde_json::{Value, json};

use super::{Tool, arg_str};
use crate::config::SandboxConfig;

const MAX_BODY_BYTES: usize = 256 * 1024;

pub struct HttpRequestTool {
    http: reqwest::Client,
    allowed_hosts: Vec<String>,
}

impl HttpRequestTool {
    pub fn new(cfg: &SandboxConfig) -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("rust-automator/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            http,
            allowed_hosts: cfg
                .allowed_hosts
                .iter()
                .map(|h| h.to_ascii_lowercase())
                .collect(),
        })
    }

    fn check_host(&self, url: &reqwest::Url) -> Result<()> {
        if !matches!(url.scheme(), "http" | "https") {
            bail!("hanya URL http/https yang diizinkan");
        }
        if self.allowed_hosts.is_empty() {
            return Ok(());
        }
        let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
        let ok = self
            .allowed_hosts
            .iter()
            .any(|h| host == *h || host.ends_with(&format!(".{h}")));
        if !ok {
            bail!("host '{host}' tidak ada di sandbox.allowed_hosts");
        }
        Ok(())
    }
}

#[async_trait]
impl Tool for HttpRequestTool {
    fn name(&self) -> &str {
        "http_request"
    }

    fn description(&self) -> &str {
        "Melakukan HTTP request (GET/POST/PUT/PATCH/DELETE) ke REST API atau webhook dan mengembalikan status serta isi respons."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "method": {"type": "string", "enum": ["GET", "POST", "PUT", "PATCH", "DELETE"], "description": "Metode HTTP, default GET"},
                "url": {"type": "string", "description": "URL lengkap, mis. http://localhost:3000/api/status"},
                "headers": {"type": "object", "description": "Header tambahan (nama → nilai)", "additionalProperties": {"type": "string"}},
                "body": {"description": "Isi request. Objek dikirim sebagai JSON, string dikirim apa adanya."}
            },
            "required": ["url"]
        })
    }

    async fn call(&self, args: Value) -> Result<String> {
        let url: reqwest::Url = arg_str(&args, "url")?.parse()?;
        self.check_host(&url)?;
        let method = args
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("GET")
            .to_ascii_uppercase();
        let method = reqwest::Method::from_bytes(method.as_bytes())?;

        let mut req = self.http.request(method, url.clone());
        if let Some(headers) = args.get("headers").and_then(Value::as_object) {
            for (k, v) in headers {
                if let Some(v) = v.as_str() {
                    req = req.header(k, v);
                }
            }
        }
        match args.get("body") {
            None | Some(Value::Null) => {}
            Some(Value::String(s)) => req = req.body(s.clone()),
            Some(other) => req = req.json(other),
        }

        let resp = req.send().await?;
        let status = resp.status().as_u16();
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let bytes = resp.bytes().await?;
        let truncated = bytes.len() > MAX_BODY_BYTES;
        let body = String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_BODY_BYTES)]).to_string();
        let body_value = serde_json::from_str::<Value>(&body).unwrap_or(Value::String(body));

        Ok(json!({
            "url": url.as_str(),
            "status": status,
            "content_type": content_type,
            "truncated": truncated,
            "body": body_value,
        })
        .to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_allowlist() {
        let cfg = SandboxConfig {
            allowed_hosts: vec!["localhost".into(), "example.com".into()],
            ..Default::default()
        };
        let t = HttpRequestTool::new(&cfg).unwrap();
        assert!(
            t.check_host(&"http://localhost:8080/x".parse().unwrap())
                .is_ok()
        );
        assert!(
            t.check_host(&"https://api.example.com/".parse().unwrap())
                .is_ok()
        );
        assert!(t.check_host(&"https://evil.com/".parse().unwrap()).is_err());
        assert!(
            t.check_host(&"https://notexample.com/".parse().unwrap())
                .is_err()
        );
        assert!(
            t.check_host(&"file:///etc/passwd".parse().unwrap())
                .is_err()
        );
    }
}
