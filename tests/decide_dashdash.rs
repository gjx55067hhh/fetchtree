//! Regression tests for the sixth review (FetchTree 0.1.0 @ 5c9f727):
//! `decide` must treat a lone `--` as an unknown option (exit 1), as on f88a699.
use std::process::Command;

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fetchtree"))
        .args(args)
        .output()
        .unwrap();
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).to_string(),
        String::from_utf8_lossy(&o.stderr).to_string(),
    )
}

#[test]
fn decide_lone_double_dash_is_unknown_option_exit_1() {
    for args in [
        vec!["decide", "--"],
        vec!["decide", "--need", "search", "--"],
        vec!["decide", "--", "--need", "search"],
        vec!["decide", "--url", "https://x.com/a", "--"],
    ] {
        let (code, out, err) = run(&args);
        assert_eq!(code, Some(1), "{args:?}: stdout {out:?} stderr {err:?}");
        assert!(out.trim().is_empty(), "{args:?} printed a decision: {out}");
        assert!(err.contains("--"), "{args:?}: {err}");
    }
}

#[test]
fn decide_double_dash_before_extra_argument_still_exit_1() {
    let (code, _, _) = run(&["decide", "--", "extra"]);
    assert_eq!(code, Some(1));
}

#[test]
fn other_commands_still_accept_double_dash_as_end_of_options() {
    let (code, out, err) = run(&["signals", "--"]);
    assert_eq!(code, Some(0), "{out} {err}");
    let (code, _, _) = run(&["health", "--"]);
    assert_eq!(code, Some(0));
}

#[test]
fn docs_explain_gate_help_missing_file_case() {
    for doc in ["README.md", "README.zh-CN.md", "FINAL_RELEASE_SPEC.md"] {
        let s = std::fs::read_to_string(concat_repo(doc)).unwrap();
        assert!(
            s.contains("gate ./help") && s.contains("gate -- help"),
            "{doc} does not explain the missing-file case for gate help"
        );
    }
}

fn concat_repo(doc: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(doc)
}
