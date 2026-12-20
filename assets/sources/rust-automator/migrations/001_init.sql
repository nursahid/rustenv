-- Menyimpan sesi percakapan atau konteks eksekusi workflow
CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    workflow_name TEXT NOT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

-- Menyimpan memori percakapan agen per sesi
CREATE TABLE IF NOT EXISTS messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id TEXT NOT NULL,
    role TEXT NOT NULL,            -- 'system', 'user', 'assistant', 'tool'
    content TEXT NOT NULL,
    meta TEXT,                     -- JSON: tool_calls / tool_call_id / nama tool
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (session_id) REFERENCES sessions(id)
);
CREATE INDEX IF NOT EXISTS idx_messages_session ON messages(session_id, id);

-- Mencatat riwayat eksekusi otomasi; sekaligus berfungsi sebagai antrean job.
CREATE TABLE IF NOT EXISTS execution_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    workflow_name TEXT NOT NULL,
    trigger_type TEXT NOT NULL,    -- 'cron', 'webhook', 'file_watch', 'manual'
    status TEXT NOT NULL,          -- 'queued', 'running', 'success', 'failed'
    session_id TEXT,
    input_payload TEXT,
    output_result TEXT,
    error_message TEXT,
    queued_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    started_at DATETIME,
    finished_at DATETIME
);
CREATE INDEX IF NOT EXISTS idx_logs_status ON execution_logs(status, id);
CREATE INDEX IF NOT EXISTS idx_logs_workflow ON execution_logs(workflow_name, id);
