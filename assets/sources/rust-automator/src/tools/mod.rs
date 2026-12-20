//! Registrasi seluruh tool yang dapat dipanggil agen.

pub mod http_tool;
pub mod local_system;
pub mod mcp_bridge;

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::{Result, bail};
use async_trait::async_trait;
use serde_json::Value;

use crate::config::AppConfig;
use crate::db::Repository;
use crate::llm::{LlmClient, ToolSpec};

/// Kontrak sebuah tool. Setiap tool menerima argumen JSON dan mengembalikan teks
/// (biasanya JSON) yang dikirim kembali ke LLM.
#[async_trait]
pub trait Tool: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    /// JSON Schema objek parameter.
    fn parameters(&self) -> Value;
    async fn call(&self, args: Value) -> Result<String>;

    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: self.name().to_string(),
            description: self.description().to_string(),
            parameters: self.parameters(),
        }
    }
}

#[derive(Default, Clone)]
pub struct ToolRegistry {
    tools: BTreeMap<String, Arc<dyn Tool>>,
    /// Grup tool: nama MCP server → nama-nama tool miliknya.
    groups: BTreeMap<String, Vec<String>>,
}

impl ToolRegistry {
    pub fn register(&mut self, tool: Arc<dyn Tool>) {
        self.tools.insert(tool.name().to_string(), tool);
    }

    pub fn register_group(&mut self, group: &str, tools: Vec<Arc<dyn Tool>>) {
        let names = tools.iter().map(|t| t.name().to_string()).collect();
        for t in tools {
            self.register(t);
        }
        self.groups.insert(group.to_string(), names);
    }

    pub fn get(&self, name: &str) -> Option<Arc<dyn Tool>> {
        self.tools.get(name).cloned()
    }

    pub fn names(&self) -> Vec<String> {
        self.tools.keys().cloned().collect()
    }

    pub fn groups(&self) -> &BTreeMap<String, Vec<String>> {
        &self.groups
    }

    /// Menerjemahkan daftar `tools = [...]` workflow menjadi tool konkret.
    /// Sebuah entri boleh berupa nama tool atau nama grup (MCP server).
    /// Entri `"*"` berarti semua tool.
    pub fn resolve(&self, requested: &[String]) -> Result<Vec<Arc<dyn Tool>>> {
        let mut out: BTreeMap<String, Arc<dyn Tool>> = BTreeMap::new();
        for name in requested {
            if name == "*" {
                out.extend(self.tools.iter().map(|(k, v)| (k.clone(), v.clone())));
            } else if let Some(t) = self.tools.get(name) {
                out.insert(name.clone(), t.clone());
            } else if let Some(group) = self.groups.get(name) {
                for n in group {
                    if let Some(t) = self.tools.get(n) {
                        out.insert(n.clone(), t.clone());
                    }
                }
            } else {
                bail!(
                    "tool atau MCP server '{name}' tidak ditemukan. Tersedia: {}",
                    self.names().join(", ")
                );
            }
        }
        Ok(out.into_values().collect())
    }
}

/// Membangun registry tool bawaan (native Rust). Tool MCP ditambahkan terpisah.
pub fn native_tools(cfg: &AppConfig, repo: Repository, llm: LlmClient) -> Result<ToolRegistry> {
    let mut reg = ToolRegistry::default();
    let sandbox = Arc::new(local_system::Sandbox::new(&cfg.sandbox)?);

    reg.register(Arc::new(http_tool::HttpRequestTool::new(&cfg.sandbox)?));
    reg.register(Arc::new(local_system::FileReadTool::new(sandbox.clone())));
    reg.register(Arc::new(local_system::FileWriteTool::new(sandbox.clone())));
    reg.register(Arc::new(local_system::ListDirTool::new(sandbox.clone())));
    reg.register(Arc::new(local_system::SystemHealthTool::new(
        repo,
        llm,
        cfg.health.urls.clone(),
        cfg.mcp_servers
            .iter()
            .filter(|m| m.enabled)
            .map(|m| m.name.clone())
            .collect(),
    )?));
    if !cfg.sandbox.sqlite_databases.is_empty() {
        reg.register(Arc::new(local_system::SqliteQueryTool::new(
            cfg.sandbox.sqlite_databases.clone(),
        )));
    }
    if !cfg.sandbox.allowed_commands.is_empty() {
        reg.register(Arc::new(local_system::ShellCommandTool::new(
            cfg.sandbox.allowed_commands.clone(),
            sandbox,
        )));
    }
    Ok(reg)
}

/// Membaca argumen string wajib dari objek JSON.
pub(crate) fn arg_str<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    match args.get(key).and_then(Value::as_str) {
        Some(s) => Ok(s),
        None => bail!("argumen '{key}' (string) wajib diisi"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Dummy(&'static str);

    #[async_trait]
    impl Tool for Dummy {
        fn name(&self) -> &str {
            self.0
        }
        fn description(&self) -> &str {
            "dummy"
        }
        fn parameters(&self) -> Value {
            json!({"type": "object", "properties": {}})
        }
        async fn call(&self, _: Value) -> Result<String> {
            Ok(self.0.into())
        }
    }

    #[test]
    fn resolves_names_and_groups() {
        let mut r = ToolRegistry::default();
        r.register(Arc::new(Dummy("a")));
        r.register_group(
            "fs_mcp",
            vec![
                Arc::new(Dummy("fs_mcp__read")),
                Arc::new(Dummy("fs_mcp__write")),
            ],
        );
        let got = r.resolve(&["a".into(), "fs_mcp".into()]).unwrap();
        assert_eq!(got.len(), 3);
        assert!(r.resolve(&["tidak_ada".into()]).is_err());
        assert_eq!(r.resolve(&["*".into()]).unwrap().len(), 3);
    }
}
