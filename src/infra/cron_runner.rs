// Background Cron command executor (BL-08 / Fase 3).

use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct CronOutcome {
    pub job_name: String,
    pub result: Result<String, String>,
}

pub struct CronRunner {
    tx: Sender<CronOutcome>,
    rx: Receiver<CronOutcome>,
}

impl Default for CronRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl CronRunner {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx }
    }

    /// Launch a cron command on a background thread so the UI never blocks.
    pub fn run(&self, job_name: String, command: String) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = execute_command(&command);
            let _ = tx.send(CronOutcome { job_name, result });
        });
    }

    /// Drain any completed cron job outcomes.
    pub fn poll(&self) -> Vec<CronOutcome> {
        let mut out = Vec::new();
        while let Ok(item) = self.rx.try_recv() {
            out.push(item);
        }
        out
    }
}

fn execute_command(command: &str) -> Result<String, String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err("empty command".to_string());
    }
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("cmd.exe");
        c.args(["/C", trimmed]);
        c.creation_flags(CREATE_NO_WINDOW);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("sh");
        c.args(["-c", trimmed]);
        c
    };

    let output = cmd.output().map_err(|e| format!("failed to run: {}", e))?;
    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(if stdout.is_empty() {
            "ok".to_string()
        } else {
            stdout.lines().next().unwrap_or("ok").to_string()
        })
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let code = output.status.code().unwrap_or(-1);
        Err(if stderr.is_empty() {
            format!("exit code {}", code)
        } else {
            format!("exit {}: {}", code, stderr.lines().next().unwrap_or(""))
        })
    }
}
