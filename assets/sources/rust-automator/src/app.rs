//! Perakitan komponen: database → LLM → tools (native + MCP) → agent runner → engine.

use std::sync::Arc;

use anyhow::Result;

use crate::config::AppConfig;
use crate::db::{self, Repository};
use crate::engine::Engine;
use crate::llm::LlmClient;
use crate::llm::agent_runner::AgentRunner;
use crate::tools::{self, mcp_bridge::McpManager};

pub struct App {
    pub engine: Engine,
    pub mcp: McpManager,
}

impl App {
    pub async fn build(cfg: AppConfig) -> Result<Self> {
        let cfg = Arc::new(cfg);
        let pool = db::connect(&cfg.env.database_url).await?;
        let repo = Repository::new(pool);
        let llm = LlmClient::new(cfg.llm.clone())?;

        let mut registry = tools::native_tools(&cfg, repo.clone(), llm.clone())?;
        let mcp = McpManager::connect_all(&cfg.mcp_servers, &mut registry).await;

        // Peringatkan sejak awal bila workflow merujuk tool yang tidak tersedia.
        for wf in cfg.workflows.iter().filter(|w| w.enabled) {
            let resolved = cfg.resolve(wf);
            if let Err(e) = registry.resolve(&resolved.tools) {
                tracing::warn!(workflow = %wf.name, error = %e, "workflow akan gagal saat dijalankan");
            }
        }

        let runner = AgentRunner::new(llm, Arc::new(registry), repo.clone(), cfg.engine.clone());
        let engine = Engine::new(cfg, repo, runner);
        Ok(Self { engine, mcp })
    }
}
