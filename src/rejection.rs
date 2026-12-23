//! Rejection-signal verdict table (same source as THEORY §5).

use crate::decision::Channel;
use serde::Serialize;

pub struct Row {
    pub signal: &'static str,
    pub verdict: &'static str,
    pub next: Channel,
    pub permission: &'static str,
    pub forbidden: &'static [&'static str],
}

#[derive(Debug, Clone, Serialize)]
pub struct Judgement {
    pub signal: String,
    pub verdict: String,
    pub next: Channel,
    pub permission: String,
    pub forbidden: Vec<String>,
    pub theory_ref: String,
}

use Channel::*;

pub const TABLE: &[Row] = &[
    Row {
        signal: "403",
        verdict: "WAF/指纹/出口IP信誉拒绝，或资源真禁；浏览器同页正常则是指纹/出口问题",
        next: LiveBrowser,
        permission: "P0",
        forbidden: &["换UA反复试", "代理轮打"],
    },
    Row {
        signal: "401",
        verdict: "需登录，P1自己账号数据",
        next: LiveBrowser,
        permission: "P1",
        forbidden: &["无cookie硬刷", "借他人账号"],
    },
    Row {
        signal: "login_wall",
        verdict: "硬登录墙，内容在墙内",
        next: LiveBrowser,
        permission: "P1",
        forbidden: &["绕登录墙强取"],
    },
    Row {
        signal: "429",
        verdict: "限流（IP/账号/key维度），读Retry-After退避",
        next: FirecrawlLocal,
        permission: "P0",
        forbidden: &["立即重试", "高频续刷"],
    },
    Row {
        signal: "503",
        verdict: "源站过载/软限流/网关故障，退避重试一次",
        next: BrowserSearchOpen,
        permission: "P0",
        forbidden: &["连环重试"],
    },
    Row {
        signal: "captcha",
        verdict: "风控分越线，站点意志，停表交人工/正门",
        next: HumanTakeoverStop,
        permission: "P0",
        forbidden: &["打码服务", "换IP轮打"],
    },
    Row {
        signal: "popup_closeable",
        verdict: "可关弹窗非登录墙，按配方关闭后继续",
        next: LiveBrowser,
        permission: "P0",
        forbidden: &["误判登录墙直接停"],
    },
    Row {
        signal: "empty_shell",
        verdict: "CSR未渲染的空壳，非被拒，通道选错",
        next: FirecrawlKeyless,
        permission: "P0",
        forbidden: &["判抓不到交差"],
    },
    Row {
        signal: "fields_missing",
        verdict: "懒加载/分页/水合未完成或软降级，字段不全",
        next: OfficialApiConnector,
        permission: "P0",
        forbidden: &["当完整数据入库"],
    },
    Row {
        signal: "region_block",
        verdict: "出口地区/IP类型被标记",
        next: BrowserSearchOpen,
        permission: "P0",
        forbidden: &["伪造地区绕区域限制取P3数据"],
    },
    Row {
        signal: "api_auth",
        verdict: "API key失效/权限不足/契约变更，查额度登记换可用 key",
        next: LiveBrowser,
        permission: "P2",
        forbidden: &["猜key", "借key"],
    },
    Row {
        signal: "api_quota",
        verdict: "API配额耗尽/契约限流，额度登记先过期优先换下一家",
        next: FirecrawlLocal,
        permission: "P2",
        forbidden: &["同key硬刷"],
    },
    Row {
        signal: "network_timeout",
        verdict: "DNS/连接环故障，非站点拒绝，查代理出口",
        next: BrowserSearchOpen,
        permission: "P0",
        forbidden: &["判站点封禁"],
    },
];

pub fn signals() -> Vec<&'static str> {
    TABLE.iter().map(|r| r.signal).collect()
}

pub fn judge_rejection(signal: &str) -> Result<Judgement, String> {
    let row = TABLE.iter().find(|r| r.signal == signal).ok_or_else(|| {
        let mut s = signals();
        s.sort_unstable();
        format!("signal 须为 {s:?}，收到 {signal:?}")
    })?;
    if !row.next.verified() {
        return Err(format!("判读下一步 {} 未验", row.next.as_str()));
    }
    Ok(Judgement {
        signal: row.signal.to_string(),
        verdict: row.verdict.to_string(),
        next: row.next,
        permission: row.permission.to_string(),
        forbidden: row.forbidden.iter().map(|s| s.to_string()).collect(),
        theory_ref: "THEORY.md#五被拒判读表".to_string(),
    })
}
