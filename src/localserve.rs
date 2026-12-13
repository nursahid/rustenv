// A very small web server, kept inside the app.
//
// It serves one page and the generated icon files on loopback only, so the
// favicon that ships with the project has somewhere to live and the panel can
// be looked at from a browser without starting anything else. It follows the
// same shape as the small local helpers in the reference server project: a
// listener on 127.0.0.1, one thread per connection, a request line read, a
// short answer written, connection closed.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

pub const DEFAULT_PORT: u16 = 7981;

/// Start serving in the background. Returns the address it listens on.
pub fn start(port: u16, assets: std::path::PathBuf) -> Result<String, String> {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| format!("port {} is not free ({})", port, e))?;
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(sock) => {
                    let dir = assets.clone();
                    std::thread::spawn(move || {
                        let _ = answer(sock, &dir);
                    });
                }
                Err(_) => break,
            }
        }
    });
    Ok(format!("http://127.0.0.1:{}", port))
}

fn answer(mut sock: TcpStream, assets: &std::path::Path) -> std::io::Result<()> {
    let mut buf = [0u8; 2048];
    let read = sock.read(&mut buf)?;
    let request = String::from_utf8_lossy(&buf[..read]).to_string();
    let path = request
        .split_whitespace()
        .nth(1)
        .unwrap_or("/")
        .trim_end_matches('/')
        .to_string();

    let (kind, body): (&str, Vec<u8>) = match path.as_str() {
        "" => ("text/html; charset=utf-8", page().into_bytes()),
        "/favicon.ico" => ("image/x-icon", file(assets, "favicon.ico")),
        "/favicon.png" => ("image/png", file(assets, "favicon.png")),
        "/logo.png" => ("image/png", file(assets, "logo.png")),
        "/status" => (
            "application/json",
            br#"{"app":"RustEnv","ok":true,"kind":"local dev environment"}"#.to_vec(),
        ),
        _ => ("text/plain; charset=utf-8", b"not here".to_vec()),
    };

    write!(
        sock,
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        kind,
        body.len()
    )?;
    sock.write_all(&body)?;
    sock.flush()
}

fn file(dir: &std::path::Path, name: &str) -> Vec<u8> {
    std::fs::read(dir.join(name)).unwrap_or_default()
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
