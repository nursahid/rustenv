//! Entry point: inisialisasi DB, server Axum, scheduler, file watcher, dan worker.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use tracing_subscriber::EnvFilter;

use rust_automator::app::App;
use rust_automator::config::{AppConfig, TriggerType};
use rust_automator::engine::shutdown;
use rust_automator::tools::local_system;

const HELP: &str = "\
rust-automator — Rust AI Automation Engine (lokal, Ollama / llama.cpp + MCP)

PEMAKAIAN:
  rust-automator [PERINTAH]

PERINTAH:
  serve                         Jalankan semua trigger: webhook, cron, file watcher (default)
  run <workflow> [input...]     Jalankan satu workflow sekali dan cetak hasilnya
        --session <id>          Lanjutkan sesi percakapan tertentu (memori)
  check                         Uji koneksi LLM, database, MCP server, dan daftar tool
  workflows                     Tampilkan workflow yang terdaftar
  logs [jumlah]                 Tampilkan riwayat eksekusi terakhir (default 20)
  help                          Tampilkan bantuan ini

ENVIRONMENT (.env):
  CONFIG_DIR     Folder konfigurasi (default: config)
  DATABASE_URL   Default: sqlite://data/automator.db
  WEBHOOK_TOKEN  Bearer token untuk /webhook dan /api
  LLM_BASE_URL, LLM_MODEL, SERVER_BIND  Override nilai di workflows.toml
  RUST_LOG       Level log, mis. info atau debug
";

#[tokio::main]
async fn main() {
    if let Err(e) = real_main().await {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

async fn real_main() -> Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn,tokio_cron_scheduler=warn")),
        )
        .with_target(false)
        .init();
    local_system::mark_started();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("serve");
    if matches!(command, "help" | "-h" | "--help") {
        print!("{HELP}");
        return Ok(());
    }
    if command == "--version" || command == "-V" {
        println!("rust-automator {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let config_dir = PathBuf::from(std::env::var("CONFIG_DIR").unwrap_or_else(|_| "config".into()));
    let cfg = AppConfig::load(&config_dir)?;

    match command {
        "serve" => serve(cfg).await,
        "run" => run_once(cfg, &args[1..]).await,
        "check" => check(cfg).await,
        "workflows" => {
            for w in &cfg.workflows {
                let r = cfg.resolve(w);
                println!(
                    "{:<28} {:<10} {:<8} model={} tools=[{}]{}",
                    w.name,
                    w.trigger.as_str(),
                    if w.enabled { "aktif" } else { "nonaktif" },
                    r.model,
                    r.tools.join(", "),
                    w.schedule
                        .as_ref()
                        .map(|s| format!(" jadwal='{s}'"))
                        .unwrap_or_default()
                );
            }
            Ok(())
        }
        "logs" => {
            let n: i64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(20);
            let pool = rust_automator::db::connect(&cfg.env.database_url).await?;
            let repo = rust_automator::db::Repository::new(pool);
            for l in repo.recent_logs(None, n).await? {
                let detail = l.error_message.or(l.output_result).unwrap_or_default();
                println!(
                    "#{:<5} {:<20} {:<26} {:<10} {:<8} {}",
                    l.id,
                    l.queued_at.unwrap_or_default(),
                    l.workflow_name,
                    l.trigger_type,
                    l.status,
                    rust_automator::llm::truncate(&detail.replace('\n', " "), 80)
                );
            }
            Ok(())
        }
        other => bail!("perintah tidak dikenal: '{other}'. Jalankan `rust-automator help`."),
    }
}

async fn serve(cfg: AppConfig) -> Result<()> {
    let App { engine, mcp } = App::build(cfg).await?;
    let (trigger, token) = shutdown::channel();

    let worker = tokio::spawn(engine.clone().run_worker(token.clone()));
    let triggers = tokio::spawn(rust_automator::triggers::run_all(
        engine.clone(),
        token.clone(),
    ));

    tracing::info!(
        workflows = engine.config().workflows.iter().filter(|w| w.enabled).count(),
        mcp = ?mcp.connected(),
        "rust-automator berjalan — tekan Ctrl+C untuk berhenti"
    );

    tokio::select! {
        _ = shutdown_signal() => tracing::info!("sinyal berhenti diterima"),
        res = triggers => {
            match res {
                Ok(Ok(())) => {}
                Ok(Err(e)) => tracing::error!(error = %format!("{e:#}"), "trigger berhenti karena error"),
                Err(e) => tracing::error!(error = %e, "trigger panic"),
            }
        }
    }
    trigger.fire();
    let _ = tokio::time::timeout(Duration::from_secs(35), worker).await;
    mcp.shutdown().await;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("signal handler");
        tokio::select! {
            _ = ctrl_c => {},
            _ = term.recv() => {},
        }
    }
    #[cfg(not(unix))]
    ctrl_c.await;
}

async fn run_once(cfg: AppConfig, args: &[String]) -> Result<()> {
    let Some(workflow) = args.first() else {
        bail!("pemakaian: rust-automator run <workflow> [input...] [--session <id>]");
    };
    let mut session = None;
    let mut words = Vec::new();
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        if a == "--session" {
            session = Some(it.next().context("--session butuh nilai")?.clone());
        } else {
            words.push(a.clone());
        }
    }
    let input = if words.is_empty() {
        cfg.workflows
            .iter()
            .find(|w| &w.name == workflow)
            .and_then(|w| w.prompt.clone())
            .unwrap_or_else(|| "Jalankan tugas sesuai instruksi sistem.".into())
    } else {
        words.join(" ")
    };

    let App { engine, mcp } = App::build(cfg).await?;
    let (trigger, token) = shutdown::channel();
    let worker = tokio::spawn(engine.clone().run_worker(token));

    let job_id = engine
        .submit(workflow, TriggerType::Manual, session.as_deref(), &input)
        .await?;
    let result = engine.wait(job_id, Duration::from_secs(3600)).await;
    trigger.fire();
    let _ = worker.await;
    mcp.shutdown().await;

    let result = result?;
    match result.status {
        "success" => {
            println!("{}", result.output.unwrap_or_default());
            if let Some(s) = result.session_id {
                eprintln!("\n[job #{job_id} sukses · sesi: {s}]");
            }
            Ok(())
        }
        _ => bail!("job #{job_id} gagal: {}", result.error.unwrap_or_default()),
    }
}

async fn check(cfg: AppConfig) -> Result<()> {
    println!("Konfigurasi : OK ({} workflow)", cfg.workflows.len());
    println!("LLM         : {} → {}", cfg.llm.model, cfg.llm.chat_url());
    let App { engine, mcp } = App::build(cfg).await?;
    let runner = engine.runner();

    match runner.llm().health().await {
        Ok(m) => println!("  status    : {m}"),
        Err(e) => println!("  status    : GAGAL — {e:#}"),
    }

    // Uji chat completion singkat.
    let opts = rust_automator::llm::ChatOptions {
        model: runner.llm().config().model.clone(),
        ..Default::default()
    };
    let msgs = [rust_automator::llm::ChatMessage::user(
        "Balas hanya dengan kata: OK",
    )];
    match tokio::time::timeout(
        Duration::from_secs(120),
        runner.llm().chat(&msgs, &[], &opts),
    )
    .await
    {
        Ok(Ok(r)) => println!(
            "  chat      : OK → {:?}",
            rust_automator::llm::truncate(r.text().trim(), 60)
        ),
        Ok(Err(e)) => println!("  chat      : GAGAL — {e:#}"),
        Err(_) => println!("  chat      : GAGAL — tidak ada respons dalam 120 detik"),
    }

    match engine.repo().ping().await {
        Ok(()) => println!("Database    : OK ({})", engine.config().env.database_url),
        Err(e) => println!("Database    : GAGAL — {e:#}"),
    }
    println!(
        "Webhook     : {} (token {})",
        engine.config().server.bind,
        if engine.config().env.webhook_token.is_some() {
            "terpasang"
        } else {
            "BELUM diatur"
        }
    );
    println!(
        "MCP server  : {}",
        if mcp.connected().is_empty() {
            "-".into()
        } else {
            mcp.connected().join(", ")
        }
    );
    println!("Tools       :");
    for name in runner.tools().names() {
        println!("  - {name}");
    }
    mcp.shutdown().await;
    Ok(())
}
