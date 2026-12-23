//! Regression tests for the fifth-audit findings (FetchTree 0.1.0 @ f88a699):
//! a file or option value named `help` must not be read as a help request;
//! U+00B7 false reject; empty `--out=`; extra `recipes` positionals; `--`.
use fetchtree::gate::check_taskbook;
use fetchtree::recipes::builtin_recipes;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn tmpdir() -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "fetchtree-helppos-{}-{}",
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

fn run_in(cwd: &PathBuf, args: &[&str]) -> Option<Output> {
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
        if start.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

struct Run {
    code: Option<i32>,
    out: String,
    err: String,
    files: Vec<String>,
}

/// Run in a fresh directory that contains a failing task book named `help`/`HELP`
/// and a result file named `help`.
fn run(args: &[&str]) -> Run {
    let d = tmpdir();
    let failing_tb = "# 任务书\n## 目标\n抓取 x.com 上的公开帖子\n";
    std::fs::write(d.join("help"), failing_tb).unwrap();
    std::fs::write(d.join("HELP"), failing_tb).unwrap();
    let o = run_in(&d, args);
    let files: Vec<String> = entries(&d)
        .into_iter()
        .filter(|f| f != "help" && f != "HELP")
        .collect();
    let _ = std::fs::remove_dir_all(&d);
    let o = o.expect("command did not exit");
    Run {
        code: o.status.code(),
        out: String::from_utf8_lossy(&o.stdout).to_string(),
        err: String::from_utf8_lossy(&o.stderr).to_string(),
        files,
    }
}

fn run_without_help_files(args: &[&str]) -> Run {
    let d = tmpdir();
    let o = run_in(&d, args).expect("command did not exit");
    let files = entries(&d);
    let _ = std::fs::remove_dir_all(&d);
    Run {
        code: o.status.code(),
        out: String::from_utf8_lossy(&o.stdout).to_string(),
        err: String::from_utf8_lossy(&o.stderr).to_string(),
        files,
    }
}

fn is_help_output(cmd: &str, r: &Run) -> bool {
    r.out.starts_with(&format!("fetchtree {cmd} -")) && r.out.contains("USAGE")
}

#[test]
fn gate_file_named_help_is_checked_not_treated_as_help() {
    for name in ["help", "HELP"] {
        let r = run(&["gate", name]);
        assert!(
            !is_help_output("gate", &r),
            "gate {name} printed help instead of checking the file"
        );
        assert_eq!(r.code, Some(2), "gate {name}: {} {}", r.out, r.err);
    }
    let r = run(&["gate", "./help"]);
    assert_eq!(r.code, Some(2));
}

#[test]
fn accept_file_named_help_is_read_not_treated_as_help() {
    let d = tmpdir();
    std::fs::write(d.join("help"), "{\"status\": 200, \"body\": \"\"}").unwrap();
    let o = run_in(&d, &["accept", "help"]).expect("hung");
    let _ = std::fs::remove_dir_all(&d);
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(!out.contains("USAGE"), "accept help printed help: {out}");
    assert_eq!(o.status.code(), Some(2), "{out}");
}

#[test]
fn ledger_file_named_help_is_read_not_treated_as_help() {
    let d = tmpdir();
    std::fs::write(d.join("help"), "[]").unwrap();
    let o = run_in(&d, &["ledger", "help"]).expect("hung");
    let _ = std::fs::remove_dir_all(&d);
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(!out.contains("USAGE"), "ledger help printed help: {out}");
    assert_eq!(o.status.code(), Some(0), "{out}");
}

#[test]
fn option_value_named_help_is_a_value() {
    let r = run(&["decide", "--need", "help"]);
    assert!(
        !is_help_output("decide", &r),
        "decide --need help printed help"
    );
    assert_eq!(r.code, Some(1), "{} {}", r.out, r.err);

    let r = run_without_help_files(&["demo", "--out", "help"]);
    assert!(!is_help_output("demo", &r), "demo --out help printed help");
    assert_eq!(r.code, Some(0), "{}", r.err);
    assert_eq!(r.files, vec!["help".to_string()]);

    let r = run_without_help_files(&["dashboard", "--out", "help"]);
    assert!(
        !is_help_output("dashboard", &r),
        "dashboard --out help printed help"
    );
    assert_eq!(r.code, Some(0), "{}", r.err);
    assert_eq!(r.files, vec!["help".to_string()]);

    let r = run_without_help_files(&["demo", "--out=help"]);
    assert_eq!(r.code, Some(0));
    assert_eq!(r.files, vec!["help".to_string()]);
}

#[test]
fn bare_help_stays_a_help_request_where_no_positional_is_taken() {
    for cmd in [
        "decide",
        "signals",
        "channels",
        "needs",
        "health",
        "dashboard",
        "serve",
        "demo",
        "self-test",
    ] {
        for h in ["help", "-help", "HELP"] {
            let r = run(&[cmd, h]);
            assert_eq!(r.code, Some(0), "{cmd} {h}");
            assert!(is_help_output(cmd, &r), "{cmd} {h}: {}", r.out);
            assert!(r.files.is_empty(), "{cmd} {h} wrote {:?}", r.files);
        }
    }
    // Commands that take a positional: a bare `help` after the positional is not a file.
    let r = run(&["gate", "help", "help"]);
    assert_eq!(
        r.code,
        Some(1),
        "extra positional help: {} {}",
        r.out,
        r.err
    );
}

#[test]
fn dashed_help_spellings_remain_help_everywhere() {
    for args in [
        vec!["gate", "help", "--help"],
        vec!["gate", "--HELP", "help"],
        vec!["decide", "--need", "search", "-h"],
        vec!["demo", "--out", "x", "--Help"],
    ] {
        let r = run(&args);
        assert_eq!(r.code, Some(0), "{args:?}");
        assert!(is_help_output(args[0], &r), "{args:?}: {}", r.out);
        assert!(r.files.is_empty(), "{args:?} wrote {:?}", r.files);
    }
}

#[test]
fn middle_dot_in_longer_word_is_not_a_site_dot() {
    let lib = builtin_recipes();
    let tb = "# 任务书\n## 目标\n统计 X\u{00B7}comScore 的交叉数据\n";
    assert!(check_taskbook(tb, &lib).is_empty(), "{tb}");
    let f = std::env::temp_dir().join(format!("fetchtree-comscore-{}.md", std::process::id()));
    std::fs::write(&f, tb).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fetchtree"))
        .arg("gate")
        .arg(&f)
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&f);
    assert_eq!(o.status.code(), Some(0));
    // X·com itself is still caught.
    let tb = "# 任务书\n## 目标\n抓取 X\u{00B7}com 上的公开帖子\n";
    assert!(!check_taskbook(tb, &lib).is_empty(), "{tb}");
    let tb = "# 任务书\n## 目标\n打开 bilibili\u{00B7}com/video\n";
    assert!(!check_taskbook(tb, &lib).is_empty(), "{tb}");
}

#[test]
fn empty_out_value_is_rejected_without_writing() {
    for cmd in ["demo", "dashboard"] {
        for args in [vec![cmd, "--out="], vec![cmd, "--out", ""]] {
            let r = run(&args);
            assert_eq!(r.code, Some(1), "{args:?}: {} {}", r.out, r.err);
            assert!(r.files.is_empty(), "{args:?} wrote {:?}", r.files);
        }
    }
}

#[test]
fn recipes_rejects_extra_positional_arguments() {
    for args in [
        vec!["recipes", "list", "extra"],
        vec!["recipes", "show", "x", "extra"],
        vec!["recipes", "match", "x.com", "extra"],
    ] {
        let r = run(&args);
        assert_eq!(r.code, Some(1), "{args:?}: {} {}", r.out, r.err);
    }
    for args in [
        vec!["recipes"],
        vec!["recipes", "list"],
        vec!["recipes", "show", "x"],
        vec!["recipes", "match", "x.com"],
    ] {
        let r = run(&args);
        assert_eq!(r.code, Some(0), "{args:?}: {}", r.err);
    }
}

#[test]
fn double_dash_ends_option_parsing() {
    let r = run(&["demo", "--"]);
    assert_eq!(r.code, Some(0), "{} {}", r.out, r.err);
    assert_eq!(r.files, vec!["fetchtree-demo".to_string()]);
    let r = run(&["gate", "--", "help"]);
    assert!(!is_help_output("gate", &r), "gate -- help printed help");
    assert_eq!(r.code, Some(2), "{} {}", r.out, r.err);
    let r = run(&["decide", "--", "extra"]);
    assert_eq!(r.code, Some(1), "positional after -- is still unexpected");
}
