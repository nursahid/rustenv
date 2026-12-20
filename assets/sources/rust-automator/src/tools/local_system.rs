//! Tool lokal: baca/tulis file (di dalam sandbox), daftar folder, query SQLite read-only,
//! perintah sistem ter-allowlist, dan pemeriksaan kesehatan sistem.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use serde_json::{Map, Value, json};
use sqlx::{Column, Connection, Row, TypeInfo, ValueRef};

use super::{Tool, arg_str};
use crate::config::SandboxConfig;
use crate::db::Repository;
use crate::llm::LlmClient;

// ---------------------------------------------------------------------------
// Sandbox path
// ---------------------------------------------------------------------------

/// Membatasi akses file ke folder-folder yang diizinkan di `sandbox.allowed_paths`.
pub struct Sandbox {
    roots: Vec<PathBuf>,
    max_file_bytes: u64,
}

impl Sandbox {
    pub fn new(cfg: &SandboxConfig) -> Result<Self> {
        let mut roots = Vec::new();
        for p in &cfg.allowed_paths {
            std::fs::create_dir_all(p)
                .with_context(|| format!("gagal membuat folder sandbox {}", p.display()))?;
            roots.push(p.canonicalize()?);
        }
        Ok(Self {
            roots,
            max_file_bytes: cfg.max_file_bytes,
        })
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// Mengubah path dari LLM menjadi path absolut yang dijamin berada di dalam sandbox.
    /// Path relatif ditafsirkan relatif terhadap folder sandbox pertama.
    pub fn resolve(&self, raw: &str) -> Result<PathBuf> {
        let Some(first_root) = self.roots.first() else {
            bail!("tidak ada folder yang diizinkan (sandbox.allowed_paths kosong)");
        };
        let raw_path = Path::new(raw);
        let joined = if raw_path.is_absolute() {
            raw_path.to_path_buf()
        } else {
            // Izinkan path relatif terhadap direktori kerja (mis. "./output_ringkasan/a.md")
            // bila hasilnya masuk sandbox; selain itu tafsirkan relatif ke root pertama.
            let from_cwd = std::env::current_dir()?.join(raw_path);
            match self.anchor(&normalize(&from_cwd)) {
                Ok(p) if self.inside(&p) => return Ok(p),
                _ => first_root.join(raw_path),
            }
        };
        let anchored = self.anchor(&normalize(&joined))?;
        if !self.inside(&anchored) {
            bail!(
                "akses ditolak: '{raw}' berada di luar folder yang diizinkan ({})",
                self.roots
                    .iter()
                    .map(|r| r.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        Ok(anchored)
    }

    fn inside(&self, p: &Path) -> bool {
        self.roots.iter().any(|r| p.starts_with(r))
    }

    /// Kanonikalisasi leluhur terdekat yang sudah ada (mengikuti symlink), lalu
    /// sambungkan sisa komponen yang belum ada.
    fn anchor(&self, p: &Path) -> Result<PathBuf> {
        let mut existing = p.to_path_buf();
        let mut rest = Vec::new();
        while !existing.exists() {
            match (existing.file_name(), existing.parent()) {
                (Some(name), Some(parent)) => {
                    rest.push(name.to_os_string());
                    existing = parent.to_path_buf();
                }
                _ => bail!("path tidak valid: {}", p.display()),
            }
        }
        let mut out = existing.canonicalize()?;
        for part in rest.into_iter().rev() {
            out.push(part);
        }
        Ok(out)
    }
}

/// Normalisasi leksikal: hapus `.` dan selesaikan `..` tanpa menyentuh filesystem.
fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// File tools
// ---------------------------------------------------------------------------

pub struct FileReadTool {
    sandbox: Arc<Sandbox>,
}

impl FileReadTool {
    pub fn new(sandbox: Arc<Sandbox>) -> Self {
        Self { sandbox }
    }
}

#[async_trait]
impl Tool for FileReadTool {
    fn name(&self) -> &str {
        "local_file_reader"
    }
    fn description(&self) -> &str {
        "Membaca isi file teks lokal (hanya di folder yang diizinkan)."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {"path": {"type": "string", "description": "Path file yang dibaca"}},
            "required": ["path"]
        })
    }
    async fn call(&self, args: Value) -> Result<String> {
        let path = self.sandbox.resolve(arg_str(&args, "path")?)?;
        let meta = tokio::fs::metadata(&path)
            .await
            .with_context(|| format!("file tidak ditemukan: {}", path.display()))?;
        if !meta.is_file() {
            bail!("{} bukan file", path.display());
        }
        if meta.len() > self.sandbox.max_file_bytes {
            bail!(
                "file terlalu besar ({} byte, batas {})",
                meta.len(),
                self.sandbox.max_file_bytes
            );
        }
        let bytes = tokio::fs::read(&path).await?;
        match String::from_utf8(bytes) {
            Ok(text) => Ok(text),
            Err(_) => bail!("{} bukan file teks UTF-8", path.display()),
        }
    }
}

pub struct FileWriteTool {
    sandbox: Arc<Sandbox>,
}

impl FileWriteTool {
    pub fn new(sandbox: Arc<Sandbox>) -> Self {
        Self { sandbox }
    }
}

#[async_trait]
impl Tool for FileWriteTool {
    fn name(&self) -> &str {
        "local_file_writer"
    }
    fn description(&self) -> &str {
        "Menulis (atau menambahkan) teks ke file lokal di folder yang diizinkan. Folder dibuat otomatis."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Path file tujuan"},
                "content": {"type": "string", "description": "Isi file"},
                "append": {"type": "boolean", "description": "true = tambahkan di akhir file, default false (timpa)"}
            },
            "required": ["path", "content"]
        })
    }
    async fn call(&self, args: Value) -> Result<String> {
        let path = self.sandbox.resolve(arg_str(&args, "path")?)?;
        let content = arg_str(&args, "content")?;
        let append = args.get("append").and_then(Value::as_bool).unwrap_or(false);
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        if append {
            use tokio::io::AsyncWriteExt;
            let mut f = tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .await?;
            f.write_all(content.as_bytes()).await?;
        } else {
            // Tulis ke file sementara lalu rename agar tidak ada file setengah jadi.
            let tmp = path.with_extension(format!(
                "{}.tmp",
                path.extension().and_then(|e| e.to_str()).unwrap_or("")
            ));
            tokio::fs::write(&tmp, content).await?;
            tokio::fs::rename(&tmp, &path).await?;
        }
        Ok(json!({"ok": true, "path": path.display().to_string(), "bytes": content.len(), "append": append}).to_string())
    }
}

pub struct ListDirTool {
    sandbox: Arc<Sandbox>,
}

impl ListDirTool {
    pub fn new(sandbox: Arc<Sandbox>) -> Self {
        Self { sandbox }
    }
}

#[async_trait]
impl Tool for ListDirTool {
    fn name(&self) -> &str {
        "list_directory"
    }
    fn description(&self) -> &str {
        "Menampilkan daftar file dan folder di sebuah direktori lokal yang diizinkan."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {"path": {"type": "string", "description": "Direktori; kosongkan untuk folder sandbox utama"}}
        })
    }
    async fn call(&self, args: Value) -> Result<String> {
        let raw = args.get("path").and_then(Value::as_str).unwrap_or(".");
        let path = self.sandbox.resolve(raw)?;
        let mut rd = tokio::fs::read_dir(&path).await?;
        let mut entries = Vec::new();
        while let Some(e) = rd.next_entry().await? {
            let meta = e.metadata().await?;
            entries.push(json!({
                "name": e.file_name().to_string_lossy(),
                "type": if meta.is_dir() { "dir" } else { "file" },
                "size": meta.len(),
            }));
            if entries.len() >= 500 {
                break;
            }
        }
        Ok(json!({"path": path.display().to_string(), "entries": entries}).to_string())
    }
}

// ---------------------------------------------------------------------------
// SQLite read-only query
// ---------------------------------------------------------------------------

pub struct SqliteQueryTool {
    databases: HashMap<String, PathBuf>,
}

impl SqliteQueryTool {
    pub fn new(databases: HashMap<String, PathBuf>) -> Self {
        Self { databases }
    }
}

fn is_read_only_sql(sql: &str) -> bool {
    let s = sql.trim().trim_end_matches(';').trim();
    if s.contains(';') {
        return false; // satu statement saja
    }
    let lower = s.to_ascii_lowercase();
    lower.starts_with("select") || lower.starts_with("with") || lower.starts_with("explain")
}

#[async_trait]
impl Tool for SqliteQueryTool {
    fn name(&self) -> &str {
        "sqlite_query"
    }
    fn description(&self) -> &str {
        "Menjalankan query SELECT read-only ke database SQLite lokal yang terdaftar dan mengembalikan baris dalam JSON."
    }
    fn parameters(&self) -> Value {
        let names: Vec<&String> = self.databases.keys().collect();
        json!({
            "type": "object",
            "properties": {
                "database": {"type": "string", "enum": names, "description": "Nama database terdaftar"},
                "sql": {"type": "string", "description": "Satu statement SELECT/WITH"},
                "limit": {"type": "integer", "description": "Maksimum baris (default 100, maks 1000)"}
            },
            "required": ["database", "sql"]
        })
    }
    async fn call(&self, args: Value) -> Result<String> {
        let db = arg_str(&args, "database")?;
        let sql = arg_str(&args, "sql")?;
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(100)
            .min(1000) as usize;
        let Some(path) = self.databases.get(db) else {
            bail!("database '{db}' tidak terdaftar di sandbox.sqlite_databases");
        };
        if !is_read_only_sql(sql) {
            bail!("hanya satu statement SELECT/WITH yang diizinkan");
        }
        let opts = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(path)
            .read_only(true)
            .create_if_missing(false);
        let mut conn = sqlx::SqliteConnection::connect_with(&opts).await?;
        sqlx::query("PRAGMA query_only = ON")
            .execute(&mut conn)
            .await?;

        // SQL berasal dari LLM: sudah dibatasi ke satu SELECT/WITH di atas, dan koneksi
        // dibuka read-only + `query_only`, sehingga tidak dapat mengubah data.
        let rows = sqlx::query(sqlx::AssertSqlSafe(sql.to_string()))
            .fetch_all(&mut conn)
            .await?;
        let total = rows.len();
        let mut out = Vec::new();
        for row in rows.iter().take(limit) {
            let mut obj = Map::new();
            for (i, col) in row.columns().iter().enumerate() {
                let raw = row.try_get_raw(i)?;
                let v = if raw.is_null() {
                    Value::Null
                } else {
                    match raw.type_info().name() {
                        "INTEGER" | "BOOLEAN" => json!(row.try_get::<i64, _>(i)?),
                        "REAL" => json!(row.try_get::<f64, _>(i)?),
                        "BLOB" => json!(format!(
                            "<blob {} byte>",
                            row.try_get::<Vec<u8>, _>(i)?.len()
                        )),
                        _ => json!(row.try_get::<String, _>(i).unwrap_or_default()),
                    }
                };
                obj.insert(col.name().to_string(), v);
            }
            out.push(Value::Object(obj));
        }
        conn.close().await.ok();
        Ok(json!({"rows": out, "row_count": total, "truncated": total > limit}).to_string())
    }
}

// ---------------------------------------------------------------------------
// Shell command (allowlist, tanpa interpreter shell)
// ---------------------------------------------------------------------------

pub struct ShellCommandTool {
    allowed: Vec<String>,
    sandbox: Arc<Sandbox>,
}

impl ShellCommandTool {
    pub fn new(allowed: Vec<String>, sandbox: Arc<Sandbox>) -> Self {
        Self { allowed, sandbox }
    }
}

#[async_trait]
impl Tool for ShellCommandTool {
    fn name(&self) -> &str {
        "shell_command"
    }
    fn description(&self) -> &str {
        "Menjalankan program sistem yang diizinkan (tanpa shell) dan mengembalikan stdout/stderr."
    }
    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "command": {"type": "string", "enum": self.allowed, "description": "Nama program"},
                "args": {"type": "array", "items": {"type": "string"}, "description": "Argumen program"},
                "cwd": {"type": "string", "description": "Direktori kerja (di dalam sandbox)"}
            },
            "required": ["command"]
        })
    }
    async fn call(&self, args: Value) -> Result<String> {
        let command = arg_str(&args, "command")?;
        if !self.allowed.iter().any(|c| c == command) {
            bail!("program '{command}' tidak ada di sandbox.allowed_commands");
        }
        let argv: Vec<String> = args
            .get("args")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let cwd = match args.get("cwd").and_then(Value::as_str) {
            Some(c) => self.sandbox.resolve(c)?,
            None => self.sandbox.roots()[0].clone(),
        };
        let child = tokio::process::Command::new(command)
            .args(&argv)
            .current_dir(&cwd)
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true)
            .output();
        let out = tokio::time::timeout(Duration::from_secs(60), child)
            .await
            .context("perintah melebihi batas waktu 60 detik")??;
        let cap = |b: &[u8]| crate::llm::truncate(&String::from_utf8_lossy(b), 8000);
        Ok(json!({
            "exit_code": out.status.code(),
            "stdout": cap(&out.stdout),
            "stderr": cap(&out.stderr),
        })
        .to_string())
    }
}

// ---------------------------------------------------------------------------
// System health check
// ---------------------------------------------------------------------------

static STARTED: OnceLock<Instant> = OnceLock::new();

pub fn mark_started() {
    STARTED.get_or_init(Instant::now);
}

pub struct SystemHealthTool {
    repo: Repository,
    llm: LlmClient,
    urls: Vec<String>,
    mcp_servers: Vec<String>,
    http: reqwest::Client,
}

impl SystemHealthTool {
    pub fn new(
        repo: Repository,
        llm: LlmClient,
        urls: Vec<String>,
        mcp_servers: Vec<String>,
    ) -> Result<Self> {
        Ok(Self {
            repo,
            llm,
            urls,
            mcp_servers,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
                .build()?,
        })
    }
}

#[async_trait]
impl Tool for SystemHealthTool {
    fn name(&self) -> &str {
        "system_health_check"
    }
    fn description(&self) -> &str {
        "Memeriksa status layanan lokal: server LLM, database, URL layanan yang dipantau, serta statistik job terakhir."
    }
    fn parameters(&self) -> Value {
        json!({"type": "object", "properties": {}})
    }
    async fn call(&self, _args: Value) -> Result<String> {
        let llm = match self.llm.health().await {
            Ok(m) => json!({"ok": true, "detail": m}),
            Err(e) => json!({"ok": false, "detail": e.to_string()}),
        };
        let db = match self.repo.ping().await {
            Ok(()) => json!({"ok": true}),
            Err(e) => json!({"ok": false, "detail": e.to_string()}),
        };
        let mut services = Vec::new();
        for url in &self.urls {
            let started = Instant::now();
            let r = self.http.get(url).send().await;
            services.push(match r {
                Ok(resp) => json!({
                    "url": url,
                    "ok": resp.status().is_success(),
                    "status": resp.status().as_u16(),
                    "latency_ms": started.elapsed().as_millis() as u64,
                }),
                Err(e) => json!({"url": url, "ok": false, "error": e.to_string()}),
            });
        }
        let recent: Vec<Value> = self
            .repo
            .recent_logs(None, 20)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|l| json!({"workflow": l.workflow_name, "status": l.status, "at": l.finished_at.or(l.queued_at)}))
            .collect();
        let failed = recent.iter().filter(|r| r["status"] == "failed").count();

        Ok(json!({
            "time": chrono::Local::now().to_rfc3339(),
            "os": std::env::consts::OS,
            "uptime_secs": STARTED.get().map(|s| s.elapsed().as_secs()).unwrap_or(0),
            "llm": llm,
            "database": db,
            "mcp_servers": self.mcp_servers,
            "services": services,
            "recent_jobs": {"count": recent.len(), "failed": failed, "items": recent},
        })
        .to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox(dir: &Path) -> Sandbox {
        Sandbox::new(&SandboxConfig {
            allowed_paths: vec![dir.to_path_buf()],
            ..Default::default()
        })
        .unwrap()
    }

    #[test]
    fn sandbox_blocks_escape() {
        let tmp = std::env::temp_dir().join(format!("ra-test-{}", uuid::Uuid::new_v4()));
        let sb = sandbox(&tmp);
        assert!(sb.resolve("catatan/a.txt").is_ok());
        assert!(sb.resolve(&tmp.join("x.md").display().to_string()).is_ok());
        assert!(sb.resolve("../luar.txt").is_err());
        assert!(sb.resolve("a/../../luar.txt").is_err());
        assert!(sb.resolve("/etc/passwd").is_err());
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[tokio::test]
    async fn write_then_read() {
        let tmp = std::env::temp_dir().join(format!("ra-test-{}", uuid::Uuid::new_v4()));
        let sb = Arc::new(sandbox(&tmp));
        let w = FileWriteTool::new(sb.clone());
        w.call(json!({"path": "sub/r.md", "content": "halo"}))
            .await
            .unwrap();
        w.call(json!({"path": "sub/r.md", "content": " dunia", "append": true}))
            .await
            .unwrap();
        let r = FileReadTool::new(sb.clone());
        assert_eq!(
            r.call(json!({"path": "sub/r.md"})).await.unwrap(),
            "halo dunia"
        );
        let l = ListDirTool::new(sb);
        assert!(
            l.call(json!({"path": "sub"}))
                .await
                .unwrap()
                .contains("r.md")
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn read_only_sql_filter() {
        assert!(is_read_only_sql("SELECT * FROM t;"));
        assert!(is_read_only_sql("with x as (select 1) select * from x"));
        assert!(!is_read_only_sql("DELETE FROM t"));
        assert!(!is_read_only_sql("select 1; drop table t"));
    }

    #[tokio::test]
    async fn sqlite_query_reads_rows() {
        let tmp = std::env::temp_dir().join(format!("ra-db-{}.db", uuid::Uuid::new_v4()));
        {
            let opts = sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&tmp)
                .create_if_missing(true);
            let mut c = sqlx::SqliteConnection::connect_with(&opts).await.unwrap();
            sqlx::query("CREATE TABLE t (id INTEGER, nama TEXT, harga REAL)")
                .execute(&mut c)
                .await
                .unwrap();
            sqlx::query("INSERT INTO t VALUES (1, 'buku', 35000.5), (2, NULL, 1.0)")
                .execute(&mut c)
                .await
                .unwrap();
            c.close().await.unwrap();
        }
        let tool = SqliteQueryTool::new(HashMap::from([("toko".to_string(), tmp.clone())]));
        let out: Value = serde_json::from_str(
            &tool
                .call(json!({"database": "toko", "sql": "SELECT * FROM t ORDER BY id"}))
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(out["rows"][0]["nama"], "buku");
        assert_eq!(out["rows"][1]["nama"], Value::Null);
        assert_eq!(out["rows"][0]["harga"], 35000.5);
        assert!(
            tool.call(json!({"database": "toko", "sql": "DELETE FROM t"}))
                .await
                .is_err()
        );
        std::fs::remove_file(&tmp).ok();
    }
}
