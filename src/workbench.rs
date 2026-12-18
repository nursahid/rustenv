// The helper workbench: small text tools that work on whatever the person
// pastes in. Nothing here is fetched, no program is started and no network is
// touched, so every one of them gives the same answer twice.
//
// The set follows the utilities the person pointed at in their Hacking-Tools
// folder — a value decoder, an HTML comment/attribute extractor, a URL list
// cleaner and a host builder — plus the three a developer reaches for most: a
// digest, a JSON web token reader and a scan for keys pasted by mistake.
// These are written from scratch; no code from those projects was copied.

pub struct Tool {
    pub name: &'static str,
    pub what: &'static str,
    pub hint: &'static str,
    pub modes: &'static [&'static str],
    pub badge: &'static str,
}

pub const LIST: [Tool; 7] = [
    Tool {
        name: "Value decoder",
        what: "Turn base64 or percent-encoded values back into readable text, or encode them.",
        hint: "Paste a value. Base64 ignores spaces and line breaks, and accepts the URL-safe alphabet.",
        modes: &["Base64 decode", "Base64 encode", "URL decode", "URL encode"],
        badge: "TEXT",
    },
    Tool {
        name: "HTML extractor",
        what: "Pull the comments, the title and the attributes out of markup you paste.",
        hint: "Paste markup. Comments are listed as written, then a count.",
        modes: &["Comments", "Title & meta", "Attributes"],
        badge: "MARKUP",
    },
    Tool {
        name: "URL list cleaner",
        what: "Drop the dross from a list of links: duplicates, fragments, tracking parameters.",
        hint: "One URL per line, as a browser or a log would give them.",
        modes: &["Clean list", "Hosts only"],
        badge: "URLS",
    },
    Tool {
        name: "Host builder",
        what: "Turn a domain plus a list of names into hostnames, for a hosts file or a vhost.",
        hint: "First line: the domain, for example shop.test. Then one name per line; @ is the domain itself.",
        modes: &["Hostnames", "URLs"],
        badge: "HOSTS",
    },
    Tool {
        name: "Digest",
        what: "A SHA-256 digest of the text as typed, or one digest per line.",
        hint: "Paste the text or the line to check. The digest covers it exactly as typed.",
        modes: &["Whole text", "Per line"],
        badge: "DIGEST",
    },
    Tool {
        name: "Token reader",
        what: "Read the header and the payload of a JSON web token, and when it expires.",
        hint: "Paste a token. A leading \"Bearer \" is ignored. The signature is not checked.",
        modes: &["Decode"],
        badge: "AUTH",
    },
    Tool {
        name: "Secret scan",
        what: "Look for keys, tokens and passwords that were pasted into text by mistake.",
        hint: "Paste a file, a config or a log line. Matches are shortened so the secret is not repeated.",
        modes: &["Scan"],
        badge: "SECURITY",
    },
];

/// Run one tool. `mode` is an index into that tool's `modes`.
pub fn run(tool: usize, mode: usize, input: &str) -> String {
    match tool {
        0 => match mode {
            0 => match b64_decode(input) {
                Ok(bytes) => {
                    let text = String::from_utf8_lossy(&bytes).to_string();
                    format!("{}\n\n{} byte(s) decoded", text.trim_end(), bytes.len())
                }
                Err(e) => format!("That is not base64: {}", e),
            },
            1 => {
                let text = input.trim_end_matches(['\r', '\n']);
                b64_encode(text.as_bytes())
            }
            2 => url_decode(input.trim()),
            _ => url_encode(input.trim()),
        },
        1 => match mode {
            0 => html_comments(input),
            1 => html_meta(input),
            _ => html_attrs(input),
        },
        2 => match mode {
            0 => url_clean(input),
            _ => url_hosts(input),
        },
        3 => hosts_build(input, mode == 1),
        4 => digest(input, mode == 1),
        5 => jwt(input),
        _ => scan_secrets(input),
    }
}

// --- base64 ----------------------------------------------------------------

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

pub fn b64_decode(text: &str) -> Result<Vec<u8>, String> {
    let mut acc: u32 = 0;
    let mut bits = 0;
    let mut out: Vec<u8> = Vec::new();
    let mut seen_pad = 0usize;
    let mut data_chars = 0usize;
    for ch in text.chars() {
        if matches!(ch, ' ' | '\n' | '\r' | '\t') {
            continue;
        }
        if ch == '=' {
            seen_pad += 1;
            if seen_pad > 2 {
                return Err("too many '=' padding characters".to_string());
            }
            continue;
        }
        if seen_pad > 0 {
            return Err("'=' padding is only allowed at the end".to_string());
        }
        let v = match ch {
            'A'..='Z' => ch as u32 - 'A' as u32,
            'a'..='z' => ch as u32 - 'a' as u32 + 26,
            '0'..='9' => ch as u32 - '0' as u32 + 52,
            '+' | '-' => 62,
            '/' | '_' => 63,
            _ => return Err(format!("'{}' is not a base64 character", ch)),
        };
        data_chars += 1;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    if data_chars % 4 == 1 {
        return Err("incomplete base64 length".to_string());
    }
    if seen_pad > 0 && !(data_chars + seen_pad).is_multiple_of(4) {
        return Err("invalid base64 padding".to_string());
    }
    Ok(out)
}

// --- percent encoding ------------------------------------------------------

pub fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                let hex = |c: u8| -> Option<u8> {
                    match c {
                        b'0'..=b'9' => Some(c - b'0'),
                        b'a'..=b'f' => Some(c - b'a' + 10),
                        b'A'..=b'F' => Some(c - b'A' + 10),
                        _ => None,
                    }
                };
                match (hex(b[i + 1]), hex(b[i + 2])) {
                    (Some(h), Some(l)) => {
                        out.push(h * 16 + l);
                        i += 3;
                    }
                    _ => {
                        out.push(b[i]);
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &c in s.as_bytes() {
        let keep = c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'~');
        if keep {
            out.push(c as char);
        } else {
            out.push_str(&format!("%{:02X}", c));
        }
    }
    out
}

// --- markup ----------------------------------------------------------------

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tag_text(html: &str, name: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let open = format!("<{}", name);
    let a = lower.find(&open)?;
    let b = html[a..].find('>')? + a + 1;
    let close = format!("</{}", name);
    let c = lower[b..].find(&close)? + b;
    Some(one_line(&html[b..c]))
}

/// Every tag's inner text, so attributes can be read off it.
fn tags(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let rest = html;
    let mut from = 0;
    while let Some(a) = rest[from..].find('<') {
        let a = a + from;
        let Some(b) = rest[a..].find('>') else { break };
        let inner = rest[a + 1..a + b].trim().to_string();
        if !inner.is_empty() && !inner.starts_with('!') && !inner.starts_with('/') {
            out.push(inner);
        }
        from = a + b + 1;
    }
    out
}

fn attrs_of(tag: &str) -> Vec<(String, String)> {
    let b: Vec<char> = tag.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() && !b[i].is_whitespace() && b[i] != '/' {
        i += 1;
    }
    while i < b.len() {
        while i < b.len() && (b[i].is_whitespace() || b[i] == '/') {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let start = i;
        while i < b.len() && !b[i].is_whitespace() && b[i] != '=' && b[i] != '/' {
            i += 1;
        }
        let name: String = b[start..i].iter().collect::<String>().to_lowercase();
        while i < b.len() && b[i].is_whitespace() {
            i += 1;
        }
        let mut val = String::new();
        if i < b.len() && b[i] == '=' {
            i += 1;
            while i < b.len() && b[i].is_whitespace() {
                i += 1;
            }
            if i < b.len() && (b[i] == '"' || b[i] == '\'') {
                let q = b[i];
                i += 1;
                let s = i;
                while i < b.len() && b[i] != q {
                    i += 1;
                }
                val = b[s..i].iter().collect();
                if i < b.len() {
                    i += 1;
                }
            } else {
                let s = i;
                while i < b.len() && !b[i].is_whitespace() {
                    i += 1;
                }
                val = b[s..i].iter().collect();
            }
        }
        if !name.is_empty() {
            out.push((name, val));
        }
    }
    out
}

pub fn html_comments(html: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut rest = html;
    while let Some(a) = rest.find("<!--") {
        let after = &rest[a + 4..];
        let Some(b) = after.find("-->") else { break };
        let body = one_line(&after[..b]);
        if !body.is_empty() {
            lines.push(format!("{:>2}. {}", lines.len() + 1, body));
        }
        rest = &after[b + 3..];
    }
    if lines.is_empty() {
        return "No HTML comments in that markup.".to_string();
    }
    format!("{}\n\n{} comment(s)", lines.join("\n"), lines.len())
}

pub fn html_meta(html: &str) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "title  {}\n",
        tag_text(html, "title").unwrap_or_else(|| "(no title)".to_string())
    ));
    let mut rows = 0;
    for t in tags(html) {
        let lower = t.to_ascii_lowercase();
        if !lower.starts_with("meta") {
            continue;
        }
        let a = attrs_of(&t);
        let key = a
            .iter()
            .find(|(n, _)| n == "name" || n == "property" || n == "http-equiv")
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        let val = a
            .iter()
            .find(|(n, _)| n == "content")
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        if !key.is_empty() {
            out.push_str(&format!("{:<24} {}\n", key, one_line(&val)));
            rows += 1;
        }
    }
    if rows == 0 {
        out.push_str("(no named meta tags)");
    } else {
        out.push_str(&format!("\n{} meta tag(s)", rows));
    }
    out
}

pub fn html_attrs(html: &str) -> String {
    let mut names: Vec<(String, usize)> = Vec::new();
    for t in tags(html) {
        for (n, _) in attrs_of(&t) {
            match names.iter_mut().find(|(name, _)| *name == n) {
                Some(slot) => slot.1 += 1,
                None => names.push((n, 1)),
            }
        }
    }
    if names.is_empty() {
        return "No attributes in that markup.".to_string();
    }
    names.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut out = String::new();
    for (n, c) in &names {
        out.push_str(&format!("{:<18} {}\n", n, c));
    }
    out.push_str(&format!("\n{} distinct attribute(s)", names.len()));
    out
}

// --- urls ------------------------------------------------------------------

const TRACKING: [&str; 13] = [
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "fbclid",
    "gclid",
    "mc_cid",
    "mc_eid",
    "ref",
    "ref_src",
    "igshid",
    "_ga",
];

fn is_http(u: &str) -> bool {
    let l = u.to_ascii_lowercase();
    l.starts_with("http://") || l.starts_with("https://")
}

pub fn url_clean(input: &str) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut dropped = 0;
    for line in input.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let first = line.split_whitespace().next().unwrap_or("");
        if !is_http(first) {
            dropped += 1;
            continue;
        }
        let no_frag = first.split('#').next().unwrap_or(first);
        let (base, query) = match no_frag.split_once('?') {
            Some((b, q)) => (b, Some(q)),
            None => (no_frag, None),
        };
        let kept: Vec<&str> = query
            .map(|q| {
                q.split('&')
                    .filter(|p| !p.is_empty())
                    .filter(|p| {
                        let k = p.split('=').next().unwrap_or("").to_ascii_lowercase();
                        !TRACKING.contains(&k.as_str()) && !k.starts_with("utm_")
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let cleaned = if kept.is_empty() {
            base.to_string()
        } else {
            format!("{}?{}", base, kept.join("&"))
        };
        if !seen.contains(&cleaned) {
            seen.push(cleaned);
        }
    }
    if seen.is_empty() {
        return "No http or https URLs in that text.".to_string();
    }
    format!(
        "{}\n\n{} unique URL(s), {} line(s) dropped",
        seen.join("\n"),
        seen.len(),
        dropped
    )
}

pub fn url_hosts(input: &str) -> String {
    let mut hosts: Vec<String> = Vec::new();
    for line in input.lines() {
        let Some((_, rest)) = line.trim().split_once("://") else {
            continue;
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        let hostport = authority.split('@').next_back().unwrap_or("");
        let host = if let Some(after) = hostport.strip_prefix('[') {
            match after.find(']') {
                Some(end) => format!("[{}]", &after[..end]).to_ascii_lowercase(),
                None => String::new(),
            }
        } else {
            hostport.split(':').next().unwrap_or("").to_ascii_lowercase()
        };
        if !host.is_empty() && !hosts.contains(&host) {
            hosts.push(host);
        }
    }
    if hosts.is_empty() {
        return "No hosts in that text.".to_string();
    }
    hosts.sort();
    format!("{}\n\n{} host(s)", hosts.join("\n"), hosts.len())
}

pub fn hosts_build(input: &str, urls: bool) -> String {
    let mut lines = input.lines().map(|l| l.trim()).filter(|l| !l.is_empty());
    let Some(domain) = lines.next() else {
        return "Put the domain on the first line, then one name per line.".to_string();
    };
    if domain.contains(' ') || !domain.contains('.') {
        return "The first line must be one domain, for example shop.test.".to_string();
    }
    let domain = domain
        .trim_start_matches("*.")
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let mut out: Vec<String> = Vec::new();
    for name in lines {
        if name.starts_with('#') || name.contains(' ') {
            continue;
        }
        let name = name.trim_end_matches('.').to_ascii_lowercase();
        let host = if name.is_empty() || name == "@" {
            domain.clone()
        } else {
            format!("{}.{}", name, domain)
        };
        let line = if urls {
            format!("https://{}", host)
        } else {
            host
        };
        if !out.contains(&line) {
            out.push(line);
        }
    }
    if out.is_empty() {
        return "No names under that domain.".to_string();
    }
    format!("{}\n\n{} entry(ies)", out.join("\n"), out.len())
}

// --- digest ----------------------------------------------------------------

pub fn digest(input: &str, per_line: bool) -> String {
    if per_line {
        let mut out = String::new();
        let mut n = 0;
        for line in input.lines() {
            out.push_str(&format!("{}  {}\n", sha256_hex(line.as_bytes()), line));
            n += 1;
        }
        if n == 0 {
            return "Nothing to digest.".to_string();
        }
        format!("{}\n{} line(s)", out.trim_end(), n)
    } else {
        let text = input.trim_end_matches(['\r', '\n']);
        format!(
            "sha256  {}\n\n{} byte(s), {} character(s)",
            sha256_hex(text.as_bytes()),
            text.len(),
            text.chars().count()
        )
    }
}

const SHA_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());

    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 =
                w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d) = (h[0], h[1], h[2], h[3]);
        let (mut e, mut f, mut g, mut hh) = (h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().map(|x| format!("{:08x}", x)).collect()
}

// --- json web token --------------------------------------------------------

fn json_number(text: &str, key: &str) -> Option<i64> {
    let pat = format!("\"{}\"", key);
    let at = text.find(&pat)? + pat.len();
    let rest = text[at..].trim_start().strip_prefix(':')?.trim_start();
    let digits: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    digits.parse().ok()
}

fn civil(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (hh, mm, ss) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC", y, m, d, hh, mm, ss)
}

pub fn jwt(input: &str) -> String {
    let token = input.trim().trim_start_matches("Bearer ").trim();
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() < 2 {
        return "A JSON web token has three parts separated by dots.".to_string();
    }
    let mut out = String::new();
    match b64_decode(parts[0]) {
        Ok(h) => out.push_str(&format!(
            "header\n  {}\n",
            String::from_utf8_lossy(&h).trim()
        )),
        Err(e) => out.push_str(&format!("header: not base64 ({})\n", e)),
    }
    match b64_decode(parts[1]) {
        Ok(p) => {
            let text = String::from_utf8_lossy(&p).to_string();
            out.push_str(&format!("\npayload\n  {}\n", text.trim()));
            if let Some(exp) = json_number(&text, "exp") {
                out.push_str(&format!("\nexpires  {}\n", civil(exp)));
            }
            if let Some(iat) = json_number(&text, "iat") {
                out.push_str(&format!("issued   {}\n", civil(iat)));
            }
        }
        Err(e) => out.push_str(&format!("payload: not base64 ({})\n", e)),
    }
    out.push_str("\nThe signature is not checked here.");
    out
}

// --- secrets ---------------------------------------------------------------

fn entropy(s: &str) -> f32 {
    let b = s.as_bytes();
    if b.is_empty() {
        return 0.0;
    }
    let mut counts = [0usize; 256];
    for &c in b {
        counts[c as usize] += 1;
    }
    let n = b.len() as f32;
    let mut h = 0.0f32;
    for c in counts.iter().filter(|c| **c > 0) {
        let p = *c as f32 / n;
        h -= p * p.log2();
    }
    h
}

fn mask(word: &str) -> String {
    let chars: Vec<char> = word.chars().collect();
    let len = chars.len();
    if len <= 4 {
        return "…".to_string();
    }
    // Reveal at most 25% of the secret (capped at 4 head + 2 tail).
    let budget = (len / 4).max(2);
    let head_n = (budget.div_ceil(2)).min(4);
    let tail_n = (budget - head_n).min(2);
    let head: String = chars[..head_n].iter().collect();
    let tail: String = if tail_n > 0 {
        chars[len - tail_n..].iter().collect()
    } else {
        String::new()
    };
    format!("{}…{}", head, tail)
}

pub fn scan_secrets(input: &str) -> String {
    const PREFIX: [(&str, &str); 7] = [
        ("sk-", "an API key"),
        ("sk_live_", "a live key"),
        ("ghp_", "a GitHub token"),
        ("github_pat_", "a GitHub token"),
        ("AKIA", "an AWS key id"),
        ("xoxb-", "a Slack token"),
        ("eyJ", "a JSON web token"),
    ];
    const WORDS: [&str; 6] = [
        "password",
        "passwd",
        "secret",
        "api_key",
        "apikey",
        "access_key",
    ];
    let mut hits: Vec<String> = Vec::new();
    for (n, line) in input.lines().enumerate() {
        let lower = line.to_ascii_lowercase();
        let mut words: Vec<&str> = Vec::new();
        let mut start: Option<usize> = None;
        for (i, c) in line.char_indices() {
            let ok = c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '/' | '.' | '=');
            if ok && start.is_none() {
                start = Some(i);
            }
            if !ok {
                if let Some(s) = start.take() {
                    words.push(&line[s..i]);
                }
            }
        }
        if let Some(s) = start {
            words.push(&line[s..]);
        }
        for w in &words {
            let w = w.trim_end_matches('=');
            if w.len() < 8 {
                continue;
            }
            let mut named = false;
            for (p, what) in PREFIX {
                if w.starts_with(p) {
                    hits.push(format!("line {:>3}  {}  {}", n + 1, mask(w), what));
                    named = true;
                    break;
                }
            }
            if !named
                && w.len() >= 20
                && entropy(w) > 3.6
                && w.chars().any(|c| c.is_ascii_digit())
                && w.chars().any(|c| c.is_ascii_uppercase())
            {
                hits.push(format!(
                    "line {:>3}  {}  looks random ({} chars)",
                    n + 1,
                    mask(w),
                    w.len()
                ));
            }
        }
        for kw in WORDS {
            if let Some(kw_pos) = lower.find(kw) {
                let after = &line[kw_pos + kw.len()..];
                if let Some(pos) = after.find('=').or_else(|| after.find(':')) {
                    let val = after[pos + 1..]
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .trim_end_matches(',');
                    if val.len() >= 8 && !val.starts_with('$') && !val.starts_with('#') {
                        hits.push(format!(
                            "line {:>3}  {}  a value beside \"{}\"",
                            n + 1,
                            mask(val),
                            kw
                        ));
                    }
                }
                break;
            }
        }
    }
    let mut uniq: Vec<String> = Vec::new();
    for h in hits {
        if !uniq.contains(&h) {
            uniq.push(h);
        }
    }
    if uniq.is_empty() {
        "No obvious keys, tokens or high-entropy strings found.".to_string()
    } else {
        format!(
            "{}\n\n{} finding(s). Nothing was sent anywhere.",
            uniq.join("\n"),
            uniq.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_known_digests() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn base64_round_trips() {
        assert_eq!(b64_encode(b"hello"), "aGVsbG8=");
        assert_eq!(b64_decode("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(b64_decode("aGVs bG8").unwrap(), b"hello");
        assert!(b64_decode("aG=VsbG8=").is_err());
        assert!(b64_decode("a").is_err());
    }

    #[test]
    fn percent_round_trips() {
        assert_eq!(url_decode("a%20b+c"), "a b c");
        assert_eq!(url_encode("a b"), "a%20b");
    }

    #[test]
    fn urls_are_cleaned_and_hosts_found() {
        let cleaned = url_clean("https://a.test/x?utm_source=y&id=3#top\nhttps://a.test/x?id=3\n");
        assert!(cleaned.starts_with("https://a.test/x?id=3"));
        assert!(cleaned.contains("1 unique URL"));
        let hosts = url_hosts("https://a.test/x\nhttp://b.test:8080/y\nhttp://[::1]:8080/z");
        assert!(hosts.contains("b.test"));
        assert!(hosts.contains("[::1]"));
    }

    #[test]
    fn hostnames_follow_the_domain() {
        let out = hosts_build("shop.test\napi\nwww\n@\n", false);
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines.contains(&"api.shop.test"));
        assert!(lines.contains(&"www.shop.test"));
        assert!(lines.contains(&"shop.test"));
    }

    #[test]
    fn markup_is_read() {
        let html = "<html><title>Hi  there</title><meta name=\"a\" content=\"b\"><!-- note --><a href=\"/x\" href=\"/y\">z</a></html>";
        assert!(html_comments(html).contains("note"));
        assert!(html_meta(html).contains("Hi there"));
        assert!(html_attrs(html).contains("href"));
    }

    #[test]
    fn a_key_pasted_by_mistake_is_flagged() {
        let out = scan_secrets("key = sk-abcdefghijklmnop\nnothing here\n");
        assert!(out.contains("finding"));
        assert!(out.contains("line   1"));
        assert_eq!(mask("12345678"), "1…8");
        let after_kw = scan_secrets("env=prod password=supersecretvalue");
        assert!(after_kw.contains("a value beside \"password\""));
        assert!(!after_kw.contains("prod"));
    }

    #[test]
    fn a_token_is_split() {
        let token = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJleHAiOjE3MDAwMDAwMDAsInN1YiI6ImFiYyJ9.sig";
        let out = jwt(token);
        assert!(out.contains("HS256"));
        assert!(out.contains("2023-11-14"));
    }
}
