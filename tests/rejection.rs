use fetchtree::rejection::{judge_rejection, signals};

#[test]
fn table_has_13_signals_with_verified_next_and_forbidden() {
    let s = signals();
    assert_eq!(s.len(), 13);
    for sig in s {
        let j = judge_rejection(sig).unwrap();
        assert!(j.next.verified(), "{sig}");
        assert!(!j.forbidden.is_empty(), "{sig}");
        assert!(
            ["P0", "P1", "P2", "P3"].contains(&j.permission.as_str()),
            "{sig}"
        );
        assert!(!j.verdict.is_empty());
    }
}

#[test]
fn source_assertions() {
    assert_eq!(
        judge_rejection("captcha").unwrap().next.as_str(),
        "human_takeover_stop"
    );
    assert_eq!(
        judge_rejection("empty_shell").unwrap().next.as_str(),
        "firecrawl_keyless"
    );
    assert_eq!(judge_rejection("401").unwrap().permission, "P1");
}

#[test]
fn unknown_signal_is_an_error() {
    assert!(judge_rejection("418").is_err());
    assert!(judge_rejection("").is_err());
}
