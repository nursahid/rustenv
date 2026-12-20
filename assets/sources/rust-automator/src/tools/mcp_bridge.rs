//! Klien MCP (Model Context Protocol) berbasis `rmcp` untuk memanggil MCP server eksternal
//! (stdio / child process), mis. `@modelcontextprotocol/server-filesystem`, server Git, SQLite, dsb.
//!
//! Setiap tool dari server diregistrasikan dengan nama `<server>__<tool>` dan dapat dipilih
//! satu per satu, atau sekaligus dengan menulis nama server di `tools = [...]`.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use async_trait::async_trait;
use rmcp::ServiceExt;
use rmcp::model::CallToolRequestParams;
use rmcp::service::{RoleClient, RunningService};
use rmcp::transport::{ConfigureCommandExt, TokioChildProcess};
use serde_json::Value;
use tokio::process::Command;

use super::{Tool, ToolRegistry};
use crate::config::McpServerConfig;

type Client = RunningService<RoleClient, ()>;

/// Menyimpan koneksi ke semua MCP server agar proses anaknya tetap hidup.
#[derive(Default)]
pub struct McpManager {
    clients: Vec<(String, Arc<Client>)>,
}

impl McpManager {
    /// Menghubungkan semua MCP server yang aktif dan mendaftarkan tool-nya ke registry.
    /// Server yang gagal dijalankan hanya dicatat sebagai peringatan, tidak menghentikan aplikasi.
    pub async fn connect_all(servers: &[McpServerConfig], registry: &mut ToolRegistry) -> Self {
        let mut mgr = McpManager::default();
        for server in servers.iter().filter(|s| s.enabled) {
            match tokio::time::timeout(Duration::from_secs(60), connect(server)).await {
                Ok(Ok((client, tools))) => {
                    let client = Arc::new(client);
                    let count = tools.len();
                    let wrapped: Vec<Arc<dyn Tool>> = tools
                        .into_iter()
                        .map(|t| {
                            Arc::new(McpTool::new(&server.name, t, client.clone())) as Arc<dyn Tool>
                        })
                        .collect();
                    registry.register_group(&server.name, wrapped);
                    tracing::info!(server = %server.name, tools = count, "MCP server terhubung");
                    mgr.clients.push((server.name.clone(), client));
                }
                Ok(Err(e)) => {
                    tracing::warn!(server = %server.name, error = %format!("{e:#}"), "gagal menghubungkan MCP server")
                }
                Err(_) => {
                    tracing::warn!(server = %server.name, "MCP server tidak merespons dalam 60 detik")
                }
            }
        }
        mgr
    }

    pub fn connected(&self) -> Vec<String> {
        self.clients.iter().map(|(n, _)| n.clone()).collect()
    }

    pub async fn shutdown(self) {
        for (name, client) in self.clients {
            match Arc::try_unwrap(client) {
                Ok(c) => {
                    if let Err(e) = c.cancel().await {
                        tracing::debug!(server = %name, error = %e, "gagal menutup MCP server");
                    }
                }
                Err(_) => {
                    tracing::debug!(server = %name, "MCP client masih dipakai, ditutup saat drop")
                }
            }
        }
    }
}

async fn connect(server: &McpServerConfig) -> Result<(Client, Vec<rmcp::model::Tool>)> {
    let program = resolve_program(&server.command);
    let transport = TokioChildProcess::new(Command::new(&program).configure(|cmd| {
        cmd.args(&server.args);
        for (k, v) in &server.env {
            cmd.env(k, v);
        }
    }))
    .with_context(|| format!("gagal menjalankan '{}'", server.command))?;
    let client = ().serve(transport).await.context("handshake MCP gagal")?;
    let tools = client
        .list_all_tools()
        .await
        .context("gagal membaca daftar tool MCP")?;
    Ok((client, tools))
}

/// Di Windows, `npx`/`uvx` sebenarnya `npx.cmd`; `Command::new("npx")` tidak menemukannya.
fn resolve_program(cmd: &str) -> String {
    if cfg!(windows)
        && !cmd.contains('.')
        && matches!(cmd, "npx" | "npm" | "pnpm" | "yarn" | "bunx")
    {
        format!("{cmd}.cmd")
    } else {
        cmd.to_string()
    }
}

/// Nama tool untuk LLM hanya boleh `[a-zA-Z0-9_-]`.
fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub struct McpTool {
    full_name: String,
    remote_name: String,
    description: String,
    schema: Value,
    client: Arc<Client>,
}

impl McpTool {
    fn new(server: &str, tool: rmcp::model::Tool, client: Arc<Client>) -> Self {
        let description = tool
            .description
            .as_deref()
            .map(str::to_string)
            .unwrap_or_else(|| format!("Tool '{}' dari MCP server {server}", tool.name));
        let mut schema = Value::Object((*tool.input_schema).clone());
        if schema.get("type").is_none() {
            schema["type"] = Value::String("object".into());
        }
        Self {
            full_name: sanitize(&format!("{server}__{}", tool.name)),
            remote_name: tool.name.to_string(),
            description,
            schema,
            client,
        }
    }
}

#[async_trait]
impl Tool for McpTool {
    fn name(&self) -> &str {
        &self.full_name
    }
    fn description(&self) -> &str {
        &self.description
    }
    fn parameters(&self) -> Value {
        self.schema.clone()
    }
    async fn call(&self, args: Value) -> Result<String> {
        let mut params = CallToolRequestParams::new(self.remote_name.clone());
        if let Value::Object(map) = args {
            params = params.with_arguments(map);
        }
        let result = self
            .client
            .call_tool(params)
            .await
            .map_err(|e| anyhow!("panggilan MCP '{}' gagal: {e}", self.full_name))?;

        // Gabungkan semua blok teks; blok lain (gambar, resource) diringkas.
        let blocks = serde_json::to_value(&result.content)?;
        let mut parts = Vec::new();
        for b in blocks.as_array().into_iter().flatten() {
            match b.get("text").and_then(Value::as_str) {
                Some(t) => parts.push(t.to_string()),
                None => parts.push(format!(
                    "[konten {}]",
                    b.get("type").and_then(Value::as_str).unwrap_or("lain")
                )),
            }
        }
        if parts.is_empty()
            && let Some(sc) = &result.structured_content
        {
            parts.push(sc.to_string());
        }
        let text = parts.join("\n");
        if result.is_error.unwrap_or(false) {
            return Err(anyhow!("MCP tool mengembalikan error: {text}"));
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_names() {
        assert_eq!(sanitize("fs.mcp__read file"), "fs_mcp__read_file");
    }
}
