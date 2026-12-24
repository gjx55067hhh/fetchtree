//! Regression tests for the third audit (FetchTree 0.1.0 @ 19b4269): subcommand
//! --help / -h handling, the Cyrillic "т" homoglyph and the halfwidth ideographic stop.
use fetchtree::acceptance::{accept, FetchResult};
use fetchtree::gate::check_taskbook;
use fetchtree::recipes::builtin_recipes;
use serde_json::json;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SUBCOMMANDS: &[&str] = &[
    "decide",
    "signal",
    "signals",
    "channels",
    "recipes",
    "gate",
    "accept",
    "ledger",
    "health",
    "dashboard",
    "serve",
    "demo",
    "self-test",
    "needs",
];

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "fetchtree-help-{tag}-{}-{}-{}",
        TMP_SEQ.fetch_add(1, Ordering::Relaxed),
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn entries(d: &PathBuf) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    v.sort();
    v
}

/// Run the binary in `cwd`, killing it after `limit` (returns None if killed).
fn run_in(cwd: &PathBuf, args: &[&str], limit: Duration) -> Option<Output> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fetchtree"))
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    loop {
        if child.try_wait().unwrap().is_some() {
            return Some(child.wait_with_output().unwrap());
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn check_help(cmd: &str, args: &[&str]) {
    let d = tmpdir(cmd);
    let o = run_in(&d, args, Duration::from_secs(5));
    let left = entries(&d);
    let _ = std::fs::remove_dir_all(&d);
    let Some(o) = o else {
        panic!("{args:?} did not exit within 5 s (server started or hung)");
    };
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{args:?}: exit {:?}, stdout {out:?}, stderr {:?}",
        o.status.code(),
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        out.contains("USAGE") && out.contains(&format!("fetchtree {cmd}")),
        "{args:?}: expected help for `{cmd}`, got {out:?}"
    );
    assert!(
        !out.contains("listening on"),
        "{args:?} started the server: {out:?}"
    );
    assert!(left.is_empty(), "{args:?} wrote into the cwd: {left:?}");
}

#[test]
fn every_subcommand_long_help_prints_help_and_has_no_side_effects() {
    for cmd in SUBCOMMANDS {
        check_help(cmd, &[cmd, "--help"]);
    }
}

#[test]
fn every_subcommand_short_help_prints_help_and_has_no_side_effects() {
    for cmd in SUBCOMMANDS {
        check_help(cmd, &[cmd, "-h"]);
    }
}

#[test]
fn help_after_other_flags_or_arguments_still_prints_help() {
    for (cmd, args) in [
        ("demo", vec!["demo", "--out", "elsewhere", "--help"]),
        ("demo", vec!["demo", "-h", "--out", "elsewhere"]),
        ("dashboard", vec!["dashboard", "--out", "elsewhere", "-h"]),
        (
            "serve",
            vec!["serve", "--port", "0", "--bind", "127.0.0.1", "--help"],
        ),
        ("serve", vec!["serve", "--port=0", "-h"]),
        ("decide", vec!["decide", "--need", "search", "--help"]),
        ("decide", vec!["decide", "--url", "https://x.com/a", "-h"]),
        ("gate", vec!["gate", "missing-taskbook.md", "--help"]),
        ("accept", vec!["accept", "--help", "missing.json"]),
        ("health", vec!["health", "--json", "-h"]),
        ("recipes", vec!["recipes", "list", "--help"]),
        ("ledger", vec!["ledger", "missing.json", "--help"]),
        ("signal", vec!["signal", "429", "-h"]),
        ("self-test", vec!["self-test", "--json", "--help"]),
    ] {
        check_help(cmd, &args);
    }
}

#[test]
fn serve_help_exits_promptly_without_binding() {
    let d = tmpdir("serve");
    let start = Instant::now();
    let o = run_in(&d, &["serve", "--help"], Duration::from_secs(5));
    let elapsed = start.elapsed();
    let _ = std::fs::remove_dir_all(&d);
    let o = o.expect("serve --help kept running");
    assert_eq!(o.status.code(), Some(0));
    assert!(elapsed < Duration::from_secs(3), "took {elapsed:?}");
}

#[test]
fn top_level_help_still_works() {
    let d = tmpdir("top");
    for args in [vec!["--help"], vec!["-h"], vec!["help"], vec![]] {
        let o = run_in(&d, &args, Duration::from_secs(5)).expect("top-level help hung");
        let out = String::from_utf8_lossy(&o.stdout);
        assert_eq!(o.status.code(), Some(0), "{args:?}");
        assert!(
            out.contains("COMMANDS:") && out.contains("serve"),
            "{args:?}: {out}"
        );
    }
    assert!(entries(&d).is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn subcommand_help_texts_are_distinct_and_english() {
    let d = tmpdir("distinct");
    let mut seen = std::collections::BTreeSet::new();
    for cmd in SUBCOMMANDS {
        let o = run_in(&d, &[cmd, "--help"], Duration::from_secs(5)).expect("hung");
        let out = String::from_utf8_lossy(&o.stdout).to_string();
        assert!(
            out.lines().next().unwrap_or("").starts_with("fetchtree "),
            "{cmd}: {out}"
        );
        seen.insert(out);
    }
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(
        seen.len(),
        SUBCOMMANDS.len(),
        "each subcommand needs its own help text"
    );
}

// ---------- Cyrillic "т" homoglyph ----------
#[test]
fn cyrillic_te_homoglyph_captcha_is_rejected() {
    for body in [
        "\u{0441}\u{0430}\u{0440}\u{0442}\u{0441}\u{04BB}\u{0430}", // сартсһа
        "please complete the \u{0441}ap\u{0442}cha",
        "\u{0441}aptcha",
    ] {
        let r: FetchResult = serde_json::from_value(json!({"status": 200, "body": body})).unwrap();
        let a = accept(&r);
        assert!(
            !a.accepted && a.failures.iter().any(|f| f.class == "captcha"),
            "{body:?}: {a:?}"
        );
    }
    let f = std::env::temp_dir().join(format!("fetchtree-homoglyph-{}.json", std::process::id()));
    let body = "\u{0441}\u{0430}\u{0440}\u{0442}\u{0441}\u{04BB}\u{0430}";
    std::fs::write(&f, json!({"status": 200, "body": body}).to_string()).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fetchtree"))
        .arg("accept")
        .arg(&f)
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&f);
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn ordinary_cyrillic_text_is_still_accepted() {
    for body in [
        "Москва: прогноз погоды на завтра, температура +3 градуса.",
        "Статья о тестировании и качестве текста.",
    ] {
        let r: FetchResult = serde_json::from_value(json!({"status": 200, "body": body})).unwrap();
        assert!(accept(&r).accepted, "{body}");
    }
}

// ---------- halfwidth ideographic full stop in site aliases ----------
#[test]
fn gate_treats_halfwidth_ideographic_stop_as_dot() {
    let lib = builtin_recipes();
    for tb in [
        "# 任务书\n## 目标\n抓取 X\u{FF61}com 上的公开帖子\n",
        "# 任务书\n## 目标\n打开 bilibili\u{FF61}com 视频\n",
        "# 任务书\n## 目标\nvisit twitter\u{FF61}COM\n",
    ] {
        assert!(!check_taskbook(tb, &lib).is_empty(), "{tb}");
    }
    let f = std::env::temp_dir().join(format!("fetchtree-halfwidth-{}.md", std::process::id()));
    std::fs::write(&f, "# 任务书\n## 目标\n抓取 X\u{FF61}com 上的公开帖子\n").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fetchtree"))
        .arg("gate")
        .arg(&f)
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&f);
    assert_eq!(o.status.code(), Some(2));
}
