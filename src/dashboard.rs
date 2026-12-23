//! Static, offline, zero-secret health dashboard (single HTML file + JSON).

use crate::decision::{decide, DecisionRequest};
use crate::health::{run_health, HealthOptions, HealthReport};
use crate::platforms::{builtin_platforms, Platform};
use crate::rejection::{judge_rejection, signals};
use serde_json::json;
use std::path::Path;

pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}

fn list(items: &[String]) -> String {
    if items.is_empty() {
        return "<p class=muted>—</p>".into();
    }
    let mut s = String::from("<ul>");
    for i in items {
        s.push_str(&format!("<li>{}</li>", escape(i)));
    }
    s.push_str("</ul>");
    s
}

fn platform_card(p: &Platform) -> String {
    let mut s = format!(
        "<article class=\"card\"><header><h3>{}</h3><span class=\"badge {}\">{}</span></header><p class=muted>{}</p>",
        escape(&p.display_name),
        escape(&p.status),
        escape(&p.status),
        escape(&p.status_note)
    );
    s.push_str("<h4>随书行 / Carry lines</h4>");
    s.push_str(&list(&p.carry_lines));
    s.push_str("<h4>通道顺序 / Channel order</h4><ol>");
    for c in &p.channel_order {
        s.push_str(&format!("<li>{}</li>", escape(c)));
    }
    s.push_str("</ol>");
    if !p.observations.is_empty() {
        s.push_str("<h4>源记录实测 / Recorded observations</h4><table><tr><th>日期</th><th>结果</th><th>记录</th></tr>");
        for o in &p.observations {
            s.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
                escape(&o.date),
                escape(&o.result),
                escape(&o.detail)
            ));
        }
        s.push_str("</table>");
    }
    if !p.rejections.is_empty() {
        s.push_str("<h4>被拒判读 / Rejection readings</h4><table><tr><th>信号</th><th>判读</th><th>换路</th></tr>");
        for r in &p.rejections {
            s.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
                escape(&r.signal),
                escape(&r.verdict),
                escape(&r.next)
            ));
        }
        s.push_str("</table>");
    }
    s.push_str("</article>");
    s
}

/// Example decisions shown on the dashboard (inputs only; outputs computed live).
pub fn example_requests() -> Vec<(&'static str, serde_json::Value)> {
    vec![
        ("X public post", json!({"url": "https://x.com/a/status/1"})),
        (
            "Own X likes",
            json!({"url": "https://x.com/i/likes", "need": "own_account"}),
        ),
        ("Captcha encountered", json!({"anti_bot": "captcha"})),
        (
            "Site crawl, 200 pages",
            json!({"need": "site_crawl", "pages": 200}),
        ),
        ("JS single page", json!({"requires_js": true})),
        ("Live price", json!({"need": "live_state"})),
        (
            "Structured + covered API",
            json!({"need": "structured", "has_api": true}),
        ),
        ("Static single page", json!({})),
    ]
}

pub fn render(health: &HealthReport, platforms: &[Platform]) -> String {
    let mut h = String::new();
    h.push_str("<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>FetchTree Health Dashboard</title><style>");
    h.push_str(CSS);
    h.push_str("</style></head><body><main>");
    h.push_str("<section class=hero><p class=eyebrow>FETCHTREE · LOCAL HEALTH DASHBOARD</p><h1>FetchTree</h1><p class=sub>数据获取决策树 · 声明式平台配方库 · 配方随书门 · 离线健康检查<br>Decision tree · declarative recipes · carry gate · offline health. No network, no cookies, no credentials.</p></section>");

    h.push_str(&format!(
        "<section class=kpis><div class=kpi><b>{}</b><span>PASS</span></div><div class=\"kpi warn\"><b>{}</b><span>WARN</span></div><div class=\"kpi fail\"><b>{}</b><span>FAIL</span></div><div class=kpi><b>{}</b><span>platforms</span></div></section>",
        health.counts.pass,
        health.counts.warn,
        health.counts.fail,
        platforms.len()
    ));

    h.push_str("<section><h2>健康检查 / Health</h2><table><tr><th>检查项</th><th>状态</th><th>详情</th></tr>");
    for i in &health.items {
        h.push_str(&format!(
            "<tr><td>{}</td><td><span class=\"badge {}\">{}</span></td><td>{}</td></tr>",
            escape(&i.name),
            escape(&i.status),
            escape(&i.status),
            escape(&i.detail)
        ));
    }
    h.push_str(&format!(
        "</table><p class=muted>{}</p></section>",
        escape(&health.note)
    ));

    h.push_str("<section><h2>决策示例 / Example decisions</h2><table><tr><th>场景</th><th>主通道</th><th>降级链</th><th>平台</th></tr>");
    for (name, v) in example_requests() {
        if let Ok(req) = serde_json::from_value::<DecisionRequest>(v) {
            if let Ok(d) = decide(&req) {
                let fb: Vec<&str> = d.fallbacks.iter().map(|c| c.as_str()).collect();
                h.push_str(&format!("<tr><td>{}</td><td><code>{}</code></td><td><code>{}</code></td><td>{}</td></tr>", escape(name), d.primary.as_str(), escape(&fb.join(" → ")), escape(d.platform.as_deref().unwrap_or("—"))));
            }
        }
    }
    h.push_str("</table></section>");

    h.push_str("<section><h2>被拒判读表 / Rejection table</h2><table><tr><th>信号</th><th>判读</th><th>下一步</th><th>权限级</th><th>禁忌</th></tr>");
    for s in signals() {
        if let Ok(j) = judge_rejection(s) {
            h.push_str(&format!("<tr><td><code>{}</code></td><td>{}</td><td><code>{}</code></td><td>{}</td><td>{}</td></tr>", escape(&j.signal), escape(&j.verdict), j.next.as_str(), escape(&j.permission), escape(&j.forbidden.join("、"))));
        }
    }
    h.push_str("</table></section>");

    h.push_str("<section><h2>平台配方库 / Platform recipes</h2><div class=grid>");
    for p in platforms {
        h.push_str(&platform_card(p));
    }
    h.push_str("</div></section>");
    h.push_str("<footer>Generated locally by fetchtree. Status values reflect the recorded evidence in the source playbooks, not live probes of the platforms.</footer>");
    h.push_str("</main></body></html>\n");
    h
}

pub const CSS: &str = ":root{--bg:#0b0b0f;--panel:#14141b;--line:#262633;--gold:#d4af6a;--text:#e8e4dc;--muted:#9a958a;--ok:#6fcf97;--warn:#e0b15a;--fail:#e06a6a}*{box-sizing:border-box}body{margin:0;background:radial-gradient(1200px 600px at 20% -10%,#1c1a22,#0b0b0f 60%);color:var(--text);font:15px/1.6 -apple-system,'Segoe UI','Noto Sans CJK SC',sans-serif}main{max-width:1180px;margin:0 auto;padding:40px 24px}h1{font-size:52px;margin:0;letter-spacing:.04em;background:linear-gradient(90deg,#f3e2b8,var(--gold));-webkit-background-clip:text;color:transparent}.eyebrow{color:var(--gold);letter-spacing:.3em;font-size:12px;margin:0}.sub{color:var(--muted)}h2{color:var(--gold);font-weight:500;border-bottom:1px solid var(--line);padding-bottom:8px;margin-top:40px}.kpis{display:grid;grid-template-columns:repeat(4,1fr);gap:16px;margin-top:28px}.kpi{background:var(--panel);border:1px solid var(--line);border-radius:14px;padding:18px;text-align:center}.kpi b{display:block;font-size:36px;color:var(--ok)}.kpi.warn b{color:var(--warn)}.kpi.fail b{color:var(--fail)}.kpi span{color:var(--muted);letter-spacing:.2em;font-size:12px}table{width:100%;border-collapse:collapse;background:var(--panel);border:1px solid var(--line);border-radius:10px;overflow:hidden}td,th{padding:9px 12px;border-bottom:1px solid var(--line);text-align:left;vertical-align:top}th{color:var(--gold);font-weight:500}code{color:#f3e2b8}.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(340px,1fr));gap:18px}.card{background:var(--panel);border:1px solid var(--line);border-radius:14px;padding:18px}.card header{display:flex;justify-content:space-between;align-items:center}.card h3{margin:0}.card h4{color:var(--gold);font-size:13px;margin:14px 0 4px}.muted{color:var(--muted);font-size:13px}.badge{font-size:12px;padding:2px 10px;border-radius:999px;border:1px solid var(--line)}.badge.PASS,.badge.verified{color:var(--ok);border-color:var(--ok)}.badge.WARN,.badge.present_unverified{color:var(--warn);border-color:var(--warn)}.badge.FAIL,.badge.unverified{color:var(--fail);border-color:var(--fail)}footer{color:var(--muted);margin-top:40px;font-size:12px}";

#[derive(Debug)]
pub struct DashboardOutput {
    pub html: std::path::PathBuf,
    pub json: std::path::PathBuf,
    pub health: HealthReport,
}

pub fn write_dashboard(out: &Path, opts: &HealthOptions) -> Result<DashboardOutput, String> {
    let health = run_health(opts);
    let platforms = match &opts.platforms_dir {
        Some(d) => crate::platforms::load_platforms_dir(d)?,
        None => builtin_platforms()?,
    };
    std::fs::create_dir_all(out).map_err(|e| format!("无法创建 {}: {e}", out.display()))?;
    let html_path = out.join("index.html");
    let json_path = out.join("health.json");
    std::fs::write(&html_path, render(&health, &platforms)).map_err(|e| e.to_string())?;
    let lib = crate::health::load_library(opts);
    let payload = json!({"health": health, "platforms": platforms, "recipes": lib.recipes});
    std::fs::write(
        &json_path,
        serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())? + "\n",
    )
    .map_err(|e| e.to_string())?;
    Ok(DashboardOutput {
        html: html_path,
        json: json_path,
        health,
    })
}
