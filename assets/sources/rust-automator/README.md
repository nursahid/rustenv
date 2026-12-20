# rust-automator — Rust AI Automation Engine

Mesin otomasi AI **100% lokal & open-source** dalam satu binary Rust. Agent berjalan di atas
**Ollama** atau **llama.cpp (`llama-server`)**, dapat memanggil tool bawaan maupun tool dari
**MCP server**, dan dipicu oleh **webhook**, **jadwal cron**, atau **file baru di folder**.
Semua riwayat percakapan, antrean job, dan log eksekusi tersimpan di **SQLite**.

```
 Webhook (Axum) ─┐
 Cron scheduler ─┼─► Antrean job (SQLite) ─► Worker ─► Agent loop ─► LLM lokal (Ollama / llama.cpp)
 File watcher ───┘                                       │
                                                         └─► Tools: http_request, file, sqlite_query,
                                                             system_health_check, shell_command, MCP (rmcp)
```

## Fitur

| Fitur | Keterangan |
|---|---|
| LLM lokal | Ollama & `llama-server` lewat endpoint kompatibel OpenAI `/v1/chat/completions` (tool calling, `json_object`) |
| Agent loop | LLM → tool call → hasil tool → LLM, dibatasi `max_steps`; blok `<think>` model penalaran dibuang otomatis |
| MCP | Klien `rmcp` (stdio). Tool tiap server bernama `<server>__<tool>`; tulis nama server di `tools` untuk memakai semuanya |
| Trigger | `webhook` (Bearer token), `cron` (6 kolom, waktu lokal), `file_watch` (debounce + arsip), `manual` (CLI) |
| Antrean persisten | Job disimpan di `execution_logs` dengan status `queued → running → success/failed` |
| Memori agen | Tabel `messages`; sesi `per_run` atau `persistent`, atau lanjutkan sesi via `session_id` |
| Keamanan | Sandbox folder untuk tool file, allowlist host HTTP & program shell, query SQLite read-only |

## Mulai cepat

1. **Pasang Rust** (≥ 1.88) dan **Ollama**, lalu unduh model yang mendukung tool calling:
   ```bash
   ollama pull qwen2.5:7b
   ```
   Atau jalankan llama.cpp: `llama-server -m model.gguf --jinja --port 8080`
   (opsi `--jinja` wajib agar tool calling aktif), lalu ubah `[llm]` menjadi
   `provider = "llamacpp"` dan `base_url = "http://localhost:8080"`.

2. **Siapkan konfigurasi**
   ```bash
   cp .env.example .env      # Windows: copy .env.example .env
   # isi WEBHOOK_TOKEN dengan token acak yang panjang
   ```

3. **Uji koneksi** (Fase 1 roadmap):
   ```bash
   cargo run -- check
   ```

4. **Jalankan**
   ```bash
   cargo run -- serve
   ```

## Perintah CLI

| Perintah | Fungsi |
|---|---|
| `rust-automator serve` | Menjalankan webhook, cron, file watcher, dan worker (default) |
| `rust-automator run <workflow> [input] [--session id]` | Menjalankan satu workflow sekali dan mencetak hasil |
| `rust-automator check` | Uji LLM, database, MCP, daftar tool |
| `rust-automator workflows` | Daftar workflow |
| `rust-automator logs [n]` | Riwayat eksekusi terakhir |

Contoh:
```bash
rust-automator run ekstrak_data_json "Budi membayar Rp350.000 pada 12 Desember untuk sewa alat"
rust-automator run asisten_chat "cek status sistem" --session demo-1
```

## API HTTP

Semua endpoint kecuali `/health` membutuhkan header `Authorization: Bearer <WEBHOOK_TOKEN>`.

| Metode & path | Fungsi |
|---|---|
| `GET /health` | Status aplikasi |
| `POST /webhook/{workflow}` | Memicu workflow. Body JSON dengan `message`/`input`/`prompt` (opsional `session_id`), JSON lain, atau teks biasa |
| `POST /webhook/{workflow}?wait=true&timeout=300` | Sama, tetapi menunggu hasil |
| `GET /api/jobs?workflow=&limit=` | Riwayat job |
| `GET /api/jobs/{id}` | Status & hasil satu job |
| `GET /api/sessions/{id}/messages` | Riwayat percakapan sesi (termasuk tool call) |
| `GET /api/workflows`, `GET /api/tools` | Daftar workflow dan tool |

```bash
curl -X POST "http://127.0.0.1:8088/webhook/asisten_chat?wait=true" \
  -H "Authorization: Bearer $WEBHOOK_TOKEN" -H "Content-Type: application/json" \
  -d '{"message": "Bagaimana status layanan lokal?", "session_id": "chat-andi"}'
```

PowerShell:
```powershell
$h = @{ Authorization = "Bearer $env:WEBHOOK_TOKEN" }
Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:8088/webhook/asisten_chat?wait=true" `
  -Headers $h -ContentType "application/json" -Body '{"message":"halo"}'
```

## Konfigurasi

- `config/workflows.toml` — `[llm]`, `[server]`, `[engine]`, `[sandbox]`, `[health]`, `[[mcp_servers]]`, `[[workflows]]`
- `config/agents.toml` — agent yang dapat dipakai ulang (`agent = "nama"` di workflow)

Opsi workflow:

| Opsi | Keterangan |
|---|---|
| `trigger` | `cron` \| `webhook` \| `file_watch` \| `manual` |
| `schedule` | Cron 6 kolom, mis. `"0 */30 * * * *"` (tiap 30 menit) |
| `watch_path`, `archive_path`, `process_existing` | Untuk `file_watch` |
| `agent` / `system_prompt`, `model`, `tools` | Perilaku agent; `tools = ["*"]` = semua tool |
| `prompt` | Pesan input untuk eksekusi cron / `run` tanpa input |
| `output_dir` | Jawaban akhir juga disimpan sebagai file `.md`/`.json` |
| `json_output` | Minta LLM menjawab objek JSON |
| `session` | `per_run` (default) atau `persistent` |

### Tool bawaan

| Nama | Fungsi |
|---|---|
| `http_request` | Memanggil REST API / webhook notifikasi (dibatasi `allowed_hosts` bila diisi) |
| `local_file_reader`, `local_file_writer`, `list_directory` | Baca/tulis/daftar file, hanya di `sandbox.allowed_paths` |
| `sqlite_query` | SELECT read-only ke database di `sandbox.sqlite_databases` |
| `system_health_check` | Status LLM, DB, URL di `[health]`, dan statistik job |
| `shell_command` | Hanya aktif bila `sandbox.allowed_commands` diisi; tanpa shell interpreter |

### Menambah MCP server

```toml
[[mcp_servers]]
name = "filesystem_mcp"
command = "npx"   # di Windows otomatis menjadi npx.cmd
args = ["-y", "@modelcontextprotocol/server-filesystem", "./inbox_dokumen"]
```
Lalu di workflow: `tools = ["filesystem_mcp"]` (semua tool server) atau
`tools = ["filesystem_mcp__read_text_file"]` (satu tool). Jalankan `check` untuk melihat nama tool.

## Build rilis & deployment

```bash
cargo build --release      # hasil: target/release/rust-automator(.exe)
```

Letakkan binary bersama folder `config/`, `migrations/` tidak diperlukan (sudah tertanam di binary),
dan file `.env` di satu folder kerja.

- **Linux (systemd):** lihat `deploy/rust-automator.service`.
- **Windows:** `deploy/install-windows-task.ps1` mendaftarkan Task Scheduler agar berjalan saat
  logon/startup. Alternatif sebagai Windows Service: gunakan [NSSM](https://nssm.cc/)
  `nssm install rust-automator C:\path\rust-automator.exe serve` lalu set *Startup directory*.

## Pengembangan

```bash
cargo test                       # unit + uji end-to-end dengan LLM tiruan
cargo clippy --all-targets
# Uji MCP sungguhan (opsional):
MCP_TEST_COMMAND=npx MCP_TEST_ARGS="-y @modelcontextprotocol/server-filesystem" MCP_TEST_DIR=/tmp/x cargo test --test mcp
```

Struktur kode:

```
src/
├── main.rs              CLI & bootstrap
├── app.rs               Perakitan komponen
├── config.rs            Parser TOML + .env
├── engine.rs            Antrean job & worker
├── db/                  Pool SQLx + repository
├── llm/                 Klien Ollama/llama.cpp + agent loop
├── tools/               Tool bawaan + jembatan MCP (rmcp)
└── triggers/            Webhook (axum), cron, file watcher
```

Lisensi: MIT OR Apache-2.0.
