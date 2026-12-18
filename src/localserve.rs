// A very small web server, kept inside the app.
//
// It serves one page and the embedded brand icon files on loopback only, so
// the favicon that ships with the project has somewhere to live and the panel
// can be looked at from a browser without starting anything else.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 7981;
const MAX_CONCURRENT: usize = 32;

pub const EMBED_FAVICON_ICO: &[u8] = include_bytes!("../assets/brand/favicon.ico");
pub const EMBED_FAVICON_PNG: &[u8] = include_bytes!("../assets/brand/favicon.png");
pub const EMBED_LOGO_PNG: &[u8] = include_bytes!("../assets/brand/logo.png");
pub const EMBED_ICON_PNG: &[u8] = include_bytes!("../assets/brand/icon.png");
pub const EMBED_TAILWIND_CSS: &str = include_str!("../assets/vendor/tailwind-local.css");
pub const EMBED_TOASTR_CSS: &str = include_str!("../assets/vendor/toastr-local.css");
pub const EMBED_TOASTR_JS: &str = include_str!("../assets/vendor/toastr-local.js");

/// Start serving in the background. Returns the address it listens on.
pub fn start(port: u16) -> Result<String, String> {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| format!("port {} is not free ({})", port, e))?;
    let active = Arc::new(AtomicUsize::new(0));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(sock) => {
                    if active.load(Ordering::Relaxed) >= MAX_CONCURRENT {
                        drop(sock);
                        continue;
                    }
                    let counter = Arc::clone(&active);
                    counter.fetch_add(1, Ordering::Relaxed);
                    std::thread::spawn(move || {
                        let _ = answer(sock);
                        counter.fetch_sub(1, Ordering::Relaxed);
                    });
                }
                Err(_) => break,
            }
        }
    });
    Ok(format!("http://127.0.0.1:{}", port))
}

fn route(raw_path: &str) -> (&'static str, &'static str, Vec<u8>) {
    let clean = raw_path
        .split('?')
        .next()
        .unwrap_or("/")
        .trim_end_matches('/');
    match clean {
        "" => ("200 OK", "text/html; charset=utf-8", page().into_bytes()),
        "/favicon.ico" => ("200 OK", "image/x-icon", EMBED_FAVICON_ICO.to_vec()),
        "/favicon.png" => ("200 OK", "image/png", EMBED_FAVICON_PNG.to_vec()),
        "/logo.png" => ("200 OK", "image/png", EMBED_LOGO_PNG.to_vec()),
        "/vendor/tailwind.css" => (
            "200 OK",
            "text/css; charset=utf-8",
            EMBED_TAILWIND_CSS.as_bytes().to_vec(),
        ),
        "/vendor/toastr.css" => (
            "200 OK",
            "text/css; charset=utf-8",
            EMBED_TOASTR_CSS.as_bytes().to_vec(),
        ),
        "/vendor/toastr.js" => (
            "200 OK",
            "application/javascript; charset=utf-8",
            EMBED_TOASTR_JS.as_bytes().to_vec(),
        ),
        "/status" => (
            "200 OK",
            "application/json",
            br#"{"app":"RustEnv","ok":true,"kind":"local dev environment"}"#.to_vec(),
        ),
        _ => ("404 Not Found", "text/plain; charset=utf-8", b"not found".to_vec()),
    }
}

fn answer(mut sock: TcpStream) -> std::io::Result<()> {
    let _ = sock.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = sock.set_write_timeout(Some(Duration::from_secs(5)));
    let mut buf = [0u8; 2048];
    let read = sock.read(&mut buf)?;
    if read == 0 {
        return Ok(());
    }
    let request = String::from_utf8_lossy(&buf[..read]);
    let raw_path = request.split_whitespace().nth(1).unwrap_or("/");
    let (status, kind, body) = route(raw_path);

    write!(
        sock,
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        status,
        kind,
        body.len()
    )?;
    sock.write_all(&body)?;
    sock.flush()
}

fn page() -> String {
    let mut html = String::new();
    html.push_str("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">");
    html.push_str("<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">");
    html.push_str("<title>RustEnv</title>");
    html.push_str("<link rel=\"icon\" href=\"/favicon.ico\" sizes=\"any\">");
    html.push_str("<link rel=\"apple-touch-icon\" href=\"/logo.png\">");
    html.push_str("<style>");
    html.push_str("*{box-sizing:border-box}body{margin:0;min-height:100vh;display:grid;place-items:center;");
    html.push_str("font-family:'Open Sans',system-ui,sans-serif;background:#0f1117;color:#e8eaf2}");
    html.push_str(".card{padding:40px 44px;border-radius:20px;background:#171a23;border:1px solid #262a36;text-align:center}");
    html.push_str("img{width:96px;height:96px;border-radius:24px;display:block;margin:0 auto 18px}");
    html.push_str("h1{font-size:26px;margin:0 0 6px}p{margin:0;color:#9aa1b6;font-size:15px}");
    html.push_str("code{display:inline-block;margin-top:14px;padding:6px 10px;border-radius:8px;background:#0f1117;color:#a99bff;font-size:13px}");
    html.push_str("</style></head><body><div class=\"card\">");
    html.push_str("<img src=\"/logo.png\" alt=\"RustEnv\">");
    html.push_str("<h1>RustEnv</h1><p>This page is served by the app itself, on loopback only.</p>");
    html.push_str("<code>GET /status</code><code>GET /favicon.ico</code>");
    html.push_str("</div></body></html>");
    html
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_path_returns_404_and_query_string_is_stripped() {
        let (st, _, _) = route("/nope");
        assert_eq!(st, "404 Not Found");

        let (st2, kind2, body2) = route("/status?x=1");
        assert_eq!(st2, "200 OK");
        assert_eq!(kind2, "application/json");
        assert!(!body2.is_empty());

        let (st3, _, body3) = route("/favicon.ico");
        assert_eq!(st3, "200 OK");
        assert!(!body3.is_empty());
    }
}
