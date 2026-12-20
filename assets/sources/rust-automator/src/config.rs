//! Parser konfigurasi TOML (`config/workflows.toml`, `config/agents.toml`) dan environment variables.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

/// Konfigurasi lengkap aplikasi setelah digabung dari file TOML + `.env`.
#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub llm: LlmConfig,
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub engine: EngineConfig,
    #[serde(default)]
    pub sandbox: SandboxConfig,
    #[serde(default)]
    pub health: HealthConfig,
    #[serde(default)]
    pub mcp_servers: Vec<McpServerConfig>,
    #[serde(default)]
    pub workflows: Vec<WorkflowConfig>,
    /// Diisi dari `config/agents.toml` (opsional).
    #[serde(default)]
    pub agents: HashMap<String, AgentConfig>,
    /// Diisi dari environment, bukan dari TOML.
    #[serde(skip)]
    pub env: EnvConfig,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Ollama,
    Llamacpp,
    /// Endpoint lain yang kompatibel OpenAI (LM Studio, vLLM, dsb.).
    Openai,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LlmConfig {
    pub provider: Provider,
    pub base_url: Option<String>,
    pub model: String,
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    /// Batas waktu satu panggilan LLM (detik). Model lokal bisa lambat.
    #[serde(default = "default_llm_timeout")]
    pub timeout_secs: u64,
}

fn default_llm_timeout() -> u64 {
    600
}

impl LlmConfig {
    /// URL dasar yang dipakai, dengan default sesuai provider.
    pub fn resolved_base_url(&self) -> String {
        let url = self
            .base_url
            .clone()
            .unwrap_or_else(|| match self.provider {
                Provider::Ollama => "http://localhost:11434".into(),
                Provider::Llamacpp => "http://localhost:8080".into(),
                Provider::Openai => "http://localhost:8000".into(),
            });
        url.trim_end_matches('/').to_string()
    }

    /// Endpoint chat completions kompatibel OpenAI. Ollama dan `llama-server`
    /// sama-sama menyediakan `/v1/chat/completions` dengan dukungan tool calling.
    pub fn chat_url(&self) -> String {
        let base = self.resolved_base_url();
        if base.ends_with("/v1") {
            format!("{base}/chat/completions")
        } else {
            format!("{base}/v1/chat/completions")
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_bind")]
    pub bind: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind: default_bind(),
            enabled: true,
        }
    }
}

fn default_bind() -> String {
    "127.0.0.1:8088".into()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct EngineConfig {
    /// Jumlah job yang boleh berjalan bersamaan. Default 1 karena LLM lokal
    /// biasanya hanya kuat melayani satu permintaan sekaligus.
    #[serde(default = "default_concurrency")]
    pub max_concurrent_jobs: usize,
    /// Batas putaran agent (LLM → tool → LLM ...) per job.
    #[serde(default = "default_max_steps")]
    pub max_steps: usize,
    /// Jumlah pesan riwayat yang dimuat kembali untuk sesi persisten.
    #[serde(default = "default_memory_window")]
    pub memory_window: i64,
    /// Batas ukuran keluaran satu tool yang dikirim kembali ke LLM (karakter).
    #[serde(default = "default_tool_output")]
    pub max_tool_output_chars: usize,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            max_concurrent_jobs: default_concurrency(),
            max_steps: default_max_steps(),
            memory_window: default_memory_window(),
            max_tool_output_chars: default_tool_output(),
        }
    }
}

fn default_concurrency() -> usize {
    1
}
fn default_max_steps() -> usize {
    8
}
fn default_memory_window() -> i64 {
    20
}
fn default_tool_output() -> usize {
    12_000
}

/// Batasan keamanan untuk tool bawaan.
#[derive(Debug, Clone, Deserialize)]
pub struct SandboxConfig {
    /// Folder yang boleh dibaca/ditulis oleh tool file. Relatif terhadap direktori kerja.
    #[serde(default = "default_allowed_paths")]
    pub allowed_paths: Vec<PathBuf>,
    /// Ukuran maksimum file yang dibaca tool (byte).
    #[serde(default = "default_max_file")]
    pub max_file_bytes: u64,
    /// Tool `shell_command` hanya aktif bila daftar ini tidak kosong. Berisi nama program
    /// (mis. "git", "df") yang boleh dijalankan, tanpa shell interpreter.
    #[serde(default)]
    pub allowed_commands: Vec<String>,
    /// Host yang boleh dipanggil `http_request`. Kosong = semua host diizinkan.
    #[serde(default)]
    pub allowed_hosts: Vec<String>,
    /// File SQLite yang boleh di-query (read-only) oleh tool `sqlite_query`.
    #[serde(default)]
    pub sqlite_databases: HashMap<String, PathBuf>,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            allowed_paths: default_allowed_paths(),
            max_file_bytes: default_max_file(),
            allowed_commands: Vec::new(),
            allowed_hosts: Vec::new(),
            sqlite_databases: HashMap::new(),
        }
    }
}

fn default_allowed_paths() -> Vec<PathBuf> {
    vec![PathBuf::from("./workspace")]
}
fn default_max_file() -> u64 {
    2 * 1024 * 1024
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct HealthConfig {
    /// URL layanan lokal yang diperiksa tool `system_health_check`.
    #[serde(default)]
    pub urls: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct McpServerConfig {
    /// Nama server; dipakai juga sebagai nama grup tool di `tools = [...]`.
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TriggerType {
    Cron,
    Webhook,
    FileWatch,
    /// Hanya dijalankan manual (CLI `run`) atau lewat webhook.
    Manual,
}

impl TriggerType {
    pub fn as_str(&self) -> &'static str {
        match self {
            TriggerType::Cron => "cron",
            TriggerType::Webhook => "webhook",
            TriggerType::FileWatch => "file_watch",
            TriggerType::Manual => "manual",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SessionMode {
    /// Setiap eksekusi mendapat sesi baru (tanpa memori antar-run).
    #[default]
    PerRun,
    /// Semua eksekusi workflow berbagi satu sesi (memori jangka panjang).
    Persistent,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorkflowConfig {
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub trigger: TriggerType,
    /// Ekspresi cron 6 kolom (detik menit jam tgl bln hari), waktu lokal.
    pub schedule: Option<String>,
    pub watch_path: Option<PathBuf>,
    /// Pindahkan file yang sudah diproses ke folder ini (opsional).
    pub archive_path: Option<PathBuf>,
    /// Proses file yang sudah ada di folder saat aplikasi start.
    #[serde(default)]
    pub process_existing: bool,
    /// Nama agent dari `agents.toml`. Bila diisi, system_prompt/model/tools diambil dari sana
    /// kecuali di-override di workflow.
    pub agent: Option<String>,
    pub system_prompt: Option<String>,
    pub model: Option<String>,
    pub tools: Option<Vec<String>>,
    /// Template input untuk cron (teks yang dikirim sebagai pesan user).
    pub prompt: Option<String>,
    /// Simpan jawaban akhir agent ke folder ini sebagai file `.md` (fallback deterministik).
    pub output_dir: Option<PathBuf>,
    /// Minta LLM menjawab dalam JSON (`response_format = json_object`).
    #[serde(default)]
    pub json_output: bool,
    #[serde(default)]
    pub session: SessionMode,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AgentConfig {
    pub system_prompt: String,
    pub model: Option<String>,
    #[serde(default)]
    pub tools: Vec<String>,
    pub temperature: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
struct AgentsFile {
    #[serde(default)]
    agents: HashMap<String, AgentConfig>,
}

/// Nilai dari environment / `.env`.
#[derive(Debug, Clone, Default)]
pub struct EnvConfig {
    pub database_url: String,
    pub webhook_token: Option<String>,
}

/// Workflow yang sudah digabung dengan definisi agent-nya.
#[derive(Debug, Clone)]
pub struct ResolvedWorkflow {
    pub cfg: WorkflowConfig,
    pub system_prompt: String,
    pub model: String,
    pub tools: Vec<String>,
    pub temperature: Option<f32>,
}

impl AppConfig {
    /// Memuat konfigurasi dari direktori `config/` (atau `CONFIG_DIR`).
    pub fn load(config_dir: &Path) -> Result<Self> {
        let wf_path = config_dir.join("workflows.toml");
        let text = std::fs::read_to_string(&wf_path)
            .with_context(|| format!("gagal membaca {}", wf_path.display()))?;
        let mut cfg: AppConfig = toml::from_str(&text)
            .with_context(|| format!("format TOML tidak valid di {}", wf_path.display()))?;

        let agents_path = config_dir.join("agents.toml");
        if agents_path.exists() {
            let text = std::fs::read_to_string(&agents_path)?;
            let file: AgentsFile = toml::from_str(&text)
                .with_context(|| format!("format TOML tidak valid di {}", agents_path.display()))?;
            cfg.agents.extend(file.agents);
        }

        cfg.apply_env();
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn from_toml_str(text: &str) -> Result<Self> {
        let mut cfg: AppConfig = toml::from_str(text)?;
        cfg.env.database_url = "sqlite::memory:".into();
        cfg.validate()?;
        Ok(cfg)
    }

    fn apply_env(&mut self) {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        if let Some(url) = get("LLM_BASE_URL") {
            self.llm.base_url = Some(url);
        }
        if let Some(model) = get("LLM_MODEL") {
            self.llm.model = model;
        }
        if let Some(bind) = get("SERVER_BIND") {
            self.server.bind = bind;
        }
        self.env.database_url =
            get("DATABASE_URL").unwrap_or_else(|| "sqlite://data/automator.db".into());
        self.env.webhook_token = get("WEBHOOK_TOKEN");
    }

    pub fn validate(&self) -> Result<()> {
        let mut seen = std::collections::HashSet::new();
        for wf in &self.workflows {
            if !seen.insert(&wf.name) {
                bail!("nama workflow duplikat: {}", wf.name);
            }
            if !wf
                .name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                bail!(
                    "nama workflow '{}' hanya boleh huruf, angka, '_' atau '-'",
                    wf.name
                );
            }
            match wf.trigger {
                TriggerType::Cron if wf.schedule.is_none() => {
                    bail!(
                        "workflow '{}' bertipe cron tetapi tidak punya `schedule`",
                        wf.name
                    )
                }
                TriggerType::FileWatch if wf.watch_path.is_none() => {
                    bail!(
                        "workflow '{}' bertipe file_watch tetapi tidak punya `watch_path`",
                        wf.name
                    )
                }
                _ => {}
            }
            if let Some(agent) = &wf.agent
                && !self.agents.contains_key(agent)
            {
                bail!(
                    "workflow '{}' merujuk agent '{}' yang tidak ada di agents.toml",
                    wf.name,
                    agent
                );
            }
            if wf.agent.is_none() && wf.system_prompt.is_none() {
                bail!("workflow '{}' butuh `system_prompt` atau `agent`", wf.name);
            }
        }
        let mut mcp_seen = std::collections::HashSet::new();
        for m in &self.mcp_servers {
            if !mcp_seen.insert(&m.name) {
                bail!("nama MCP server duplikat: {}", m.name);
            }
        }
        if self.engine.max_concurrent_jobs == 0 {
            bail!("engine.max_concurrent_jobs minimal 1");
        }
        Ok(())
    }

    pub fn workflow(&self, name: &str) -> Option<ResolvedWorkflow> {
        let wf = self.workflows.iter().find(|w| w.name == name)?;
        Some(self.resolve(wf))
    }

    pub fn resolve(&self, wf: &WorkflowConfig) -> ResolvedWorkflow {
        let agent = wf.agent.as_ref().and_then(|a| self.agents.get(a));
        ResolvedWorkflow {
            system_prompt: wf
                .system_prompt
                .clone()
                .or_else(|| agent.map(|a| a.system_prompt.clone()))
                .unwrap_or_default(),
            model: wf
                .model
                .clone()
                .or_else(|| agent.and_then(|a| a.model.clone()))
                .unwrap_or_else(|| self.llm.model.clone()),
            tools: wf
                .tools
                .clone()
                .or_else(|| agent.map(|a| a.tools.clone()))
                .unwrap_or_default(),
            temperature: agent.and_then(|a| a.temperature).or(self.llm.temperature),
            cfg: wf.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
[llm]
provider = "ollama"
model = "qwen2.5:7b"

[[workflows]]
name = "laporan"
trigger = "cron"
schedule = "0 0 7 * * *"
system_prompt = "x"
tools = ["http_request"]
"#;

    #[test]
    fn parse_sample() {
        let cfg = AppConfig::from_toml_str(SAMPLE).unwrap();
        assert_eq!(
            cfg.llm.chat_url(),
            "http://localhost:11434/v1/chat/completions"
        );
        let wf = cfg.workflow("laporan").unwrap();
        assert_eq!(wf.model, "qwen2.5:7b");
        assert_eq!(wf.tools, vec!["http_request"]);
        assert_eq!(cfg.engine.max_concurrent_jobs, 1);
    }

    #[test]
    fn cron_without_schedule_rejected() {
        let bad = SAMPLE.replace("schedule = \"0 0 7 * * *\"\n", "");
        assert!(AppConfig::from_toml_str(&bad).is_err());
    }

    #[test]
    fn base_url_with_v1_suffix() {
        let mut cfg = AppConfig::from_toml_str(SAMPLE).unwrap();
        cfg.llm.base_url = Some("http://127.0.0.1:8080/v1/".into());
        assert_eq!(
            cfg.llm.chat_url(),
            "http://127.0.0.1:8080/v1/chat/completions"
        );
    }

    #[test]
    fn bundled_config_is_valid() {
        let text = include_str!("../config/workflows.toml");
        let mut cfg: AppConfig = toml::from_str(text).unwrap();
        let agents: AgentsFile = toml::from_str(include_str!("../config/agents.toml")).unwrap();
        cfg.agents.extend(agents.agents);
        cfg.validate().unwrap();
    }
}
