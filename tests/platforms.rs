use fetchtree::platforms::{builtin_platforms, drift_check};
use fetchtree::recipes::builtin_recipes;

#[test]
fn seven_platforms_parse_and_have_status_and_carry_lines() {
    let p = builtin_platforms().unwrap();
    assert_eq!(p.len(), 7);
    for x in &p {
        assert!(
            ["verified", "present_unverified", "unverified"].contains(&x.status.as_str()),
            "{}",
            x.site
        );
        assert!(!x.carry_lines.is_empty(), "{}", x.site);
        assert!(!x.channel_order.is_empty(), "{}", x.site);
    }
}

#[test]
fn carry_lines_match_single_source_recipe_files() {
    let d = drift_check(&builtin_platforms().unwrap(), &builtin_recipes());
    assert!(d.is_empty(), "{d:?}");
}

#[test]
fn statuses_follow_source_evidence() {
    let p = builtin_platforms().unwrap();
    let st = |s: &str| p.iter().find(|x| x.site == s).unwrap().status.clone();
    assert_eq!(st("platform-a"), "present_unverified");
    assert_eq!(st("xiaohongshu"), "unverified");
    assert_eq!(st("youtube"), "verified");
}
