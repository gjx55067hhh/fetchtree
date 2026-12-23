//! Built-in self-test cases (ported from the source self-tests plus gate cases).

use crate::decision::{decide, Channel, DecisionRequest};
use crate::gate::check_taskbook;
use crate::recipes::{parse_recipe, Library};
use serde::Serialize;
use serde_json::json;

#[derive(Debug, Clone, Serialize)]
pub struct CaseResult {
    pub name: String,
    pub pass: bool,
    pub primary: Option<Channel>,
    pub want: Channel,
}

pub fn decision_cases() -> Vec<CaseResult> {
    let cases: Vec<(serde_json::Value, Channel, &str)> = vec![
        (
            json!({"url": "https://x.com/a/status/1", "need": "single_page"}),
            Channel::MirrorApiFxembed,
            "X公开帖走镜像",
        ),
        (
            json!({"url": "https://x.com/i/likes", "need": "own_account"}),
            Channel::LiveBrowser,
            "本人X喜欢走已登录浏览器",
        ),
        (
            json!({"need": "own_account"}),
            Channel::LiveBrowser,
            "本人账号数据不爬",
        ),
        (
            json!({"need": "single_page", "write_action": true}),
            Channel::LiveBrowser,
            "写动作不爬",
        ),
        (
            json!({"need": "single_page", "anti_bot": "captcha"}),
            Channel::HumanTakeoverStop,
            "验证码停表",
        ),
        (
            json!({"url": "https://www.platform-a.com/video/1", "need": "media", "anti_bot": "popup_closeable"}),
            Channel::LiveBrowser,
            "platform-a可关弹窗按配方",
        ),
        (
            json!({"need": "structured", "has_api": true, "api_covers": true}),
            Channel::OfficialApiConnector,
            "有API接口层先行",
        ),
        (
            json!({"need": "structured", "has_api": true, "api_covers": false}),
            Channel::FirecrawlLocal,
            "API不覆盖不硬用",
        ),
        (
            json!({"need": "live_state"}),
            Channel::LiveBrowser,
            "实时状态认活源",
        ),
        (
            json!({"need": "search"}),
            Channel::BrowserSearchOpen,
            "发现先搜后开",
        ),
        (
            json!({"need": "site_crawl", "pages": 200}),
            Channel::FirecrawlLocal,
            "整站走本地firecrawl",
        ),
        (
            json!({"need": "single_page", "pages": 50}),
            Channel::FirecrawlLocal,
            "多页自动升整站通道",
        ),
        (
            json!({"need": "interactive"}),
            Channel::LiveBrowser,
            "交互走浏览器",
        ),
        (
            json!({"need": "single_page", "requires_js": true}),
            Channel::Moli,
            "JS单页走moli渲染",
        ),
        (
            json!({"need": "single_page"}),
            Channel::BrowserSearchOpen,
            "静态单页文本抓取",
        ),
        (
            json!({"need": "structured"}),
            Channel::FirecrawlLocal,
            "结构化抽取本地",
        ),
    ];
    cases
        .into_iter()
        .map(|(v, want, name)| {
            let out = serde_json::from_value::<DecisionRequest>(v)
                .ok()
                .and_then(|r| decide(&r).ok());
            let primary = out.as_ref().map(|o| o.primary);
            let pass = out.as_ref().is_some_and(|o| {
                o.primary == want
                    && !o.fallbacks.contains(&o.primary)
                    && o.stop_conditions.len() >= 4
            });
            CaseResult {
                name: name.into(),
                pass,
                primary,
                want,
            }
        })
        .collect()
}

pub const GATE_FIXTURE: &str = "site: platform-a\naliases: <PLATFORM>,platform-a.com\n---\n说明行不强制随书。\n- 重载页面，像素程序监测弹窗出现，于其刚出现瞬间在同一坐标连点 3 次\n- 可关弹窗先按配方处置，关不掉才按登录墙停手回报\n";

pub fn fixture_library() -> Library {
    let r = parse_recipe("platform-a.md", GATE_FIXTURE);
    Library {
        recipes: vec![r],
        errors: vec![],
        source: "self-test fixture".into(),
    }
}

/// (name, pass)
pub fn gate_cases() -> Vec<(String, bool)> {
    let lib = fixture_library();
    let green = "# 任务书：<PLATFORM>核查\n## 目标\n浏览器打开<PLATFORM>核查弹窗\n## 站点配方\n重载页面，像素程序监测弹窗出现，于其刚出现瞬间在同一坐标连点 3 次\n可关弹窗先按配方处置，关不掉才按登录墙停手回报\n";
    let red_missing = "# 任务书：<PLATFORM>核查\n## 目标\n浏览器打开<PLATFORM>核查弹窗，遇登录墙试一次即停\n## 站点配方\n无在册站点配方。可关弹窗先按配方处置，关不掉才按登录墙停手回报\n";
    let red_para = "# 任务书：<PLATFORM>核查\n## 目标\n浏览器打开 platform-a.com 核查\n## 站点配方\n弹窗出来多点几次关闭按钮就行。可关弹窗先按配方处置，关不掉才按登录墙停手回报\n";
    let nosite = "# 任务书：本机脚本\n## 目标\n改脚本，无站点涉及\n";
    let bad = parse_recipe("bad.md", "site: bad\n---\n只有说明\n");
    let missing = Library::load_dir(std::path::Path::new("/nonexistent/fetchtree-selftest"));
    vec![
        (
            "绿例配方逐字随书放行".into(),
            check_taskbook(green, &lib).is_empty(),
        ),
        (
            "红例在册却写无在册被抓".into(),
            check_taskbook(red_missing, &lib)
                .iter()
                .any(|x| x.contains("无在册")),
        ),
        (
            "红例改写配方(非逐字)被抓".into(),
            check_taskbook(red_para, &lib)
                .iter()
                .any(|x| x.contains("未随书逐字")),
        ),
        (
            "红例无站点配方节被抓".into(),
            check_taskbook(&green.replace("## 站点配方", "## 备注"), &lib)
                .iter()
                .any(|x| x.contains("无「站点配方」节")),
        ),
        (
            "绿例不涉及站点放行".into(),
            check_taskbook(nosite, &lib).is_empty(),
        ),
        (
            "红例坏账配方(无alias/无随书行)被抓".into(),
            bad.errors.len() == 2,
        ),
        (
            "红例单源缺失被登记".into(),
            missing.recipes.is_empty() && !missing.errors.is_empty(),
        ),
        (
            "单源缺失check不误伤派工".into(),
            check_taskbook(green, &missing).is_empty(),
        ),
    ]
}

pub fn acceptance_cases() -> Vec<(String, bool)> {
    use crate::acceptance::{accept, FetchResult};
    let run = |v: serde_json::Value| {
        serde_json::from_value::<FetchResult>(v)
            .map(|r| accept(&r))
            .ok()
    };
    vec![
        (
            "完整 200 接受".into(),
            run(json!({"status": 200, "body": "ok body"})).is_some_and(|a| a.accepted),
        ),
        (
            "200 空壳拒绝".into(),
            run(json!({"status": 200, "body": ""})).is_some_and(|a| !a.accepted),
        ),
        (
            "字段缺失拒绝".into(),
            run(json!({"status": 200, "body": "x", "required_fields": ["p"]}))
                .is_some_and(|a| !a.accepted),
        ),
        (
            "429 拒绝".into(),
            run(json!({"status": 429, "body": "x"})).is_some_and(|a| !a.accepted),
        ),
    ]
}
