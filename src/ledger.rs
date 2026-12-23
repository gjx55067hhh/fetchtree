//! Same-method failure ledger: the second consecutive failure of the same method
//! requires switching route, escalating layer → channel → environment → human.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attempt {
    pub method: String,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LedgerReport {
    pub attempts: usize,
    pub trailing_method: Option<String>,
    pub trailing_failures: usize,
    pub must_switch: bool,
    pub next_level: Option<String>,
    pub switches_done: usize,
    pub rule: String,
}

pub const LEVELS: [&str; 4] = ["layer", "channel", "environment", "human"];

pub fn evaluate_ledger(attempts: &[Attempt]) -> LedgerReport {
    // Count runs of >=2 consecutive failures of the same method as forced switches.
    let mut switches = 0usize;
    let mut run_method: Option<&str> = None;
    let mut run = 0usize;
    for a in attempts {
        if a.ok {
            run_method = None;
            run = 0;
            continue;
        }
        if run_method == Some(a.method.as_str()) {
            run += 1;
        } else {
            run_method = Some(a.method.as_str());
            run = 1;
        }
        if run == 2 {
            switches += 1;
        }
    }
    let (trailing_method, trailing_failures) = match attempts.last() {
        Some(last) if !last.ok => {
            let n = attempts
                .iter()
                .rev()
                .take_while(|a| !a.ok && a.method == last.method)
                .count();
            (Some(last.method.clone()), n)
        }
        _ => (None, 0),
    };
    let must_switch = trailing_failures >= 2;
    let next_level = if must_switch {
        Some(LEVELS[(switches.saturating_sub(1)).min(LEVELS.len() - 1)].to_string())
    } else {
        None
    };
    LedgerReport {
        attempts: attempts.len(),
        trailing_method,
        trailing_failures,
        must_switch,
        next_level,
        switches_done: switches,
        rule: "同法失败第 2 次换路（层→通道→环境→人工）".into(),
    }
}
