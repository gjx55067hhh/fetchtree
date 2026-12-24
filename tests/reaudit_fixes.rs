//! Regression tests for the re-audit findings (FetchTree 0.1.0 @ 4b13992).
use fetchtree::acceptance::{accept, FetchResult};
use fetchtree::gate::check_taskbook;
use fetchtree::recipes::builtin_recipes;
use serde_json::json;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

fn r(v: serde_json::Value) -> FetchResult {
    serde_json::from_value(v).unwrap()
}
fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

// ---------- must-fix 1: committed demo output equals what the binary generates ----------
fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                let rel = p
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                let mut bytes = std::fs::read(&p).unwrap();
                // Git may check text files out with CRLF on Windows; compare content only.
                if let Ok(text) = std::str::from_utf8(&bytes) {
                    if text.contains("\r\n") {
                        bytes = text.replace("\r\n", "\n").into_bytes();
                    }
                }
                out.insert(rel, bytes);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn generate_demo(tag: &str) -> PathBuf {
    let out = std::env::temp_dir().join(format!(
        "fetchtree-demo-check-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let o = Command::new(env!("CARGO_BIN_EXE_fetchtree"))
        .args(["demo", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(o.status.success(), "demo failed: {o:?}");
    out
}

fn compare_trees(a: &BTreeMap<String, Vec<u8>>, b: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let mut diffs = vec![];
    for (k, v) in a {
        match b.get(k) {
            None => diffs.push(format!("{k}: missing in committed docs/demo-output")),
            Some(w) if w != v => diffs.push(format!("{k}: content differs")),
            _ => {}
        }
    }
    for k in b.keys() {
        if !a.contains_key(k) {
            diffs.push(format!("{k}: committed but not generated"));
        }
    }
    diffs
}

#[test]
fn demo_generation_is_deterministic() {
    let a = generate_demo("a");
    let b = generate_demo("b");
    let d = compare_trees(&tree(&a), &tree(&b));
    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
    assert!(d.is_empty(), "{d:?}");
}

#[test]
fn committed_demo_output_matches_binary_output() {
    let gen = generate_demo("cmp");
    let d = compare_trees(&tree(&gen), &tree(&repo().join("docs/demo-output")));
    let _ = std::fs::remove_dir_all(&gen);
    assert!(
        d.is_empty(),
        "docs/demo-output is stale; regenerate with `fetchtree demo --out docs/demo-output`: {d:?}"
    );
}

// ---------- must-fix 2: parity chart and docs state the text-agreement qualification ----------
#[test]
fn parity_chart_generator_states_citation_stripping_qualification() {
    let py = std::fs::read_to_string(repo().join("assets/make_visuals.py")).unwrap();
    assert!(
        py.contains("routing mismatch"),
        "chart must label the decision bar as routing mismatches"
    );
    assert!(
        py.contains("source_policy_citation_lines_stripped"),
        "chart must read the stripped-citation count from the differential result"
    );
    assert!(
        py.contains("citation"),
        "chart caption must mention the stripped policy-source citation"
    );
}

fn after_chart(doc: &str) -> String {
    let text = std::fs::read_to_string(repo().join(doc)).unwrap();
    let i = text
        .find("assets/chart-parity.png")
        .unwrap_or_else(|| panic!("{doc} does not show assets/chart-parity.png"));
    text[i..].chars().take(900).collect()
}

#[test]
fn docs_state_parity_qualification_next_to_chart() {
    for doc in ["README.md", "README.zh-CN.md"] {
        let s = after_chart(doc);
        assert!(
            s.contains("11,136"),
            "{doc}: qualification (11,136 stripped citation lines) missing next to chart-parity.png"
        );
        assert!(
            s.to_lowercase().contains("routing") || s.contains("路由"),
            "{doc}: routing-mismatch statement missing next to chart-parity.png"
        );
    }
}

// ---------- suggestion: Host header allow-list ----------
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
        .stderr(Stdio::null())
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
    (Server(c), url[7..].to_string())
}
fn raw_request(addr: &str, raw: &str) -> u16 {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    s.write_all(raw.as_bytes()).unwrap();
    let mut bytes = Vec::new();
    let _ = s.read_to_end(&mut bytes);
    let buf = String::from_utf8_lossy(&bytes).to_string();
    buf.split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0)
}
fn get_with_host(addr: &str, path: &str, host: Option<&str>) -> u16 {
    let h = host.map(|h| format!("Host: {h}\r\n")).unwrap_or_default();
    raw_request(
        addr,
        &format!("GET {path} HTTP/1.1\r\n{h}Connection: close\r\n\r\n"),
    )
}

#[test]
fn serve_accepts_only_loopback_host_headers() {
    let (_s, addr) = start_server();
    let port = addr.rsplit(':').next().unwrap().to_string();
    for h in [
        "127.0.0.1".to_string(),
        format!("127.0.0.1:{port}"),
        "localhost".to_string(),
        format!("localhost:{port}"),
        "LOCALHOST".to_string(),
        "[::1]".to_string(),
        format!("[::1]:{port}"),
    ] {
        assert_eq!(get_with_host(&addr, "/", Some(&h)), 200, "allowed host {h}");
    }
    for h in [
        "evil.example",
        "evil.example:80",
        "localhost.evil.example",
        "127.0.0.1.evil.example",
        "0.0.0.0",
        "[::2]",
        "::1",
        "localhost:",
        "localhost:abc",
    ] {
        let st = get_with_host(&addr, "/", Some(h));
        assert!(
            st == 403 || st == 400,
            "host {h} should be rejected, got {st}"
        );
        let st = get_with_host(&addr, "/api/health", Some(h));
        assert!(
            st == 403 || st == 400,
            "host {h} should be rejected on API, got {st}"
        );
    }
    let st = get_with_host(&addr, "/", None);
    assert!(
        st == 403 || st == 400,
        "missing Host should be rejected, got {st}"
    );
    let st = raw_request(
        &addr,
        "GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nHost: evil.example\r\nConnection: close\r\n\r\n",
    );
    assert!(
        st == 403 || st == 400,
        "duplicate Host should be rejected, got {st}"
    );
}

// ---------- suggestion: /favicon.ico ----------
#[test]
fn serve_favicon_returns_204() {
    let (_s, addr) = start_server();
    assert_eq!(get_with_host(&addr, "/favicon.ico", Some(&addr)), 204);
}

// ---------- suggestion: ideographic full stop in alias matching ----------
#[test]
fn gate_treats_ideographic_full_stop_as_dot_in_aliases() {
    let lib = builtin_recipes();
    for tb in [
        "# 任务书\n## 目标\n抓取 X。com 上的公开帖子\n",
        "# 任务书\n## 目标\n抓取 twitter。COM 上的公开帖子\n",
        "# 任务书\n## 目标\n打开 bilibili。com 视频\n",
    ] {
        assert!(!check_taskbook(tb, &lib).is_empty(), "{tb}");
    }
    let f = std::env::temp_dir().join(format!("fetchtree-ideo-{}.md", std::process::id()));
    std::fs::write(
        &f,
        "# 任务书
## 目标
抓取 X。com 上的公开帖子
",
    )
    .unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fetchtree"))
        .arg("gate")
        .arg(&f)
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&f);
    assert_eq!(o.status.code(), Some(2));
}

// ---------- suggestion: acceptance normalisation gaps ----------
fn rejected(body: &str) -> bool {
    !accept(&r(json!({"status": 200, "body": body}))).accepted
}

#[test]
fn acceptance_drops_more_invisible_characters() {
    for c in [
        '\u{2065}', '\u{FFF9}', '\u{3164}', '\u{115F}', '\u{2800}', '\u{17B4}', '\u{FE0F}',
        '\u{180B}',
    ] {
        let blank: String = std::iter::repeat_n(c, 5).collect();
        assert!(
            rejected(&blank),
            "blank body of U+{:04X} accepted",
            c as u32
        );
        let hidden = format!("cap{c}tch{c}a");
        assert!(
            rejected(&hidden),
            "captcha hidden with U+{:04X} accepted",
            c as u32
        );
    }
}

#[test]
fn acceptance_decodes_html_entities_before_matching() {
    for body in [
        "c&#97;ptcha required",
        "c&#x61;ptcha required",
        "c&#X61;ptcha required",
        "c&amp;#97;ptcha required",
        "Please solve the c&NewLine;aptcha",
        "cap&#116;cha",
        "Press &amp; Hold to continue",
    ] {
        assert!(rejected(body), "entity-obfuscated marker accepted: {body}");
    }
}

#[test]
fn acceptance_folds_cyrillic_homoglyphs() {
    for body in [
        "\u{0441}aptcha", // с
        "captch\u{0430}", // а
        "c\u{0430}ptch\u{0430}",
        "\u{0421}APTCHA check", // С upper
    ] {
        assert!(rejected(body), "homoglyph captcha accepted: {body}");
    }
}

#[test]
fn acceptance_detects_letter_spaced_captcha() {
    for body in [
        "c a p t c h a",
        "c.a.p.t.c.h.a",
        "C-A-P-T-C-H-A",
        "c_a_p_t_c_h_a",
    ] {
        assert!(rejected(body), "spaced captcha accepted: {body}");
    }
}

#[test]
fn acceptance_detects_additional_challenge_and_login_phrases() {
    for body in [
        "Press & Hold to confirm you are a human",
        "Slide right to complete the puzzle",
        "Pardon Our Interruption",
        "<div class=\"cf-turnstile\"></div>",
        "登录后查看全部内容",
    ] {
        assert!(rejected(body), "challenge page accepted: {body}");
    }
}

#[test]
fn acceptance_normalisation_keeps_ordinary_pages_accepted() {
    for body in [
        "Widget price USD 12.00, in stock. Ships in 2 days.",
        "The cap &amp; gown sale ends Friday. Category: hats.",
        "Press the hold button on the remote to pause playback.",
        "Version 1.2.3 released; see c. 1990 archives.",
        "Москва погода сегодня: солнечно, +5 градусов.",
        "Tom &amp; Jerry &#169; 2026",
        "Slide the price slider to filter results.",
    ] {
        let a = accept(&r(json!({"status": 200, "body": body})));
        assert!(
            a.accepted,
            "ordinary page rejected: {body} {:?}",
            a.failures
        );
    }
}

// ---------- suggestion: document the CLI --json api_covers default ----------
#[test]
fn api_covers_cli_json_default_is_documented() {
    for doc in ["README.md", "README.zh-CN.md", "FINAL_RELEASE_SPEC.md"] {
        let s = std::fs::read_to_string(repo().join(doc)).unwrap();
        assert!(
            s.contains("api_covers") && s.contains("--json"),
            "{doc} does not document the CLI --json api_covers default"
        );
    }
    // Observed behaviour, kept for source parity: CLI --json treats an omitted
    // api_covers as false unless --has-api/--api-covers flags are given.
    let o = Command::new(env!("CARGO_BIN_EXE_fetchtree"))
        .args([
            "decide",
            "--json",
            r#"{"need":"structured","has_api":true}"#,
        ])
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["primary"], "firecrawl_local");
    let lib: fetchtree::decision::DecisionRequest =
        serde_json::from_str(r#"{"need":"structured","has_api":true}"#).unwrap();
    assert_eq!(
        fetchtree::decision::decide(&lib).unwrap().primary.as_str(),
        "official_api_connector"
    );
}

// ---------- suggestion: Host allow-list, in-process unit coverage ----------
#[test]
fn host_allowed_accepts_loopback_names_only() {
    use fetchtree::workbench::host_allowed;
    for h in [
        "127.0.0.1",
        "127.0.0.1:8765",
        "localhost",
        "localhost:80",
        "LocalHost:1",
        "[::1]",
        "[::1]:8765",
        " localhost ",
    ] {
        assert!(host_allowed(h), "{h} should be allowed");
    }
    for h in [
        "",
        "evil.example",
        "evil.example:80",
        "localhost.evil.example",
        "127.0.0.1.evil.example",
        "0.0.0.0",
        "::1",
        "[::2]",
        "[::1",
        "[::1]x",
        "[::1]:",
        "[::1]:abc",
        "localhost:",
        "localhost:abc",
        "localhost:123456",
        "127.0.0.2",
    ] {
        assert!(!host_allowed(h), "{h} should be rejected");
    }
}

#[test]
fn router_favicon_is_204_and_entity_decoder_is_conservative() {
    let f = fetchtree::workbench::route("GET", "/favicon.ico", b"");
    assert_eq!(f.status, 204);
    assert!(f.body.is_empty());
    use fetchtree::acceptance::decode_html_entities as dec;
    assert_eq!(dec("a &amp; b"), "a & b");
    assert_eq!(dec("&#65;&#x42;&#X43;"), "ABC");
    assert_eq!(
        dec("Tom & Jerry; &unknown; &#; &#xZZ; &"),
        "Tom & Jerry; &unknown; &#; &#xZZ; &"
    );
    assert_eq!(dec("&#0;&#x110000;"), "&#0;&#x110000;");
    assert_eq!(
        fetchtree::acceptance::join_spaced_letters("a b c and x.y"),
        "a b c and x.y"
    );
    assert_eq!(
        fetchtree::acceptance::join_spaced_letters("c a p t c h a!"),
        "captcha!"
    );
}
