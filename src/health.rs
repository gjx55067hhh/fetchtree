//! Offline health check. Bundled-library checks are core; optional local tool
//! probes are WARN when they fail unless marked core. Nothing is faked green.

use crate::decision::{decide, DecisionRequest};
use crate::gate::check_taskbook;
use crate::platforms::{builtin_platforms, drift_check, load_platforms_dir};
use crate::recipes::{builtin_recipes, Library};
use crate::rejection::{judge_rejection, signals};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Probe {
    pub name: String,
    pub command: String,
    pub core: bool,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, Default)]
pub struct HealthOptions {
    pub recipes_dir: Option<PathBuf>,
    pub platforms_dir: Option<PathBuf>,
    pub probes: Vec<Probe>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthItem {
    #[serde(rename = "tool")]
    pub name: String,
    pub status: String,
    pub detail: String,
    pub core: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Counts {
    #[serde(rename = "PASS")]
    pub pass: usize,
    #[serde(rename = "WARN")]
    pub warn: usize,
    #[serde(rename = "FAIL")]
    pub fail: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthReport {
    pub counts: Counts,
    pub items: Vec<HealthItem>,
    pub recipes_source: String,
    pub note: String,
}

fn item(name: &str, ok: bool, detail: impl Into<String>, core: bool) -> HealthItem {
    HealthItem {
        name: name.into(),
        status: if ok {
            "PASS"
        } else if core {
            "FAIL"
        } else {
            "WARN"
        }
        .into(),
        detail: detail.into(),
        core,
    }
}

pub fn load_library(opts: &HealthOptions) -> Library {
    match &opts.recipes_dir {
        Some(d) => Library::load_dir(d),
        None => builtin_recipes(),
    }
}

/// Split a probe command into program + args (whitespace separated, no shell).
pub fn split_command(cmd: &str) -> Vec<String> {
    cmd.split_whitespace().map(str::to_string).collect()
}

pub fn run_probe(p: &Probe) -> HealthItem {
    let parts = split_command(&p.command);
    let Some((prog, args)) = parts.split_first() else {
        return item(&p.name, false, "空命令", p.core);
    };
    let child = Command::new(prog)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return item(&p.name, false, format!("无法启动: {e}"), p.core),
    };
    let start = Instant::now();
    let timeout = Duration::from_secs(p.timeout_secs.max(1));
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let out = child.wait_with_output().ok();
                let last = out
                    .map(|o| {
                        let mut s = String::from_utf8_lossy(&o.stdout).to_string();
                        s.push_str(&String::from_utf8_lossy(&o.stderr));
                        s.lines()
                            .rev()
                            .find(|l| !l.trim().is_empty())
                            .unwrap_or("")
                            .chars()
                            .take(120)
                            .collect::<String>()
                    })
                    .unwrap_or_default();
                return item(
                    &p.name,
                    status.success(),
                    format!(
                        "rc={} {last}",
                        status
                            .code()
                            .map(|c| c.to_string())
                            .unwrap_or_else(|| "signal".into())
                    ),
                    p.core,
                );
            }
            Ok(None) => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return item(
                        &p.name,
                        false,
                        format!("超时 {}s", timeout.as_secs()),
                        p.core,
                    );
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return item(&p.name, false, format!("等待失败: {e}"), p.core),
        }
    }
}

/// Enumerate a systematic grid of decision inputs (URLs × needs × anti-bot states ×
/// page counts × boolean flags) and count cases whose primary channel is unverified,
/// or whose fallback list offers an unverified channel.
pub fn unverified_primary_grid() -> (usize, usize) {
    let urls = [
        "",
        "https://x.com/a/status/1",
        "https://twitter.com/a",
        "https://www.platform-a.com/v/1",
        "https://www.bilibili.com/video/BV1",
        "https://example.org/",
    ];
    let mut cases = 0;
    let mut bad = 0;
    for url in urls {
        for need in crate::decision::NEEDS {
            for anti in crate::decision::ANTI_BOT {
                for pages in [1, 21] {
                    for bits in 0..32u8 {
                        let req = DecisionRequest {
                            url: url.to_string(),
                            need: need.to_string(),
                            anti_bot: anti.to_string(),
                            pages,
                            requires_js: bits & 1 != 0,
                            has_api: bits & 2 != 0,
                            api_covers: Some(bits & 4 != 0),
                            own_account: bits & 8 != 0,
                            write_action: bits & 16 != 0,
                            requires_login: false,
                        };
                        cases += 1;
                        match decide(&req) {
                            Ok(d) => {
                                if !d.primary.verified()
                                    || d.fallbacks.iter().any(|f| !f.verified())
                                {
                                    bad += 1;
                                }
                            }
                            Err(_) => bad += 1,
                        }
                    }
                }
            }
        }
    }
    (cases, bad)
}

pub fn run_health(opts: &HealthOptions) -> HealthReport {
    let mut items = Vec::new();
    let lib = load_library(opts);
    let lib_ok = !lib.recipes.is_empty() && lib.errors.is_empty();
    items.push(item(
        "recipe_library",
        lib_ok,
        if lib_ok {
            format!("{} 站配方，来源 {}", lib.recipes.len(), lib.source)
        } else {
            lib.errors.join("; ")
        },
        true,
    ));

    let platforms = match &opts.platforms_dir {
        Some(d) => load_platforms_dir(d),
        None => builtin_platforms(),
    };
    match &platforms {
        Ok(p) => items.push(item(
            "platform_library",
            true,
            format!("{} 个平台文件解析通过", p.len()),
            true,
        )),
        Err(e) => items.push(item("platform_library", false, e.clone(), true)),
    }
    if let Ok(p) = &platforms {
        let d = drift_check(p, &lib);
        items.push(item(
            "carry_line_drift",
            d.is_empty(),
            if d.is_empty() {
                "平台随书行/aliases 与单源一致".to_string()
            } else {
                d.join("; ")
            },
            true,
        ));
    }

    let st = crate::selftest::decision_cases();
    let pass = st.iter().filter(|c| c.pass).count();
    items.push(item(
        "decision_self_test",
        pass == st.len(),
        format!("{pass}/{} 决策用例通过", st.len()),
        true,
    ));

    let table_ok = signals().iter().all(|s| {
        judge_rejection(s)
            .map(|j| j.next.verified() && !j.forbidden.is_empty())
            .unwrap_or(false)
    });
    items.push(item(
        "rejection_table",
        table_ok && signals().len() == 13,
        format!(
            "{}/13 信号判读有效",
            signals()
                .iter()
                .filter(|s| judge_rejection(s).is_ok())
                .count()
        ),
        true,
    ));

    let (grid_cases, grid_violations) = unverified_primary_grid();
    items.push(item(
        "unverified_never_primary",
        grid_violations == 0,
        format!("未验通道不作主通道：系统网格 {grid_cases} 组输入，违规 {grid_violations}"),
        true,
    ));

    let g = crate::selftest::gate_cases();
    let gp = g.iter().filter(|c| c.1).count();
    items.push(item(
        "recipe_gate_self_test",
        gp == g.len(),
        format!("{gp}/{} 配方门用例通过", g.len()),
        true,
    ));

    let a = crate::selftest::acceptance_cases();
    let ap = a.iter().filter(|c| c.1).count();
    items.push(item(
        "acceptance_self_test",
        ap == a.len(),
        format!("{ap}/{} 验收用例通过", a.len()),
        true,
    ));

    if !lib.recipes.is_empty() {
        // Gate sanity on the live library: a task book that names a site but carries nothing must fail.
        let mut caught = 0;
        for r in &lib.recipes {
            if let Some(alias) = r.aliases.first() {
                let tb = format!("# 任务书 {alias}\n## 站点配方\n无在册站点配方\n");
                if !check_taskbook(&tb, &lib).is_empty() {
                    caught += 1;
                }
            }
        }
        items.push(item(
            "gate_live_library",
            caught == lib.recipes.len(),
            format!(
                "{caught}/{} 在册站点的「无在册」矛盾被抓",
                lib.recipes.len()
            ),
            true,
        ));
    }

    for p in &opts.probes {
        items.push(run_probe(p));
    }

    let mut counts = Counts::default();
    for i in &items {
        match i.status.as_str() {
            "PASS" => counts.pass += 1,
            "WARN" => counts.warn += 1,
            _ => counts.fail += 1,
        }
    }
    HealthReport {
        counts,
        items,
        recipes_source: lib.source,
        note: "WARN=未验/可选探针失败，不假绿；核心项失败才 FAIL".into(),
    }
}

pub fn dir_opt(s: Option<&str>) -> Option<PathBuf> {
    s.map(Path::new).map(Path::to_path_buf)
}
