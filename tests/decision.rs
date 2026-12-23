//! Decision tree: source self-test cases + invariants (written before implementation).
use fetchtree::decision::{decide, Channel, DecisionRequest};
use serde_json::json;

fn d(v: serde_json::Value) -> fetchtree::decision::Decision {
    let req: DecisionRequest = serde_json::from_value(v).expect("request parses");
    decide(&req).expect("decision ok")
}

#[test]
fn source_self_test_cases_reproduce_primary_channel() {
    let cases: Vec<(serde_json::Value, &str, &str)> = vec![
        (
            json!({"url": "https://x.com/a/status/1", "need": "single_page"}),
            "mirror_api_fxembed",
            "X public post via mirror",
        ),
        (
            json!({"url": "https://x.com/i/likes", "need": "own_account"}),
            "live_browser",
            "own X likes via logged-in browser",
        ),
        (
            json!({"need": "own_account"}),
            "live_browser",
            "own account data is not scraped",
        ),
        (
            json!({"need": "single_page", "write_action": true}),
            "live_browser",
            "write action is not scraped",
        ),
        (
            json!({"need": "single_page", "anti_bot": "captcha"}),
            "human_takeover_stop",
            "captcha stops",
        ),
        (
            json!({"url": "https://www.platform-a.com/video/1", "need": "media", "anti_bot": "popup_closeable"}),
            "live_browser",
            "platform-a closeable popup",
        ),
        (
            json!({"need": "structured", "has_api": true, "api_covers": true}),
            "official_api_connector",
            "API first",
        ),
        (
            json!({"need": "structured", "has_api": true, "api_covers": false}),
            "firecrawl_local",
            "API not covering is not forced",
        ),
        (
            json!({"need": "live_state"}),
            "live_browser",
            "live state needs live source",
        ),
        (
            json!({"need": "search"}),
            "browser_search_open",
            "discovery searches first",
        ),
        (
            json!({"need": "site_crawl", "pages": 200}),
            "firecrawl_local",
            "site crawl local",
        ),
        (
            json!({"need": "single_page", "pages": 50}),
            "firecrawl_local",
            "many pages escalate to site crawl",
        ),
        (
            json!({"need": "interactive"}),
            "live_browser",
            "interactive via browser",
        ),
        (
            json!({"need": "single_page", "requires_js": true}),
            "moli",
            "JS single page via headless renderer",
        ),
        (
            json!({"need": "single_page"}),
            "browser_search_open",
            "static single page",
        ),
        (
            json!({"need": "structured"}),
            "firecrawl_local",
            "structured extraction local",
        ),
    ];
    assert_eq!(cases.len(), 16);
    for (req, want, name) in cases {
        let out = d(req);
        assert_eq!(out.primary.as_str(), want, "{name}");
        assert!(
            !out.fallbacks.contains(&out.primary),
            "{name}: primary in fallbacks"
        );
        assert!(out.stop_conditions.len() >= 4, "{name}: stop conditions");
    }
}

#[test]
fn unverified_channel_never_primary_and_tabstack_is_unverified() {
    assert!(!Channel::Tabstack.verified());
    for c in Channel::ALL {
        if c != Channel::Tabstack {
            assert!(c.verified(), "{c:?}");
        }
    }
}

#[test]
fn captcha_beats_everything_including_api_and_own_account() {
    let out = d(json!({"need": "own_account", "anti_bot": "captcha", "has_api": true}));
    assert_eq!(out.primary, Channel::HumanTakeoverStop);
    assert!(out.forbidden.iter().any(|f| f.contains("打码")));
}

#[test]
fn x_hosts_all_route_to_mirror_for_public_content() {
    for u in [
        "https://x.com/a",
        "https://twitter.com/a",
        "https://www.x.com/a",
        "https://mobile.twitter.com/a",
        "HTTPS://X.COM/a",
    ] {
        assert_eq!(
            d(json!({"url": u})).primary,
            Channel::MirrorApiFxembed,
            "{u}"
        );
    }
    // look-alike hosts must not be treated as X
    assert_ne!(
        d(json!({"url": "https://x.com.example.org/a"})).primary,
        Channel::MirrorApiFxembed
    );
    assert_ne!(
        d(json!({"url": "https://notx.com/a"})).primary,
        Channel::MirrorApiFxembed
    );
}

#[test]
fn own_x_account_forbids_official_api_quota_spend() {
    let out = d(json!({"url": "https://twitter.com/me/likes", "own_account": true}));
    assert_eq!(out.primary, Channel::LiveBrowser);
    assert!(out.forbidden.iter().any(|f| f.contains("官方 API")));
}

#[test]
fn platform_a_popup_attaches_recipe_and_stop_condition() {
    let out = d(json!({"url": "https://www.platform-a.com/v/1", "need": "single_page"}));
    assert!(out.recipes.iter().any(|r| r.contains("platform-a")));
    assert!(out.stop_conditions.iter().any(|s| s.contains("关不掉")));
}

#[test]
fn api_covers_defaults_to_has_api_when_absent() {
    let out = d(json!({"need": "structured", "has_api": true}));
    assert_eq!(out.primary, Channel::OfficialApiConnector);
}

#[test]
fn pages_boundary_20_is_not_site_crawl_21_is() {
    assert_eq!(
        d(json!({"need": "single_page", "pages": 20})).primary,
        Channel::BrowserSearchOpen
    );
    assert_eq!(
        d(json!({"need": "single_page", "pages": 21})).primary,
        Channel::FirecrawlLocal
    );
}

#[test]
fn invalid_inputs_are_rejected() {
    for bad in [
        json!({"need": "teleport"}),
        json!({"anti_bot": "magic"}),
        json!({"pages": -3}),
        json!({"pages": "many"}),
    ] {
        let req: Result<DecisionRequest, _> = serde_json::from_value(bad.clone());
        let failed = match req {
            Err(_) => true,
            Ok(r) => decide(&r).is_err(),
        };
        assert!(failed, "{bad}");
    }
}

#[test]
fn platform_is_reported_from_host_without_changing_route() {
    let out = d(json!({"url": "https://www.bilibili.com/video/BV1xx"}));
    assert_eq!(out.platform.as_deref(), Some("bilibili"));
    assert_eq!(out.primary, Channel::BrowserSearchOpen);
}

#[test]
fn requires_login_is_accepted_and_preserved_as_source_quirk() {
    let out = d(json!({"requires_login": true}));
    assert_eq!(out.primary, Channel::BrowserSearchOpen);
}

#[test]
fn fallbacks_have_no_duplicates_and_are_verified() {
    for need in [
        "single_page",
        "site_crawl",
        "search",
        "structured",
        "interactive",
        "login_content",
        "own_account",
        "media",
        "live_state",
    ] {
        for js in [false, true] {
            let out = d(json!({"need": need, "requires_js": js}));
            let mut f = out.fallbacks.clone();
            f.sort();
            f.dedup();
            assert_eq!(f.len(), out.fallbacks.len(), "{need}");
            for c in out.fallbacks.iter().chain(std::iter::once(&out.primary)) {
                assert!(c.verified() || *c == Channel::HumanTakeoverStop, "{c:?}");
            }
        }
    }
}
