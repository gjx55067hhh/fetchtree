//! Regression tests for the independent audit findings (FetchTree 0.1.0 @ 9f6ec07).
use fetchtree::acceptance::{accept, FetchResult};
use fetchtree::decision::{decide, DecisionRequest};
use fetchtree::gate::check_taskbook;
use fetchtree::recipes::{builtin_recipes, Library};
use serde_json::json;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::Duration;

fn r(v: serde_json::Value) -> FetchResult {
    serde_json::from_value(v).unwrap()
}
fn ft(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fetchtree"))
        .args(args)
        .output()
        .unwrap()
}
fn code(o: &Output) -> i32 {
    o.status.code().unwrap_or(-1)
}
fn has(a: &fetchtree::acceptance::Acceptance, class: &str) -> bool {
    a.failures.iter().any(|f| f.class == class)
}

// ---------- item 2: invalid UTF-8 arguments ----------
#[cfg(unix)]
#[test]
fn invalid_utf8_arguments_exit_1_without_panic() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    let bad = OsString::from_vec(vec![0xff]);
    for args in [
        vec![
            OsString::from("decide"),
            OsString::from("--need"),
            bad.clone(),
        ],
        vec![bad.clone()],
        vec![OsString::from("gate"), bad.clone()],
        vec![
            OsString::from("decide"),
            OsString::from_vec(b"--url=\xff".to_vec()),
        ],
    ] {
        let o = Command::new(env!("CARGO_BIN_EXE_fetchtree"))
            .args(&args)
            .output()
            .unwrap();
        assert_eq!(
            code(&o),
            1,
            "args {args:?}: stderr {}",
            String::from_utf8_lossy(&o.stderr)
        );
        assert!(String::from_utf8_lossy(&o.stderr).contains("UTF-8"));
    }
}

// ---------- item 4: case-insensitive gate aliases ----------
#[test]
fn gate_aliases_are_case_insensitive() {
    let lib = builtin_recipes();
    for tb in [
        "# 任务书\n## 目标\n抓取 X.COM 上的公开帖子\n",
        "# 任务书\n## 目标\n抓取 Twitter.com 上的公开帖子\n",
        "# 任务书\n## 目标\n打开 WWW.BILIBILI.COM 视频\n",
        "# 任务书\n## 目标\n打开 Platform-A.com 视频\n",
    ] {
        assert!(!check_taskbook(tb, &lib).is_empty(), "{tb}");
    }
    // Upper-case mention with the recipe carried verbatim still passes.
    let x = lib.find_site("x").unwrap();
    let mut tb = String::from("# 任务书\n## 目标\n抓取 X.COM 公开帖\n## 站点配方\n");
    for l in &x.lines {
        tb.push_str(l);
        tb.push('\n');
    }
    assert!(
        check_taskbook(&tb, &lib).is_empty(),
        "{:?}",
        check_taskbook(&tb, &lib)
    );
    // Unrelated text stays green.
    assert!(check_taskbook("# 任务书\n## 目标\n本机脚本\n", &lib).is_empty());
}

#[test]
fn gate_cli_uppercase_alias_exits_2() {
    let dir = std::env::temp_dir().join(format!("ft-gate-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("tb.md");
    std::fs::write(&p, "# 任务书\n## 目标\n抓取 X.COM 上的公开帖子\n").unwrap();
    let o = ft(&["gate", p.to_str().unwrap()]);
    assert_eq!(code(&o), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn loaded_dir_matching_is_case_insensitive() {
    let lib: Library = builtin_recipes();
    assert!(!lib.matching("see TWITTER.COM").is_empty());
}

// ---------- item 5: acceptance bypasses ----------
#[test]
fn zero_width_only_body_is_empty() {
    for body in [
        "\u{200b}",
        "\u{200b}\u{200c}\u{200d}\u{feff}",
        " \u{2060}\n\u{00ad}",
        "\u{200e}\u{200f}",
    ] {
        let a = accept(&r(json!({"status": 200, "body": body})));
        assert!(
            !a.accepted && has(&a, "empty_shell"),
            "{body:?} -> {:?}",
            a.failures
        );
    }
}

#[test]
fn obfuscated_captcha_markers_are_detected() {
    for body in [
        "Please solve the cap\u{200b}tcha to continue. Some text.",
        "请完成 ｃａｐｔｃｈａ 验证后继续访问",
        "请完成人机验证",
        "Checking your browser before accessing the site.",
        "CAPTCHA required",
        "Verify you are human",
        "Just a moment... Enable JavaScript and cookies to continue",
    ] {
        let a = accept(&r(json!({"status": 200, "body": body})));
        assert!(
            !a.accepted && has(&a, "captcha"),
            "{body:?} -> {:?}",
            a.failures
        );
    }
}

#[test]
fn obfuscated_login_and_refusal_markers_are_detected() {
    let a = accept(&r(json!({"status": 200, "body": "Access\u{200b} Denied"})));
    assert!(has(&a, "explicit_refusal"), "{:?}", a.failures);
    let a = accept(&r(json!({"status": 200, "body": "请先登\u{200b}录"})));
    assert!(has(&a, "login_wall"), "{:?}", a.failures);
}

#[test]
fn live_state_source_kind_is_normalised_and_validated() {
    for k in [
        "Cache",
        "CACHE",
        "Search_Snippet",
        "cache ",
        "cache\u{200b}",
    ] {
        let a = accept(&r(
            json!({"status": 200, "body": "price 12", "need": "live_state", "source_kind": k}),
        ));
        assert!(has(&a, "stale_live_state"), "{k:?} -> {:?}", a.failures);
    }
    for k in ["unknown", "google_cache", "", "mirror"] {
        let a = accept(&r(
            json!({"status": 200, "body": "price 12", "need": "live_state", "source_kind": k}),
        ));
        assert!(!a.accepted, "{k:?} -> {:?}", a.failures);
    }
    for k in ["live_page", "Live_Page", "official_api", "connector"] {
        let a = accept(&r(
            json!({"status": 200, "body": "price 12", "need": "live_state", "source_kind": k}),
        ));
        assert!(a.accepted, "{k:?} -> {:?}", a.failures);
    }
}

#[test]
fn misspelled_need_is_rejected() {
    for n in ["live-state", "Live_State", "live state", "livestate", ""] {
        let a = accept(&r(
            json!({"status": 200, "body": "price 12", "need": n, "source_kind": "cache"}),
        ));
        assert!(
            !a.accepted && has(&a, "invalid_need"),
            "{n:?} -> {:?}",
            a.failures
        );
    }
    let a = accept(&r(
        json!({"status": 200, "body": "price 12", "need": "single_page"}),
    ));
    assert!(a.accepted);
}

#[test]
fn zero_width_inside_required_field_value_is_empty() {
    let a = accept(&r(
        json!({"status": 200, "body": "ok text", "required_fields": ["price"], "fields": {"price": "\u{200b}"}}),
    ));
    assert!(has(&a, "fields_missing"));
}

// ---------- item 6: recipe pointers resolve ----------
fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// GitHub-style heading slug.
fn slug(h: &str) -> String {
    h.trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || c.is_whitespace())
        .map(|c| if c.is_whitespace() { '-' } else { c })
        .collect()
}

fn resolves(root: &Path, ptr: &str) -> bool {
    let Some((file, anchor)) = ptr.split_once('#') else {
        return false;
    };
    let Ok(text) = std::fs::read_to_string(root.join(file)) else {
        return false;
    };
    text.lines().any(|l| {
        l.strip_prefix('#')
            .map(|rest| slug(rest.trim_start_matches('#')) == anchor)
            .unwrap_or(false)
    }) || text.contains(&format!("id=\"{anchor}\""))
}

#[test]
fn every_decision_recipe_pointer_resolves_to_a_shipped_heading() {
    let mut seen = std::collections::BTreeSet::new();
    for need in fetchtree::decision::NEEDS {
        for url in [
            "",
            "https://x.com/a",
            "https://platform-a.com/",
            "https://example.org/",
        ] {
            for (own, anti) in [(false, "none"), (true, "none"), (false, "popup_closeable")] {
                let req: DecisionRequest = serde_json::from_value(json!({"need": need, "url": url, "own_account": own, "anti_bot": anti, "pages": 30})).unwrap();
                for p in decide(&req).unwrap().recipes {
                    seen.insert(p);
                }
            }
        }
    }
    assert!(seen.len() >= 4, "{seen:?}");
    for p in &seen {
        assert!(!p.starts_with("recipes.md"), "broken pointer {p}");
        assert!(resolves(&repo(), p), "pointer {p} does not resolve");
    }
    assert!(seen.iter().any(|p| p.contains("发现与一手回溯")));
    assert!(seen.iter().any(|p| p.contains("整站爬取")));
}

#[test]
fn demo_output_pointers_resolve() {
    let d: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(repo().join("docs/demo-output/decisions.json")).unwrap(),
    )
    .unwrap();
    let s = d.to_string();
    assert!(
        !s.contains("/recipes.md#") && !s.starts_with("recipes.md#"),
        "demo output still has recipes.md pointers"
    );
}

// ---------- item 3: interactive local workbench ----------
struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start_server() -> (Server, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fetchtree"))
        .args(["serve", "--port", "0"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(c.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let url = line
        .split_whitespace()
        .find(|w| w.starts_with("http://"))
        .unwrap_or("")
        .trim_end_matches('/')
        .to_string();
    assert!(
        url.starts_with("http://127.0.0.1:"),
        "server banner: {line:?}"
    );
    (Server(c), url[7..].to_string())
}

fn http(addr: &str, method: &str, path: &str, body: &str) -> (u16, String, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let _ = write!(s, "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    let mut buf = Vec::new();
    // The server may close the connection right after answering (e.g. 413 for an
    // oversized body) while the client is still sending, which surfaces as a
    // reset/abort on some platforms. Keep whatever response bytes arrived and
    // let the caller's status assertion decide.
    let mut chunk = [0u8; 16 * 1024];
    loop {
        match s.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::ConnectionReset
                        | std::io::ErrorKind::ConnectionAborted
                        | std::io::ErrorKind::BrokenPipe
                ) =>
            {
                break
            }
            Err(e) => panic!("read response failed: {e}"),
        }
    }
    let text = String::from_utf8_lossy(&buf).to_string();
    let (head, b) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    (status, head.to_string(), b.to_string())
}

#[test]
fn workbench_serves_interactive_offline_ui() {
    let (_s, addr) = start_server();
    let (st, head, body) = http(&addr, "GET", "/", "");
    assert_eq!(st, 200);
    assert!(head.to_lowercase().contains("content-security-policy"));
    for needle in [
        "<script",
        "<form",
        "<textarea",
        "api/decide",
        "api/gate",
        "api/accept",
        "api/health",
    ] {
        assert!(body.contains(needle), "workbench page lacks {needle}");
    }
    for ext in ["http://", "https://", "src=\"", "@import"] {
        assert!(!body.contains(ext), "external asset reference {ext}");
    }
    assert_eq!(http(&addr, "GET", "/nope", "").0, 404);
    // The inline script must be closed by a real end tag, otherwise the page is inert.
    assert!(body.contains("</script>"));
    assert!(!body.contains("<\\/script>"));
}

#[test]
fn workbench_api_matches_library_results() {
    let (_s, addr) = start_server();
    let req = json!({"url": "https://x.com/a/status/1", "need": "single_page"});
    let (st, _, b) = http(&addr, "POST", "/api/decide", &req.to_string());
    assert_eq!(st, 200);
    let got: serde_json::Value = serde_json::from_str(&b).unwrap();
    let want =
        serde_json::to_value(decide(&serde_json::from_value(req).unwrap()).unwrap()).unwrap();
    assert_eq!(got, want);

    let (st, _, b) = http(&addr, "POST", "/api/decide", "{\"need\": \"bogus\"}");
    assert_eq!(st, 400, "{b}");
    let (st, _, _) = http(&addr, "POST", "/api/decide", "not json");
    assert_eq!(st, 400);

    let (st, _, b) = http(
        &addr,
        "POST",
        "/api/gate",
        &json!({"taskbook": "# t\n## 目标\n抓取 X.COM"}).to_string(),
    );
    assert_eq!(st, 200);
    let g: serde_json::Value = serde_json::from_str(&b).unwrap();
    assert_eq!(g["pass"], false);

    let green =
        std::fs::read_to_string(repo().join("docs/demo-output/inputs/taskbook-green.md")).unwrap();
    let (_, _, b) = http(
        &addr,
        "POST",
        "/api/gate",
        &json!({"taskbook": green}).to_string(),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&b).unwrap()["pass"],
        true
    );

    let (st, _, b) = http(
        &addr,
        "POST",
        "/api/accept",
        &json!({"status": 200, "body": "\u{200b}"}).to_string(),
    );
    assert_eq!(st, 200);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&b).unwrap()["accepted"],
        false
    );
    let (_, _, b) = http(
        &addr,
        "POST",
        "/api/accept",
        &json!({"status": 200, "body": "complete article text"}).to_string(),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&b).unwrap()["accepted"],
        true
    );
    assert_eq!(
        http(&addr, "POST", "/api/accept", "{\"bogus_field\": 1}").0,
        400
    );

    let (st, _, b) = http(&addr, "GET", "/api/health", "");
    assert_eq!(st, 200);
    let h: serde_json::Value = serde_json::from_str(&b).unwrap();
    assert!(
        h["items"]
            .as_array()
            .map(|a| !a.is_empty())
            .unwrap_or(false),
        "{b}"
    );
}

#[test]
fn workbench_handles_concurrent_requests_and_oversize_bodies() {
    let (_s, addr) = start_server();
    let hs: Vec<_> = (0..16)
        .map(|_| {
            let a = addr.clone();
            std::thread::spawn(move || http(&a, "POST", "/api/decide", "{\"need\":\"search\"}").0)
        })
        .collect();
    for h in hs {
        assert_eq!(h.join().unwrap(), 200);
    }
    // The server rejects by Content-Length before reading the body and then
    // closes, so sending megabytes can race the close. Announce an oversized
    // body instead and check the 413 (limit is 2 MiB).
    let mut s = TcpStream::connect(&addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let _ = write!(
        s,
        "POST /api/gate HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        3 * 1024 * 1024
    );
    let mut buf = Vec::new();
    let _ = s.read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    let st: u16 = text
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    assert_eq!(st, 413, "response: {text:?}");
}

#[test]
fn serve_refuses_non_loopback_bind() {
    let o = ft(&["serve", "--bind", "0.0.0.0", "--port", "0"]);
    assert_eq!(code(&o), 1);
    assert!(String::from_utf8_lossy(&o.stderr).contains("回环"));
    let o = ft(&["serve", "--port", "notaport"]);
    assert_eq!(code(&o), 1);
}

#[test]
fn embedded_workbench_page_has_closed_script_and_no_external_assets() {
    let h = fetchtree::workbench::INDEX_HTML;
    assert!(h.contains("<script>") && h.contains("</script>"));
    assert!(!h.contains("http://") && !h.contains("https://"));
}

// ---------- item 3: in-process router tests (also counted by coverage) ----------
fn body_str(r: &fetchtree::workbench::Response) -> String {
    String::from_utf8(r.body.clone()).unwrap()
}

#[test]
fn router_serves_page_meta_and_apis() {
    use fetchtree::workbench::route;
    let p = route("GET", "/", b"");
    assert_eq!(p.status, 200);
    assert!(body_str(&p).contains("api/decide"));
    assert_eq!(route("GET", "/index.html?x=1", b"").status, 200);
    let m = route("GET", "/api/meta", b"");
    assert_eq!(m.status, 200);
    assert!(body_str(&m).contains("live_state"));
    let d = route("POST", "/api/decide", br#"{"need":"site_crawl"}"#);
    assert_eq!(d.status, 200);
    assert!(body_str(&d).contains("docs/general-recipes.md#"));
    assert_eq!(route("POST", "/api/decide", br#"{"pages":-3}"#).status, 400);
    assert_eq!(route("POST", "/api/decide", b"[]").status, 400);
    let g = route(
        "POST",
        "/api/gate",
        json!({"taskbook": "# t\n## 目标\n看 TWITTER.COM"})
            .to_string()
            .as_bytes(),
    );
    assert_eq!(g.status, 200);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&body_str(&g)).unwrap()["pass"],
        false
    );
    assert_eq!(route("POST", "/api/gate", b"{}").status, 400);
    let a = route(
        "POST",
        "/api/accept",
        json!({"status": 200, "body": "请完成人机验证"})
            .to_string()
            .as_bytes(),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&body_str(&a)).unwrap()["accepted"],
        false
    );
    assert_eq!(route("POST", "/api/accept", b"{").status, 400);
    let h = route("GET", "/api/health", b"");
    assert_eq!(h.status, 200);
    assert!(body_str(&h).contains("17280"));
    assert_eq!(route("GET", "/api/decide", b"").status, 405);
    assert_eq!(route("POST", "/api/health", b"").status, 405);
    assert_eq!(route("POST", "/", b"").status, 405);
    assert_eq!(route("GET", "/missing", b"").status, 404);
}

#[test]
fn serve_rejects_bad_bind_addresses_and_busy_ports() {
    use fetchtree::workbench::serve;
    assert!(serve("not-an-ip", 0).is_err());
    assert!(serve("0.0.0.0", 0).unwrap_err().contains("回环"));
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    assert!(serve("127.0.0.1", port).is_err());
}

#[test]
fn workbench_rejects_malformed_http_requests() {
    let (_s, addr) = start_server();
    for (raw, want) in [
        (
            &b"

"[..],
            400,
        ),
        (
            &b"POST /api/gate HTTP/1.1
Content-Length: abc

"[..],
            400,
        ),
        (
            &b"POST /api/gate HTTP/1.1
Transfer-Encoding: chunked

0

"[..],
            400,
        ),
        (
            &b"POST /api/gate HTTP/1.1
Content-Length: 50

short"[..],
            400,
        ),
    ] {
        let mut s = TcpStream::connect(&addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let _ = s.write_all(raw);
        let _ = s.shutdown(std::net::Shutdown::Write);
        let mut buf = String::new();
        let _ = s.read_to_string(&mut buf);
        let st: u16 = buf
            .split_whitespace()
            .nth(1)
            .and_then(|c| c.parse().ok())
            .unwrap_or(0);
        assert_eq!(st, want, "{raw:?} -> {buf}");
    }
    // Oversized headers.
    let mut s = TcpStream::connect(&addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut raw = String::from(
        "GET / HTTP/1.1
",
    );
    for i in 0..400 {
        raw.push_str(&format!(
            "X-Pad-{i}: {}
",
            "a".repeat(60)
        ));
    }
    raw.push_str("\r\n");
    let _ = s.write_all(raw.as_bytes());
    let mut buf = String::new();
    let _ = s.read_to_string(&mut buf);
    assert!(buf.starts_with("HTTP/1.1 400"), "{buf}");
}
