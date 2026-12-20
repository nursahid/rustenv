//! Siklus eksekusi agent: LLM → tool call → hasil tool → LLM … sampai jawaban akhir.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::json;

use super::{ChatMessage, ChatOptions, LlmClient, truncate};
use crate::config::{EngineConfig, ResolvedWorkflow};
use crate::db::Repository;
use crate::tools::{Tool, ToolRegistry};

const TOOL_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone)]
pub struct AgentRunner {
    llm: LlmClient,
    tools: Arc<ToolRegistry>,
    repo: Repository,
    engine: EngineConfig,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunOutcome {
    pub output: String,
    pub steps: usize,
    pub tool_calls: Vec<String>,
    pub saved_to: Option<String>,
}

impl AgentRunner {
    pub fn new(
        llm: LlmClient,
        tools: Arc<ToolRegistry>,
        repo: Repository,
        engine: EngineConfig,
    ) -> Self {
        Self {
            llm,
            tools,
            repo,
            engine,
        }
    }

    pub fn tools(&self) -> &ToolRegistry {
        &self.tools
    }

    pub fn llm(&self) -> &LlmClient {
        &self.llm
    }

    pub async fn run(
        &self,
        wf: &ResolvedWorkflow,
        session_id: &str,
        input: &str,
    ) -> Result<RunOutcome> {
        let tools: Vec<Arc<dyn Tool>> = self.tools.resolve(&wf.tools)?;
        let specs: Vec<_> = tools.iter().map(|t| t.spec()).collect();
        let opts = ChatOptions {
            model: wf.model.clone(),
            temperature: wf.temperature,
            max_tokens: None,
            json_output: wf.cfg.json_output,
        };

        self.repo.ensure_session(session_id, &wf.cfg.name).await?;

        let mut messages = vec![ChatMessage::system(self.system_prompt(wf, &specs))];
        for m in self
            .repo
            .conversation_history(session_id, self.engine.memory_window)
            .await?
        {
            messages.push(ChatMessage {
                role: m.role,
                content: Some(m.content),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            });
        }
        messages.push(ChatMessage::user(input));
        self.repo
            .add_message(session_id, "user", input, None)
            .await?;

        let mut called = Vec::new();
        for step in 1..=self.engine.max_steps {
            tracing::debug!(workflow = %wf.cfg.name, step, "memanggil LLM");
            let reply = self.llm.chat(&messages, &specs, &opts).await?;

            let Some(calls) = reply.tool_calls.clone() else {
                let output = strip_thinking(reply.text());
                self.repo
                    .add_message(session_id, "assistant", &output, None)
                    .await?;
                let saved_to = self.save_output(wf, &output).await?;
                return Ok(RunOutcome {
                    output,
                    steps: step,
                    tool_calls: called,
                    saved_to,
                });
            };

            let meta = json!({ "tool_calls": calls });
            self.repo
                .add_message(session_id, "assistant", reply.text(), Some(&meta))
                .await?;
            messages.push(reply);

            for call in calls {
                let name = call.function.name.clone();
                called.push(name.clone());
                let result = self.execute_tool(&tools, &call.function).await;
                let (text, ok) = match result {
                    Ok(t) => (truncate(&t, self.engine.max_tool_output_chars), true),
                    Err(e) => (format!("ERROR: {e:#}"), false),
                };
                tracing::info!(workflow = %wf.cfg.name, tool = %name, ok, "tool dieksekusi");
                let meta = json!({ "tool_call_id": call.id, "tool": name, "ok": ok });
                self.repo
                    .add_message(session_id, "tool", &text, Some(&meta))
                    .await?;
                messages.push(ChatMessage::tool(&call.id, &name, text));
            }
        }

        // Batas langkah tercapai: minta jawaban akhir tanpa tool.
        messages.push(ChatMessage::user(
            "Batas jumlah langkah tercapai. Jangan memanggil tool lagi; berikan jawaban akhir berdasarkan informasi yang sudah ada.",
        ));
        let reply = self.llm.chat(&messages, &[], &opts).await?;
        let output = strip_thinking(reply.text());
        self.repo
            .add_message(session_id, "assistant", &output, None)
            .await?;
        let saved_to = self.save_output(wf, &output).await?;
        Ok(RunOutcome {
            output,
            steps: self.engine.max_steps + 1,
            tool_calls: called,
            saved_to,
        })
    }

    async fn execute_tool(
        &self,
        tools: &[Arc<dyn Tool>],
        f: &super::FunctionCall,
    ) -> Result<String> {
        let tool = tools
            .iter()
            .find(|t| t.name() == f.name)
            .with_context(|| format!("tool '{}' tidak tersedia untuk workflow ini", f.name))?;
        let args = f.parsed_arguments()?;
        tokio::time::timeout(TOOL_TIMEOUT, tool.call(args))
            .await
            .with_context(|| {
                format!(
                    "tool '{}' melebihi batas waktu {}s",
                    f.name,
                    TOOL_TIMEOUT.as_secs()
                )
            })?
    }

    fn system_prompt(&self, wf: &ResolvedWorkflow, specs: &[super::ToolSpec]) -> String {
        let mut s = wf.system_prompt.trim().to_string();
        s.push_str(&format!(
            "\n\nWaktu saat ini: {}.",
            chrono::Local::now().format("%A, %d %B %Y %H:%M (%z)")
        ));
        if !specs.is_empty() {
            s.push_str(
                "\nGunakan tool yang tersedia bila diperlukan. Setelah selesai, berikan jawaban akhir yang ringkas tanpa memanggil tool lagi.",
            );
        }
        s
    }

    async fn save_output(&self, wf: &ResolvedWorkflow, output: &str) -> Result<Option<String>> {
        let Some(dir) = &wf.cfg.output_dir else {
            return Ok(None);
        };
        tokio::fs::create_dir_all(dir).await?;
        let ext = if wf.cfg.json_output { "json" } else { "md" };
        let path = dir.join(format!(
            "{}_{}.{ext}",
            wf.cfg.name,
            chrono::Local::now().format("%Y%m%d_%H%M%S_%3f")
        ));
        tokio::fs::write(&path, output).await?;
        Ok(Some(path.display().to_string()))
    }
}

/// Model penalaran (Qwen3, DeepSeek-R1) sering menyertakan blok `<think>…</think>`.
fn strip_thinking(text: &str) -> String {
    let mut out = text.to_string();
    while let (Some(start), Some(end)) = (out.find("<think>"), out.find("</think>")) {
        if end < start {
            break;
        }
        out.replace_range(start..end + "</think>".len(), "");
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::strip_thinking;

    #[test]
    fn strips_think_blocks() {
        assert_eq!(strip_thinking("<think>hmm</think>\nJawaban"), "Jawaban");
        assert_eq!(strip_thinking("biasa"), "biasa");
    }
}
