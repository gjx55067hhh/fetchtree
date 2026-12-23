use std::process::{Command, Output};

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

#[test]
fn version_and_help() {
    let o = ft(&["--version"]);
    assert_eq!(code(&o), 0);
    assert!(stdout(&o).contains("fetchtree 0.1.0"));
    let o = ft(&["--help"]);
    assert_eq!(code(&o), 0);
    for c in [
        "decide",
        "signal",
        "recipes",
        "gate",
        "accept",
        "health",
        "dashboard",
        "self-test",
        "demo",
    ] {
        assert!(stdout(&o).contains(c), "help lists {c}");
    }
    assert_eq!(code(&ft(&["no-such-command"])), 1);
}

#[test]
fn decide_json_and_flags() {
    let o = ft(&[
        "decide",
        "--url",
        "https://x.com/a/status/1",
        "--need",
        "single_page",
    ]);
    assert_eq!(code(&o), 0);
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["primary"], "mirror_api_fxembed");

    let o = ft(&[
        "decide",
        "--need",
        "structured",
        "--has-api",
        "--json",
        "{\"api_covers\": false}",
    ]);
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["primary"], "firecrawl_local");

    let o = ft(&["decide", "--need", "structured", "--has-api"]);
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["primary"], "official_api_connector");
}

#[test]
fn decide_invalid_input_exits_1() {
    assert_eq!(code(&ft(&["decide", "--need", "teleport"])), 1);
    assert_eq!(code(&ft(&["decide", "--pages", "-1"])), 1);
    assert_eq!(code(&ft(&["decide", "--json", "{not json"])), 1);
    assert_eq!(
        code(&ft(&["decide", "--json", "{\"unknown_field\": 1}"])),
        1
    );
}

#[test]
fn signal_and_unknown_signal() {
    let o = ft(&["signal", "captcha"]);
    assert_eq!(code(&o), 0);
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["next"], "human_takeover_stop");
    assert_eq!(code(&ft(&["signal", "418"])), 1);
}

#[test]
fn self_test_passes() {
    let o = ft(&["self-test"]);
    assert_eq!(code(&o), 0, "{}", stdout(&o));
    assert!(stdout(&o).contains("16/16"));
}

#[test]
fn recipes_list_show_match() {
    let o = ft(&["recipes", "list", "--json"]);
    assert_eq!(code(&o), 0);
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 7);
    assert_eq!(code(&ft(&["recipes", "show", "youtube"])), 0);
    assert_eq!(code(&ft(&["recipes", "show", "nope"])), 1);
    let o = ft(&[
        "recipes",
        "match",
        "https://www.bilibili.com/video/BV1",
        "--json",
    ]);
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v[0]["site"], "bilibili");
}

#[test]
fn dashboard_and_demo_generate_offline_files() {
    let dir = std::env::temp_dir().join(format!("fetchtree-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let o = ft(&["dashboard", "--out", dir.to_str().unwrap()]);
    assert_eq!(code(&o), 0, "{}", stdout(&o));
    let html = std::fs::read_to_string(dir.join("index.html")).unwrap();
    assert!(html.contains("FetchTree"));
    assert!(
        !html.contains("http://") && !html.contains("https://cdn") && !html.contains("<script src")
    );
    assert!(dir.join("health.json").exists());
    let d2 = dir.join("demo");
    let o = ft(&["demo", "--out", d2.to_str().unwrap()]);
    assert_eq!(code(&o), 0, "{}", stdout(&o));
    assert!(d2.join("dashboard").join("index.html").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn health_json_and_exit_codes() {
    let o = ft(&["health", "--json"]);
    assert_eq!(code(&o), 0);
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["counts"]["FAIL"], 0);
    let o = ft(&["health", "--recipes", "/nonexistent/fetchtree-recipes"]);
    assert_eq!(code(&o), 2);
}
