//! Adversarial and edge-case tests.
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn ft(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fetchtree"))
        .args(args)
        .output()
        .expect("run fetchtree")
}
fn code(o: &Output) -> i32 {
    o.status.code().unwrap_or(-1)
}
fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

struct Tmp(std::path::PathBuf);
impl Tmp {
    fn new(tag: &str) -> Tmp {
        let p = std::env::temp_dir().join(
            format!(
                "fetchtree-adv-{tag}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            )
            .replace(['(', ')', ' '], ""),
        );
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }
    fn file(&self, name: &str, content: &str) -> String {
        let p = self.0.join(name);
        std::fs::write(&p, content).unwrap();
        p.to_string_lossy().to_string()
    }
    fn path(&self) -> String {
        self.0.to_string_lossy().to_string()
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn primary(args: &[&str]) -> String {
    let o = ft(args);
    assert_eq!(code(&o), 0, "{}", String::from_utf8_lossy(&o.stderr));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    v["primary"].as_str().unwrap().to_string()
}

#[test]
fn hostile_urls_do_not_panic_or_misroute() {
    for u in [
        "http://",
        "://",
        "https://[::1",
        "https://",
        "javascript:alert(1)",
        "https://x.com.evil.test/",
        "file:///etc/passwd",
        "https://xn--fsq.com/",
        &"https://a.".repeat(500),
    ] {
        let o = ft(&["decide", "--url", u]);
        assert_eq!(code(&o), 0, "{u}");
        let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
        assert_ne!(v["primary"], "tabstack", "{u}");
    }
    assert_eq!(
        primary(&["decide", "--url", "https://notplatform-a.com.example.net/"]),
        "browser_search_open"
    );
}

#[test]
fn subdomain_of_x_is_not_x_unless_listed() {
    // Source matches exact hosts only.
    assert_ne!(
        primary(&["decide", "--url", "https://api.x.com/a"]),
        "mirror_api_fxembed"
    );
    assert_eq!(
        primary(&["decide", "--url", "https://mobile.twitter.com/a"]),
        "mirror_api_fxembed"
    );
}

#[test]
fn huge_pages_and_numeric_edges() {
    assert_eq!(
        primary(&["decide", "--pages", "9223372036854775807"]),
        "firecrawl_local"
    );
    assert_eq!(primary(&["decide", "--pages", "0"]), "browser_search_open");
    assert_eq!(
        code(&ft(&["decide", "--pages", "99999999999999999999999"])),
        1
    );
    assert_eq!(code(&ft(&["decide", "--json", "{\"pages\": 1.5}"])), 1);
    assert_eq!(
        code(&ft(&["decide", "--json", "{\"has_api\": \"yes\"}"])),
        1
    );
    assert_eq!(code(&ft(&["decide", "--json", "[]"])), 1);
    assert_eq!(code(&ft(&["decide", "--needs", "x"])), 1);
    assert_eq!(code(&ft(&["decide", "--url"])), 1);
}

#[test]
fn captcha_always_stops_even_with_hostile_combinations() {
    for extra in [
        vec!["--own-account"],
        vec!["--write-action"],
        vec!["--need", "login_content"],
        vec!["--url", "https://x.com/a", "--has-api"],
        vec!["--need", "site_crawl", "--pages", "500"],
    ] {
        let mut a = vec!["decide", "--anti-bot", "captcha"];
        a.extend(extra);
        assert_eq!(primary(&a), "human_takeover_stop");
    }
}

#[test]
fn gate_missing_file_and_bad_dirs() {
    let t = Tmp::new("gate");
    assert_eq!(code(&ft(&["gate", "/nonexistent/taskbook.md"])), 1);
    assert_eq!(code(&ft(&["gate"])), 1);
    let tb = t.file("tb.md", "# 任务书 小红书\n## 站点配方\n无在册站点配方\n");
    assert_eq!(code(&ft(&["gate", &tb])), 2);
    // missing library: standalone CLI fails instead of fake green
    let o = ft(&["gate", &tb, "--recipes", "/nonexistent/recipes"]);
    assert_eq!(code(&o), 2);
    assert!(stdout(&o).contains("单源缺失"));
    let empty = Tmp::new("empty");
    assert_eq!(code(&ft(&["gate", &tb, "--recipes", &empty.path()])), 2);
}

#[test]
fn gate_bad_ledger_in_override_library_fails() {
    let lib = Tmp::new("badlib");
    lib.file("bad.md", "site: bad\n---\n只有说明\n");
    let tb = lib.file("tb.md", "# 无关任务\n");
    let o = ft(&["gate", &tb, "--recipes", &lib.path(), "--json"]);
    assert_eq!(code(&o), 2, "{}", stdout(&o));
}

#[test]
fn gate_cannot_be_satisfied_by_recipe_text_in_later_section_only() {
    let t = Tmp::new("later");
    let tb = t.file("tb.md", "# 任务书 B站\n## 站点配方\n略\n## 附录\nB站公开走yt-dlp/公开API限速，需登录走已登录浏览器，412降速换路不硬刷。\n");
    assert_eq!(code(&ft(&["gate", &tb])), 2);
    let ok = t.file("ok.md", "# 任务书 B站\n## 站点配方\n- B站公开走yt-dlp/公开API限速，需登录走已登录浏览器，412降速换路不硬刷。\n");
    assert_eq!(code(&ft(&["gate", &tb])), 2);
    assert_eq!(code(&ft(&["gate", &ok])), 0);
}

#[test]
fn gate_zero_width_and_fullwidth_tricks_do_not_pass_as_verbatim() {
    let t = Tmp::new("zw");
    let tb = t.file("tb.md", "# 任务书 YouTube\n## 站点配方\nYouTube公开走yt-dlp取字幕元数据，私密走已登录浏览器，bot判定换路不绕\u{200b}。改写\n");
    // zero-width space is not whitespace; the line lacks the exact text -> fail
    assert_eq!(code(&ft(&["gate", &tb])), 2);
}

#[test]
fn accept_rejects_malformed_and_unknown_fields() {
    let t = Tmp::new("acc");
    let bad = t.file("bad.json", "{nope");
    assert_eq!(code(&ft(&["accept", &bad])), 1);
    let unk = t.file("unk.json", "{\"body\": \"x\", \" surprise\": 1}");
    assert_eq!(code(&ft(&["accept", &unk])), 1);
    assert_eq!(code(&ft(&["accept", "/nonexistent.json"])), 1);
    let ok = t.file("ok.json", "{\"status\": 200, \"body\": \"hello world\"}");
    assert_eq!(code(&ft(&["accept", &ok])), 0);
    let empty = t.file("empty.json", "{\"status\": 200, \"body\": \"\\u200b\"}");
    // zero-width space is not whitespace: treated as content (documented limitation)
    let _ = ft(&["accept", &empty]);
}

#[test]
fn ledger_edges() {
    let t = Tmp::new("led");
    let p = t.file("a.json", "[]");
    let o = ft(&["ledger", &p]);
    assert_eq!(code(&o), 0);
    assert!(stdout(&o).contains("\"must_switch\": false"));
    let p = t.file("b.json", "[{\"method\":\"a\",\"ok\":false},{\"method\":\"a\",\"ok\":false},{\"method\":\"b\",\"ok\":false},{\"method\":\"b\",\"ok\":false},{\"method\":\"c\",\"ok\":false},{\"method\":\"c\",\"ok\":false},{\"method\":\"d\",\"ok\":false},{\"method\":\"d\",\"ok\":false},{\"method\":\"e\",\"ok\":false},{\"method\":\"e\",\"ok\":false}]");
    let o = ft(&["ledger", &p]);
    assert!(
        stdout(&o).contains("\"next_level\": \"human\""),
        "{}",
        stdout(&o)
    );
    let p = t.file("c.json", "{\"not\": \"array\"}");
    assert_eq!(code(&ft(&["ledger", &p])), 1);
}

#[test]
fn health_probe_timeout_and_core_marking() {
    let o = ft(&[
        "health",
        "--probe",
        "slow=sleep 5",
        "--timeout",
        "1",
        "--json",
    ]);
    assert_eq!(code(&o), 0, "{}", stdout(&o));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    let slow = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["tool"] == "slow")
        .unwrap()
        .clone();
    assert_eq!(slow["status"], "WARN");
    assert!(slow["detail"].as_str().unwrap().contains("超时"));
    let o = ft(&[
        "health",
        "--probe",
        "slow=sleep 5",
        "--timeout",
        "1",
        "--core",
        "slow",
    ]);
    assert_eq!(code(&o), 2);
    assert_eq!(code(&ft(&["health", "--probe", "broken"])), 1);
    assert_eq!(code(&ft(&["health", "--timeout", "abc"])), 1);
}

#[test]
fn health_detects_drift_between_platform_and_recipe_sources() {
    let r = Tmp::new("drift-r");
    r.file(
        "youtube.md",
        "site: youtube\naliases: YouTube,youtube.com\n---\n- 改过的随书行\n",
    );
    let o = ft(&["health", "--recipes", &r.path(), "--json"]);
    assert_eq!(code(&o), 2, "{}", stdout(&o));
    assert!(stdout(&o).contains("carry_line_drift"));
    let p = Tmp::new("drift-p");
    p.file("bad.toml", "site = \"x\"\n");
    assert_eq!(code(&ft(&["health", "--platforms", &p.path()])), 2);
}

#[test]
fn dashboard_escapes_html_from_override_libraries() {
    let r = Tmp::new("xss-r");
    r.file(
        "evil.md",
        "site: evil\naliases: <script>alert(1)</script>\n---\n- <img src=x onerror=alert(2)>\n",
    );
    let p = Tmp::new("xss-p");
    p.file("evil.toml", "site = \"evil\"\ndisplay_name = \"<script>alert(3)</script>\"\naliases = [\"<script>alert(1)</script>\"]\nstatus = \"unverified\"\nchannel_order = [\"<b>x</b>\"]\ncarry_lines = [\"<img src=x onerror=alert(2)>\"]\n");
    let out = Tmp::new("xss-o");
    let o = ft(&[
        "dashboard",
        "--out",
        &out.path(),
        "--recipes",
        &r.path(),
        "--platforms",
        &p.path(),
    ]);
    assert_eq!(
        code(&o),
        0,
        "{} {}",
        stdout(&o),
        String::from_utf8_lossy(&o.stderr)
    );
    let html =
        std::fs::read_to_string(std::path::Path::new(&out.path()).join("index.html")).unwrap();
    assert!(!html.contains("<script>alert"));
    assert!(!html.contains("<img src=x"));
    assert!(html.contains("&lt;script&gt;alert(3)"));
}

#[test]
fn dashboard_bad_output_path_errors() {
    let t = Tmp::new("file-out");
    let f = t.file("afile", "x");
    assert_eq!(code(&ft(&["dashboard", "--out", &f])), 1);
}

#[test]
fn recipes_commands_and_stdin_independence() {
    let o = ft(&["recipes", "match", "看看小红书的笔记"]);
    assert_eq!(code(&o), 0);
    assert!(stdout(&o).contains("小红书无专用通道"));
    let o = ft(&["recipes", "match", "nothing here"]);
    assert!(stdout(&o).contains("无站点配方命中"));
    assert_eq!(code(&ft(&["recipes", "show"])), 1);
    assert_eq!(code(&ft(&["recipes", "bogus"])), 1);
    assert_eq!(code(&ft(&["recipes", "list", "--dir", "/nonexistent"])), 2);
    let mut child = Command::new(env!("CARGO_BIN_EXE_fetchtree"))
        .arg("signals")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // signals does not read stdin and may exit before this write lands, which
    // surfaces as BrokenPipe; that is fine for this independence check.
    if let Err(e) = child.stdin.take().unwrap().write_all(b"ignored") {
        assert_eq!(e.kind(), std::io::ErrorKind::BrokenPipe, "{e}");
    }
    let o = child.wait_with_output().unwrap();
    assert_eq!(code(&o), 0);
    assert_eq!(code(&ft(&["channels"])), 0);
    assert_eq!(code(&ft(&["needs"])), 0);
    assert_eq!(code(&ft(&["self-test", "--json"])), 0);
}

#[test]
fn demo_outputs_are_consistent() {
    let t = Tmp::new("demo");
    assert_eq!(code(&ft(&["demo", "--out", &t.path()])), 0);
    let gate: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(std::path::Path::new(&t.path()).join("gate.json")).unwrap(),
    )
    .unwrap();
    assert!(gate["green"]["failures"].as_array().unwrap().is_empty());
    assert!(!gate["red_paraphrase"]["failures"]
        .as_array()
        .unwrap()
        .is_empty());
    let acc: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(std::path::Path::new(&t.path()).join("acceptance.json")).unwrap(),
    )
    .unwrap();
    let arr = acc.as_array().unwrap();
    assert_eq!(arr[0]["acceptance"]["accepted"], true);
    for a in &arr[1..] {
        assert_eq!(a["acceptance"]["accepted"], false, "{a}");
    }
}
