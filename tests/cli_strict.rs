//! Regression tests for the fourth-audit CLI suggestions (FetchTree 0.1.0 @ df47095):
//! unknown options must not run a subcommand or write files, bare `help`/`-help`
//! are help requests, top-level help lists `needs`, and dot look-alikes in aliases.
use fetchtree::gate::check_taskbook;
use fetchtree::recipes::builtin_recipes;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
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

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "fetchtree-strict-{tag}-{}-{}",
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

/// Run the binary in `cwd`, killing it after 5 s (None if it had to be killed).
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

fn run(args: &[&str]) -> Run {
    let d = tmpdir("run");
    let o = run_in(&d, args);
    let files = entries(&d);
    let _ = std::fs::remove_dir_all(&d);
    match o {
        Some(o) => Run {
            code: o.status.code(),
            out: String::from_utf8_lossy(&o.stdout).to_string(),
            err: String::from_utf8_lossy(&o.stderr).to_string(),
            files,
        },
        None => Run {
            code: None,
            out: String::new(),
            err: "did not exit (server started?)".into(),
            files,
        },
    }
}

fn assert_usage_error(args: &[&str]) {
    let r = run(args);
    assert_eq!(
        r.code,
        Some(1),
        "{args:?}: expected usage error exit 1, got {:?}; stdout {:?}; stderr {:?}",
        r.code,
        r.out.chars().take(120).collect::<String>(),
        r.err
    );
    assert!(
        r.files.is_empty(),
        "{args:?} wrote into the cwd: {:?}",
        r.files
    );
    assert!(
        !r.out.contains("listening on"),
        "{args:?} started the server"
    );
}

fn assert_help(cmd: &str, args: &[&str]) {
    let r = run(args);
    assert_eq!(
        r.code,
        Some(0),
        "{args:?}: expected help exit 0, got {:?}; stderr {:?}",
        r.code,
        r.err
    );
    assert!(
        r.out.starts_with(&format!("fetchtree {cmd} -")) && r.out.contains("USAGE"),
        "{args:?}: expected help for {cmd}, got {:?}",
        r.out
    );
    assert!(
        r.files.is_empty(),
        "{args:?} wrote into the cwd: {:?}",
        r.files
    );
}

#[test]
fn demo_rejects_unknown_options_without_writing() {
    for a in ["--bogus", "-bogus", "--json", "--out-dir"] {
        assert_usage_error(&["demo", a]);
    }
    // Case variants of --help may be help or a usage error, never a silent run.
    for a in ["--HELP", "--Help"] {
        let r = run(&["demo", a]);
        assert!(
            r.code == Some(1) || (r.code == Some(0) && r.out.contains("USAGE")),
            "demo {a}: {:?} {:?}",
            r.code,
            r.out
        );
        assert!(r.files.is_empty(), "demo {a} wrote {:?}", r.files);
    }
}

#[test]
fn demo_rejects_unexpected_positional_arguments_without_writing() {
    assert_usage_error(&["demo", "extra"]);
    assert_usage_error(&["demo", "--out", "somewhere", "extra"]);
    let r = run(&["demo", "extra"]);
    assert!(!r.files.iter().any(|f| f == "somewhere"));
}

#[test]
fn demo_documented_options_still_work() {
    let r = run(&["demo"]);
    assert_eq!(r.code, Some(0));
    assert_eq!(r.files, vec!["fetchtree-demo".to_string()]);
    let r = run(&["demo", "--out", "custom"]);
    assert_eq!(r.code, Some(0));
    assert_eq!(r.files, vec!["custom".to_string()]);
    let r = run(&["demo", "--out=custom2"]);
    assert_eq!(r.code, Some(0));
    assert_eq!(r.files, vec!["custom2".to_string()]);
}

#[test]
fn bare_help_and_dash_help_print_subcommand_help_without_side_effects() {
    for cmd in SUBCOMMANDS {
        assert_help(cmd, &[cmd, "help"]);
        assert_help(cmd, &[cmd, "-help"]);
    }
    assert_help("serve", &["serve", "--port", "0", "help"]);
    assert_help("dashboard", &["dashboard", "--out", "elsewhere", "-help"]);
    assert_help("demo", &["demo", "help", "--out", "elsewhere"]);
}

#[test]
fn help_case_variants_are_help_or_rejected_never_a_silent_run() {
    for cmd in SUBCOMMANDS {
        for v in [
            "--HELP", "--Help", "--hELP", "-HELP", "-Help", "HELP", "Help",
        ] {
            let args = [cmd, v];
            let r = run(&args);
            let is_help = r.code == Some(0)
                && r.out.starts_with(&format!("fetchtree {cmd} -"))
                && r.out.contains("USAGE");
            let rejected = r.code == Some(1);
            assert!(
                is_help || rejected,
                "{args:?}: silent run, exit {:?}, stdout {:?}",
                r.code,
                r.out.chars().take(100).collect::<String>()
            );
            assert!(r.files.is_empty(), "{args:?} wrote {:?}", r.files);
            assert!(!r.out.contains("listening on"), "{args:?} started server");
        }
    }
}

#[test]
fn every_subcommand_rejects_unknown_options_without_side_effects() {
    for cmd in SUBCOMMANDS {
        for v in ["--bogus", "--json-bogus"] {
            assert_usage_error(&[cmd, v]);
        }
    }
    // Unknown options next to otherwise valid arguments.
    assert_usage_error(&["demo", "--out", "x", "--bogus"]);
    assert_usage_error(&["dashboard", "--bogus", "--out", "x"]);
    assert_usage_error(&["serve", "--port", "0", "--bogus"]);
    assert_usage_error(&["health", "--bogus"]);
}

#[test]
fn commands_without_positionals_reject_unexpected_arguments() {
    for cmd in [
        "signals",
        "channels",
        "needs",
        "self-test",
        "health",
        "dashboard",
        "serve",
        "decide",
    ] {
        assert_usage_error(&[cmd, "extra"]);
        assert_usage_error(&[cmd, "-bogus"]);
    }
}

#[test]
fn documented_invocations_keep_working() {
    for args in [
        vec!["decide", "--need", "search"],
        vec!["decide", "--pages", "-1"],
        vec!["signal", "429"],
        vec!["signals"],
        vec!["channels"],
        vec!["needs"],
        vec!["recipes", "list"],
        vec!["recipes", "--json"],
        vec!["recipes", "show", "x"],
        vec!["self-test"],
        vec!["self-test", "--json"],
        vec!["health"],
        vec!["health", "--json"],
        vec![
            "accept",
            "--json",
            "docs/demo-output/inputs/result-complete.json",
        ],
        vec!["ledger", "--json", "missing-ledger.json"],
    ] {
        let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let o = run_in(&d, &args).expect("hung");
        let code = o.status.code();
        if args[0] == "decide" && args.contains(&"-1") {
            assert_eq!(code, Some(1), "{args:?}");
        } else if args[0] == "ledger" {
            // Missing file is an IO error (1), not an unknown-option error.
            assert_eq!(code, Some(1), "{args:?}");
            assert!(
                !String::from_utf8_lossy(&o.stderr).contains("未知选项"),
                "{args:?}: --json must stay accepted for ledger"
            );
        } else {
            assert_eq!(
                code,
                Some(0),
                "{args:?}: {}",
                String::from_utf8_lossy(&o.stderr)
            );
        }
    }
    let r = run(&["dashboard", "--out", "dash"]);
    assert_eq!(r.code, Some(0));
    assert_eq!(r.files, vec!["dash".to_string()]);
}

#[test]
fn top_level_help_lists_needs() {
    for a in ["--help", "-h", "help"] {
        let r = run(&[a]);
        assert_eq!(r.code, Some(0));
        assert!(
            r.out.lines().any(|l| l.trim_start().starts_with("needs ")),
            "top-level {a} does not list needs:\n{}",
            r.out
        );
    }
    let r = run(&[]);
    assert!(r.out.lines().any(|l| l.trim_start().starts_with("needs ")));
}

#[test]
fn gate_treats_dot_lookalikes_as_dot_in_aliases() {
    let lib = builtin_recipes();
    for dot in ['\u{2024}', '\u{2027}', '\u{22C5}', '\u{00B7}', '\u{FE52}'] {
        for site in ["X", "bilibili", "twitter"] {
            let tb = format!("# 任务书\n## 目标\n抓取 {site}{dot}com 上的内容\n");
            assert!(
                !check_taskbook(&tb, &lib).is_empty(),
                "U+{:04X}: {tb}",
                dot as u32
            );
        }
    }
    let f = std::env::temp_dir().join(format!("fetchtree-dotlook-{}.md", std::process::id()));
    std::fs::write(&f, "# 任务书\n## 目标\n抓取 X\u{2024}com 上的公开帖子\n").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fetchtree"))
        .arg("gate")
        .arg(&f)
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&f);
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn gate_dot_lookalikes_do_not_flag_unrelated_text() {
    let lib = builtin_recipes();
    for tb in [
        "# 任务书\n## 目标\n阅读一篇文章\u{00B7}摘要\n",
        "# 任务书\n## 目标\ncompute a \u{22C5} b for the matrix\n",
    ] {
        assert!(check_taskbook(tb, &lib).is_empty(), "{tb}");
    }
}
