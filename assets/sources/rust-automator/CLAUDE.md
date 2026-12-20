# CLAUDE.md — panduan untuk AI coding CLI di proyek ini

## Ringkas
Mesin otomasi AI lokal (Rust 2024, tokio). Alur: trigger (webhook/cron/file) → `Engine::submit`
→ antrean di tabel `execution_logs` → worker → `AgentRunner::run` → LLM (OpenAI-compatible) ⇄ tools.

## Aturan crate
- HTTP server: `axum` 0.8 (path param `{id}`, bukan `:id`).
- LLM: klien sendiri di `src/llm/mod.rs` via `reqwest` ke `/v1/chat/completions` (Ollama & llama-server). Jangan tambah SDK LLM lain tanpa alasan.
- DB: `sqlx` 0.9 SQLite, **query runtime** (`sqlx::query`, bukan macro `query!`), SQL harus literal; SQL dinamis wajib dibungkus `sqlx::AssertSqlSafe` dengan alasan tertulis.
- Migrasi: file baru `migrations/00N_*.sql`, jangan ubah file lama.
- MCP: `rmcp` 3.x fitur `client` + `transport-child-process`.
- Cron: `tokio-cron-scheduler`, ekspresi 6 kolom, waktu lokal.
- Error: `anyhow` di aplikasi; pesan error untuk pengguna dalam Bahasa Indonesia.
- Log: `tracing` dengan field terstruktur (`job_id`, `workflow`, `tool`).

## Menambah tool baru
1. Buat struct di `src/tools/`, implementasikan trait `tools::Tool` (`name`, `description`, `parameters` JSON Schema, `call`).
2. Daftarkan di `tools::native_tools`.
3. Tool yang menyentuh file **wajib** memakai `Sandbox::resolve`. Tool jaringan/perintah harus menghormati allowlist di `SandboxConfig`.
4. Tambahkan unit test di modul yang sama.

## Perintah
- `cargo check --message-format=short` — perbaikan cepat
- `cargo test` — termasuk `tests/e2e.rs` (LLM tiruan, tanpa model asli)
- `cargo clippy --all-targets` harus bersih
