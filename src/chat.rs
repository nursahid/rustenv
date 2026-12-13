// Talks to a model that runs on this computer.
//
// The request shape follows the OpenAI compatible chat call the reference chat
// client uses: JSON body, a Content-Type header, one user message, streaming
// left off so the whole answer can be read in one go. Only the standard library
// is used, so the app keeps a single dependency and a plain loopback call needs
// no TLS.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

/// Escape a string so it can sit inside a JSON string literal.
fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Read one JSON string value that follows `key` in `body`.
fn string_after(body: &str, key: &str) -> Option<String> {
    let start = body.find(key)? + key.len();
    let rest = &body[start..];
    let quote = rest.find('"')?;
    // a brace before the quote means this key holds an object, not a string
    if let Some(brace) = rest.find(|c| c == '{' || c == '[') {
        if brace < quote {
            return None;
        }
    }
    read_literal(&rest[quote + 1..])
}

fn read_literal(src: &str) -> Option<String> {
    let mut out = String::new();
    let mut it = src.chars();
    while let Some(c) = it.next() {
        match c {
            '"' => return Some(out),
            '\\' => match it.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                'u' => {
                    let hex: String = it.by_ref().take(4).collect();
                    if let Ok(code) = u32::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

/// Undo HTTP chunked framing.
fn dechunk(payload: &str) -> String {
    let mut out = String::new();
    let mut rest = payload;
    loop {
        let line_end = match rest.find("\r\n") {
            Some(i) => i,
            None => break,
        };
        let size_text = rest[..line_end].trim();
        let size = usize::from_str_radix(size_text.split(';').next().unwrap_or("0").trim(), 16)
            .unwrap_or(0);
        rest = &rest[line_end + 2..];
        if size == 0 || rest.len() < size {
            break;
        }
        out.push_str(&rest[..size]);
        rest = &rest[(size + 2).min(rest.len())..];
    }
    out
}

/// Ask one model a question and return its answer.
pub fn ask(port: u16, model: &str, prompt: &str) -> Result<String, String> {
    let body = format!(
        "{{\"model\":\"{}\",\"messages\":[{{\"role\":\"user\",\"content\":\"{}\"}}],\"stream\":false,\"temperature\":0.7}}",
        esc(model),
        esc(prompt)
    );
    let request = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: application/json\r\nUser-Agent: RustEnv\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n{body}",
        port = port,
        len = body.len(),
        body = body
    );

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut sock = TcpStream::connect_timeout(&addr, Duration::from_millis(1500))
        .map_err(|e| format!("port {} refused the connection ({})", port, e))?;
    let _ = sock.set_read_timeout(Some(Duration::from_secs(90)));
    let _ = sock.set_write_timeout(Some(Duration::from_secs(10)));
    sock.write_all(request.as_bytes())
        .map_err(|e| format!("the request could not be sent ({})", e))?;
    sock.flush().ok();

    let mut raw = Vec::new();
    sock.read_to_end(&mut raw)
        .map_err(|e| format!("no answer came back ({})", e))?;
    let text = String::from_utf8_lossy(&raw).to_string();

    let (head, payload) = match text.split_once("\r\n\r\n") {
        Some(pair) => pair,
        None => return Err("the answer was not HTTP".to_string()),
    };
    let status = head.lines().next().unwrap_or("").to_string();
    let payload = if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        dechunk(payload)
    } else {
        payload.to_string()
    };

    if let Some(answer) = string_after(&payload, "\"content\":") {
        if !answer.trim().is_empty() {
            return Ok(answer.trim().to_string());
        }
    }
    if let Some(msg) = string_after(&payload, "\"message\":") {
        return Err(format!("the model refused: {}", msg));
    }
    if let Some(err) = string_after(&payload, "\"error\":") {
        return Err(format!("the model refused: {}", err));
    }
    let preview: String = payload.chars().take(160).collect();
    Err(format!("{} — {}", status, preview.trim()))
}
