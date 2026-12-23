//! Local interactive workbench: a loopback-only HTTP server that exposes the
//! decision tree, recipe gate, acceptance and health checks to a single-page UI.
//! Fully offline: the page and all assets are embedded in the binary; no external
//! requests, cookies or credentials.

use crate::acceptance::{accept, FetchResult};
use crate::decision::{decide, DecisionRequest, ANTI_BOT, NEEDS};
use crate::gate::check_taskbook;
use crate::health::{run_health, HealthOptions};
use crate::recipes::builtin_recipes;
use serde::Deserialize;
use serde_json::json;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

/// Maximum accepted request body (2 MiB).
pub const MAX_BODY: usize = 2 * 1024 * 1024;
const MAX_HEADER_BYTES: usize = 16 * 1024;

pub const INDEX_HTML: &str = include_str!("workbench.html");

pub struct Response {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

fn json_response(status: u16, v: &serde_json::Value) -> Response {
    Response {
        status,
        content_type: "application/json; charset=utf-8",
        body: serde_json::to_vec_pretty(v).unwrap_or_default(),
    }
}

fn error(status: u16, msg: impl Into<String>) -> Response {
    json_response(status, &json!({"error": msg.into()}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GateInput {
    taskbook: String,
}

/// Parse a JSON object; arrays are rejected (serde would otherwise accept a
/// positional array as a struct).
fn parse_object<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, serde_json::Error> {
    let v: serde_json::Value = serde_json::from_slice(body)?;
    if !v.is_object() {
        // A JSON string never deserialises into these structs, so this yields an error.
        return serde_json::from_value(serde_json::Value::String("expected a JSON object".into()));
    }
    serde_json::from_value(v)
}

/// Route one request. Pure apart from reading the built-in library/health.
pub fn route(method: &str, path: &str, body: &[u8]) -> Response {
    let path = path.split('?').next().unwrap_or(path);
    match (method, path) {
        ("GET", "/favicon.ico") | ("HEAD", "/favicon.ico") => Response {
            status: 204,
            content_type: "image/x-icon",
            body: Vec::new(),
        },
        ("GET", "/") | ("GET", "/index.html") => Response {
            status: 200,
            content_type: "text/html; charset=utf-8",
            body: INDEX_HTML.as_bytes().to_vec(),
        },
        ("GET", "/api/meta") => json_response(
            200,
            &json!({"version": crate::VERSION, "needs": NEEDS, "anti_bot": ANTI_BOT,
                    "sites": builtin_recipes().recipes.iter().map(|r| r.site.clone()).collect::<Vec<_>>()}),
        ),
        ("POST", "/api/decide") => match parse_object::<DecisionRequest>(body) {
            Ok(req) => match decide(&req) {
                Ok(d) => json_response(200, &serde_json::to_value(d).unwrap_or_default()),
                Err(e) => error(400, e.to_string()),
            },
            Err(e) => error(400, format!("请求不是合法的决策 JSON: {e}")),
        },
        ("POST", "/api/gate") => match serde_json::from_slice::<GateInput>(body) {
            Ok(g) => {
                let lib = builtin_recipes();
                let failures = check_taskbook(&g.taskbook, &lib);
                json_response(
                    200,
                    &json!({"pass": failures.is_empty(), "failures": failures,
                            "sites": lib.recipes.iter().map(|r| &r.site).collect::<Vec<_>>()}),
                )
            }
            Err(e) => error(400, format!("请求须为 {{\"taskbook\": \"...\"}}: {e}")),
        },
        ("POST", "/api/accept") => match parse_object::<FetchResult>(body) {
            Ok(r) => json_response(200, &serde_json::to_value(accept(&r)).unwrap_or_default()),
            Err(e) => error(400, format!("请求不是合法的结果 JSON: {e}")),
        },
        ("GET", "/api/health") => {
            let h = run_health(&HealthOptions::default());
            json_response(200, &serde_json::to_value(h).unwrap_or_default())
        }
        (_, "/api/decide") | (_, "/api/gate") | (_, "/api/accept") => {
            error(405, "该接口只接受 POST")
        }
        (_, "/") | (_, "/index.html") | (_, "/api/health") | (_, "/api/meta") => {
            error(405, "该接口只接受 GET")
        }
        _ => error(404, "not found"),
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Error",
    }
}

fn write_response(stream: &mut TcpStream, r: &Response) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'none'\r\n\r\n",
        r.status,
        reason(r.status),
        r.content_type,
        r.body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(&r.body)?;
    stream.flush()
}

/// True when a `Host` header value names this loopback server: `127.0.0.1`,
/// `localhost` or `[::1]`, each with an optional `:port`. Anything else (for
/// example a DNS-rebinding name) is rejected.
pub fn host_allowed(value: &str) -> bool {
    let v = value.trim();
    let name = if let Some(rest) = v.strip_prefix('[') {
        let Some((inner, after)) = rest.split_once(']') else {
            return false;
        };
        if inner != "::1" || !valid_port_suffix(after) {
            return false;
        }
        return true;
    } else if let Some((h, port)) = v.rsplit_once(':') {
        if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) || port.len() > 5 {
            return false;
        }
        h
    } else {
        v
    };
    name.eq_ignore_ascii_case("127.0.0.1") || name.eq_ignore_ascii_case("localhost")
}

fn valid_port_suffix(after: &str) -> bool {
    after.is_empty()
        || after
            .strip_prefix(':')
            .map(|p| !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit()))
            .unwrap_or(false)
}

fn read_request(stream: &TcpStream) -> Result<(String, String, Vec<u8>), Response> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let mut total = 0usize;
    reader
        .read_line(&mut line)
        .map_err(|e| error(400, e.to_string()))?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    if method.is_empty() || path.is_empty() {
        return Err(error(400, "malformed request line"));
    }
    let mut len = 0usize;
    let mut hosts: Vec<String> = Vec::new();
    loop {
        let mut h = String::new();
        let n = reader
            .read_line(&mut h)
            .map_err(|e| error(400, e.to_string()))?;
        if n == 0 || h == "\r\n" || h == "\n" {
            break;
        }
        total += n;
        if total > MAX_HEADER_BYTES {
            return Err(error(400, "headers too large"));
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                len = v
                    .trim()
                    .parse()
                    .map_err(|_| error(400, "bad Content-Length"))?;
            }
            if k.trim().eq_ignore_ascii_case("host") {
                hosts.push(v.trim().to_string());
            }
            if k.trim().eq_ignore_ascii_case("transfer-encoding") {
                return Err(error(400, "chunked bodies are not supported"));
            }
        }
    }
    if len > MAX_BODY {
        return Err(error(413, format!("请求体超过上限 {MAX_BODY} 字节")));
    }
    let mut body = vec![0u8; len];
    reader
        .read_exact(&mut body)
        .map_err(|e| error(400, format!("请求体不完整: {e}")))?;
    // Malformed requests keep their 400; a well-formed request with a missing,
    // duplicated or non-loopback Host is refused (DNS-rebinding defence).
    if hosts.len() != 1 || !host_allowed(&hosts[0]) {
        return Err(error(
            403,
            "Host 头必须是 127.0.0.1、localhost 或 [::1]（可带端口） / Host header must be 127.0.0.1, localhost or [::1]",
        ));
    }
    Ok((method, path, body))
}

fn handle(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));
    let resp = match read_request(&stream) {
        Ok((m, p, b)) => route(&m, &p, &b),
        Err(r) => r,
    };
    let _ = write_response(&mut stream, &resp);
}

/// Bind 'bind:port' (loopback only) and serve until the process is stopped.
/// Prints the listening URL on stdout.
pub fn serve(bind: &str, port: u16) -> Result<(), String> {
    let ip: IpAddr = bind
        .parse()
        .map_err(|_| format!("--bind 须为 IP 地址，收到 {bind:?}"))?;
    if !ip.is_loopback() {
        return Err(format!(
            "工作台只允许绑定回环地址（127.0.0.1 / ::1），拒绝 {bind}"
        ));
    }
    let listener =
        TcpListener::bind((ip, port)).map_err(|e| format!("无法监听 {bind}:{port}: {e}"))?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let host = if addr.is_ipv6() {
        format!("[{}]", addr.ip())
    } else {
        addr.ip().to_string()
    };
    println!(
        "FetchTree workbench listening on http://{}:{}/",
        host,
        addr.port()
    );
    let _ = std::io::stdout().flush();
    let pool = Arc::new(Pool::new(8));
    for conn in listener.incoming().flatten() {
        pool.run(move || handle(conn));
    }
    Ok(())
}

/// Fixed-size worker pool with a bounded queue; overflow connections are handled inline.
struct Pool {
    tx: std::sync::mpsc::SyncSender<Box<dyn FnOnce() + Send>>,
}

impl Pool {
    fn new(n: usize) -> Self {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Box<dyn FnOnce() + Send>>(64);
        let rx = Arc::new(std::sync::Mutex::new(rx));
        for _ in 0..n {
            let rx = Arc::clone(&rx);
            std::thread::spawn(move || loop {
                let job = {
                    let guard = match rx.lock() {
                        Ok(g) => g,
                        Err(p) => p.into_inner(),
                    };
                    guard.recv()
                };
                match job {
                    Ok(j) => j(),
                    Err(_) => break,
                }
            });
        }
        Pool { tx }
    }
    fn run(&self, job: impl FnOnce() + Send + 'static) {
        if let Err(e) = self.tx.try_send(Box::new(job)) {
            match e {
                std::sync::mpsc::TrySendError::Full(j)
                | std::sync::mpsc::TrySendError::Disconnected(j) => j(),
            }
        }
    }
}
