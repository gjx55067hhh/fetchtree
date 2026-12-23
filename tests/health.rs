use fetchtree::health::{run_health, HealthOptions, Probe};

#[test]
fn builtin_health_is_green_offline_and_has_no_fail() {
    let rep = run_health(&HealthOptions::default());
    assert_eq!(rep.counts.fail, 0, "{rep:?}");
    assert!(rep.counts.pass >= 5, "{rep:?}");
}

#[test]
fn missing_override_library_fails_health() {
    let opts = HealthOptions {
        recipes_dir: Some("/nonexistent/fetchtree-recipes".into()),
        ..Default::default()
    };
    let rep = run_health(&opts);
    assert!(rep.counts.fail >= 1, "{rep:?}");
}

#[test]
fn optional_probe_failure_is_warn_core_probe_failure_is_fail() {
    let mut opts = HealthOptions::default();
    opts.probes.push(Probe {
        name: "missing-tool".into(),
        command: "fetchtree-no-such-binary-xyz --help".into(),
        core: false,
        timeout_secs: 5,
    });
    let rep = run_health(&opts);
    assert_eq!(rep.counts.fail, 0, "{rep:?}");
    assert!(rep
        .items
        .iter()
        .any(|i| i.name == "missing-tool" && i.status == "WARN"));

    opts.probes[0].core = true;
    let rep = run_health(&opts);
    assert!(rep
        .items
        .iter()
        .any(|i| i.name == "missing-tool" && i.status == "FAIL"));
}

#[test]
fn probe_success_is_pass() {
    let mut opts = HealthOptions::default();
    opts.probes.push(Probe {
        name: "echo".into(),
        command: "echo ok".into(),
        core: false,
        timeout_secs: 5,
    });
    let rep = run_health(&opts);
    assert!(
        rep.items
            .iter()
            .any(|i| i.name == "echo" && i.status == "PASS"),
        "{rep:?}"
    );
}
