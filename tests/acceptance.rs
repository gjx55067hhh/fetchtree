use fetchtree::acceptance::{accept, FetchResult};
use fetchtree::ledger::{evaluate_ledger, Attempt};
use serde_json::json;

fn r(v: serde_json::Value) -> FetchResult {
    serde_json::from_value(v).unwrap()
}

#[test]
fn complete_200_is_accepted() {
    let a = accept(&r(
        json!({"status": 200, "body": "Title: Widget. Price USD 12.00 in stock", "required_fields": ["price"], "fields": {"price": "12.00"}, "qualifiers": ["USD"]}),
    ));
    assert!(a.accepted, "{:?}", a);
}

#[test]
fn http_200_with_empty_body_is_not_success() {
    let a = accept(&r(json!({"status": 200, "body": "   \n "})));
    assert!(!a.accepted);
    assert!(a.failures.iter().any(|f| f.class == "empty_shell"));
}

#[test]
fn login_page_and_captcha_and_refusal_are_classified() {
    let l = accept(&r(
        json!({"status": 200, "body": "<form><input type=\"password\" name=\"pass\"></form> 请先登录"}),
    ));
    assert!(l.failures.iter().any(|f| f.class == "login_wall"), "{l:?}");
    let c = accept(&r(
        json!({"status": 200, "body": "Please complete the CAPTCHA to continue"}),
    ));
    assert!(c.failures.iter().any(|f| f.class == "captcha"), "{c:?}");
    let e = accept(&r(
        json!({"status": 200, "body": "Continued access by an unauthorized AI agent violates the Conditions of Use"}),
    ));
    assert!(
        e.failures.iter().any(|f| f.class == "explicit_refusal"),
        "{e:?}"
    );
}

#[test]
fn missing_or_empty_fields_and_lost_qualifiers_fail() {
    let a = accept(&r(
        json!({"status": 200, "body": "Price 12.00", "required_fields": ["price", "stock"], "fields": {"price": ""}}),
    ));
    assert!(!a.accepted);
    assert_eq!(
        a.failures
            .iter()
            .filter(|f| f.class == "fields_missing")
            .count(),
        2,
        "{a:?}"
    );
    let q = accept(&r(
        json!({"status": 200, "body": "Price 12.00", "qualifiers": ["USD"]}),
    ));
    assert!(q.failures.iter().any(|f| f.class == "qualifier_lost"));
}

#[test]
fn live_state_from_snippet_or_cache_fails() {
    for k in ["search_snippet", "cache"] {
        let a = accept(&r(
            json!({"status": 200, "body": "price 12", "need": "live_state", "source_kind": k}),
        ));
        assert!(
            a.failures.iter().any(|f| f.class == "stale_live_state"),
            "{k}"
        );
    }
    let ok = accept(&r(
        json!({"status": 200, "body": "price 12", "need": "live_state", "source_kind": "live_page"}),
    ));
    assert!(ok.accepted);
}

#[test]
fn error_statuses_are_classified() {
    for (s, class) in [
        (429, "rate_limited"),
        (401, "login_wall"),
        (403, "forbidden"),
        (412, "http_error"),
        (503, "http_error"),
    ] {
        let a = accept(&r(json!({"status": s, "body": "something"})));
        assert!(!a.accepted);
        assert!(a.failures.iter().any(|f| f.class == class), "{s}: {a:?}");
    }
}

#[test]
fn second_same_method_failure_requires_route_switch() {
    let attempts: Vec<Attempt> = serde_json::from_value(json!([
        {"method": "http_direct", "ok": false},
        {"method": "http_direct", "ok": false}
    ]))
    .unwrap();
    let l = evaluate_ledger(&attempts);
    assert!(l.must_switch, "{l:?}");
    assert_eq!(l.next_level.as_deref(), Some("layer"));

    let ok: Vec<Attempt> = serde_json::from_value(json!([
        {"method": "http_direct", "ok": false},
        {"method": "moli", "ok": false},
        {"method": "moli", "ok": true}
    ]))
    .unwrap();
    assert!(!evaluate_ledger(&ok).must_switch);
}
