// Talks to a model that runs on this computer.
//
// The request shape follows the OpenAI compatible chat call: JSON body,
// Content-Type header, full conversation messages, and SSE token streaming
// (`stream: true`) so tokens render live as the model generates them. Only the
// standard library is used, so the app keeps minimal dependencies and a plain
// loopback call needs no TLS.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

pub enum ChatEvent {
    Token(String),
    Done { tokens: usize, elapsed_secs: f32 },
    Err(String),
}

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

/// Read one JSON string value that immediately follows `key` (e.g. `"content":`)
/// in `body`. Returns `None` if the value is `null`, an object, an array, a
/// number, or a boolean (so `"content":null,"tool_calls":[...]` never steals
/// `"tool_calls"`).
pub(crate) fn string_after(body: &str, key: &str) -> Option<String> {
    let mut search_from = 0;
    while let Some(pos) = body[search_from..].find(key) {
        let start = search_from + pos + key.len();
        let rest = body[start..].trim_start();
        if let Some(after_quote) = rest.strip_prefix('"') {
            return read_literal(after_quote);
        }
        search_from = start;
    }
    None
}

fn read_literal(src: &str) -> Option<String> {
    let mut out = String::new();
    let mut it = src.chars().peekable();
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
                        if (0xD800..=0xDBFF).contains(&code) {
                            // High surrogate: check for following \uXXXX low surrogate
                            let mut saved = it.clone();
                            if saved.next() == Some('\\') && saved.next() == Some('u') {
                                let low_hex: String = saved.by_ref().take(4).collect();
                                if let Ok(low) = u32::from_str_radix(&low_hex, 16) {
                                    if (0xDC00..=0xDFFF).contains(&low) {
                                        let combined =
                                            0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                        if let Some(ch) = char::from_u32(combined) {
                                            out.push(ch);
                                            it = saved;
                                            continue;
                                        }
                                    }
                                }
                            }
                        } else if let Some(ch) = char::from_u32(code) {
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

/// Undo HTTP chunked framing on raw bytes so multi-byte UTF-8 sequences split
/// across chunk boundaries never panic.
#[cfg(test)]
pub(crate) fn dechunk(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = payload;
    while let Some(line_end) = rest.windows(2).position(|w| w == b"\r\n") {
        let size_line = String::from_utf8_lossy(&rest[..line_end]);
        let size_hex = size_line.split(';').next().unwrap_or("0").trim();
        let size = usize::from_str_radix(size_hex, 16).unwrap_or(0);
        rest = &rest[line_end + 2..];
        if size == 0 || rest.len() < size {
            break;
        }
        out.extend_from_slice(&rest[..size]);
        rest = &rest[(size + 2).min(rest.len())..];
    }
    out
}

fn parse_status_code(status_line: &str) -> Option<u16> {
    status_line.split_whitespace().nth(1)?.parse::<u16>().ok()
}

/// Extract a streaming token piece from one SSE `data: {...}` line.
pub(crate) fn parse_sse_delta(line: &str) -> Option<Result<String, ()>> {
    let trimmed = line.trim();
    let payload = trimmed.strip_prefix("data:")?.trim();
    if payload == "[DONE]" {
        return Some(Err(()));
    }
    if let Some(tok) = string_after(payload, "\"content\":") {
        if !tok.is_empty() {
            return Some(Ok(tok));
        }
    }
    if let Some(tok) = string_after(payload, "\"reasoning_content\":") {
        if !tok.is_empty() {
            return Some(Ok(tok));
        }
    }
    None
}

/// Stream a chat completion via SSE (`stream: true`) so tokens appear in real
/// time with minimal first-token latency, matching llama.cpp's native web UI.
pub fn stream_messages(
    port: u16,
    model: &str,
    messages: &[(&str, &str)],
    tx: &Sender<ChatEvent>,
) {
    let started = Instant::now();
    let mut msgs_json = String::from("[");
    for (idx, (role, content)) in messages.iter().enumerate() {
        if idx > 0 {
            msgs_json.push(',');
        }
        msgs_json.push_str(&format!(
            "{{\"role\":\"{}\",\"content\":\"{}\"}}",
            esc(role),
            esc(content)
        ));
    }
    msgs_json.push(']');

    let body = format!(
        "{{\"model\":\"{}\",\"messages\":{},\"stream\":true}}",
        esc(model),
        msgs_json
    );
    let request = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: text/event-stream\r\nUser-Agent: RustEnv\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n{body}",
        port = port,
        len = body.len(),
        body = body
    );

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut sock = match TcpStream::connect_timeout(&addr, Duration::from_millis(1500)) {
        Ok(s) => s,
        Err(e) => {
            let _ = tx.send(ChatEvent::Err(format!(
                "port {} refused the connection ({})",
                port, e
            )));
            return;
        }
    };
    let _ = sock.set_read_timeout(Some(Duration::from_secs(90)));
    let _ = sock.set_write_timeout(Some(Duration::from_secs(10)));
    if let Err(e) = sock.write_all(request.as_bytes()) {
        let _ = tx.send(ChatEvent::Err(format!(
            "the request could not be sent ({})",
            e
        )));
        return;
    }
    sock.flush().ok();

    let mut reader = BufReader::new(sock);
    let mut status_line = String::new();
    if let Err(e) = reader.read_line(&mut status_line) {
        let _ = tx.send(ChatEvent::Err(format!("no answer came back ({})", e)));
        return;
    }
    let status_code = parse_status_code(&status_line).unwrap_or(0);

    // Read headers until blank line.
    loop {
        let mut hline = String::new();
        match reader.read_line(&mut hline) {
            Ok(0) => break,
            Ok(_) if hline == "\r\n" || hline == "\n" => break,
            Ok(_) => {}
            Err(e) => {
                let _ = tx.send(ChatEvent::Err(format!("failed reading headers ({})", e)));
                return;
            }
        }
    }

    if !(200..300).contains(&status_code) {
        let mut err_body = String::new();
        let _ = reader.read_to_string(&mut err_body);
        if let Some(msg) = string_after(&err_body, "\"message\":") {
            let _ = tx.send(ChatEvent::Err(format!("HTTP {} — {}", status_code, msg)));
        } else {
            let preview: String = err_body.chars().take(160).collect();
            let _ = tx.send(ChatEvent::Err(format!(
                "{} — {}",
                status_line.trim(),
                preview.trim()
            )));
        }
        return;
    }

    let mut tokens = 0usize;
    let mut line_buf = Vec::new();
    loop {
        line_buf.clear();
        match reader.read_until(b'\n', &mut line_buf) {
            Ok(0) => break,
            Ok(_) => {
                let line = String::from_utf8_lossy(&line_buf);
                if let Some(ev) = parse_sse_delta(&line) {
                    match ev {
                        Ok(tok) => {
                            tokens += 1;
                            if tx.send(ChatEvent::Token(tok)).is_err() {
                                return;
                            }
                        }
                        Err(()) => break,
                    }
                }
            }
            Err(e) => {
                if tokens == 0 {
                    let _ = tx.send(ChatEvent::Err(format!("stream interrupted ({})", e)));
                    return;
                }
                break;
            }
        }
    }

    let _ = tx.send(ChatEvent::Done {
        tokens,
        elapsed_secs: started.elapsed().as_secs_f32(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dechunk_handles_utf8_split_across_chunks() {
        // U+1F600 (😀) is 4 bytes: F0 9F 98 80; split into two 2-byte chunks
        let mut raw = Vec::new();
        raw.extend_from_slice(b"2\r\n");
        raw.extend_from_slice(&[0xF0, 0x9F]);
        raw.extend_from_slice(b"\r\n2\r\n");
        raw.extend_from_slice(&[0x98, 0x80]);
        raw.extend_from_slice(b"\r\n0\r\n\r\n");

        let out = dechunk(&raw);
        assert_eq!(String::from_utf8(out).unwrap(), "😀");
    }

    #[test]
    fn string_after_ignores_null_and_does_not_steal_next_key() {
        let body = r#"{"choices":[{"message":{"content":null,"tool_calls":[{"id":"1"}]}}]}"#;
        assert_eq!(string_after(body, "\"content\":"), None);
    }

    #[test]
    fn string_after_decodes_surrogate_pair_emoji() {
        let body = r#"{"choices":[{"message":{"content":"Hi \uD83D\uDE00!"}}]}"#;
        assert_eq!(string_after(body, "\"content\":"), Some("Hi 😀!".to_string()));
    }

    #[test]
    fn parse_sse_delta_reads_tokens_and_done() {
        let tok = parse_sse_delta(r#"data: {"choices":[{"delta":{"content":"Halo"}}]}"#);
        assert_eq!(tok, Some(Ok("Halo".to_string())));
        assert_eq!(parse_sse_delta("data: [DONE]"), Some(Err(())));
        assert_eq!(parse_sse_delta(": keep-alive"), None);
    }
}
