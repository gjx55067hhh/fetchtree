//! Channel decision tree, ported rule-for-rule from the source decision script.

use serde::{Deserialize, Serialize};

/// Registered acquisition channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    OfficialApiConnector,
    MirrorApiFxembed,
    BrowserSearchOpen,
    FirecrawlLocal,
    FirecrawlKeyless,
    HttpDirect,
    LiveBrowser,
    Moli,
    Tabstack,
    HumanTakeoverStop,
}

impl Channel {
    pub const ALL: [Channel; 10] = [
        Channel::OfficialApiConnector,
        Channel::MirrorApiFxembed,
        Channel::BrowserSearchOpen,
        Channel::FirecrawlLocal,
        Channel::FirecrawlKeyless,
        Channel::HttpDirect,
        Channel::LiveBrowser,
        Channel::Moli,
        Channel::Tabstack,
        Channel::HumanTakeoverStop,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Channel::OfficialApiConnector => "official_api_connector",
            Channel::MirrorApiFxembed => "mirror_api_fxembed",
            Channel::BrowserSearchOpen => "browser_search_open",
            Channel::FirecrawlLocal => "firecrawl_local",
            Channel::FirecrawlKeyless => "firecrawl_keyless",
            Channel::HttpDirect => "http_direct",
            Channel::LiveBrowser => "live_browser",
            Channel::Moli => "moli",
            Channel::Tabstack => "tabstack",
            Channel::HumanTakeoverStop => "human_takeover_stop",
        }
    }

    /// Unverified channels are never selected as primary.
    pub fn verified(self) -> bool {
        !matches!(self, Channel::Tabstack)
    }

    pub fn desc(self) -> &'static str {
        match self {
            Channel::OfficialApiConnector => "官方 API / 已连接连接器（接口层四问全过才直调，留 UI 降级路）",
            Channel::MirrorApiFxembed => "X 公开内容走 FxEmbed 免 key 镜像（x-post-reader 技能）；禁直抓 x.com",
            Channel::BrowserSearchOpen => "browser.search 发现 + browser.open 取正文（文本抓取，不开用户浏览器）",
            Channel::FirecrawlLocal => "本地 firecrawl-local 二进制 scrape/crawl/map（源记录：整站 crawl 实测通）",
            Channel::FirecrawlKeyless => "Firecrawl Keyless 云端 scrape/search/parse（按 IP 日限，429 即换路；云端 crawl 需账号 key）",
            Channel::HttpDirect => "curl/requests 直连静态页（守 robots/限速/退避；JS 壳页不用）",
            Channel::LiveBrowser => "用户已登录浏览器任务（由调度方委派；执行者不自行打开）",
            Channel::Moli => "moli 无头浏览器：JS 渲染主通道，fetch markdown/eval 实测通，峰值内存约71MB",
            Channel::Tabstack => "tabstack 连接器：源记录状态未验，未验前不作主通道",
            Channel::HumanTakeoverStop => "停手交人工：登录墙/验证码/高风险确认是站点意志，试一次即停回报",
        }
    }
}

pub const NEEDS: [&str; 9] = [
    "single_page",
    "site_crawl",
    "search",
    "structured",
    "interactive",
    "login_content",
    "own_account",
    "media",
    "live_state",
];

pub const ANTI_BOT: [&str; 5] = [
    "none",
    "popup_closeable",
    "login_wall",
    "captcha",
    "rate_limited",
];

pub const STOP_ALWAYS: [&str; 4] = [
    "遇验证码/登录墙/风控：试一次即停回报，不反复触发烧信誉（IP/指纹/账号复利账）",
    "不退出登录、不清 cookie/会话、不切账号、不代填/索取/记录密码验证码、不走账号恢复",
    "同法失败第 2 次换路（层→通道→环境→人工），不许同法无限重试",
    "抓取结果须回读核验（正文非空/字段齐/与一手源对得上）才算成，HTTP 200 不算成",
];

fn default_need() -> String {
    "single_page".to_string()
}
fn default_anti() -> String {
    "none".to_string()
}
fn default_pages() -> i64 {
    1
}

/// Structured request. Unknown fields are rejected so typos cannot silently
/// change routing.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionRequest {
    #[serde(default)]
    pub url: String,
    #[serde(default = "default_need")]
    pub need: String,
    #[serde(default = "default_pages")]
    pub pages: i64,
    #[serde(default = "default_anti")]
    pub anti_bot: String,
    #[serde(default)]
    pub has_api: bool,
    /// Defaults to `has_api` when absent (same as the source).
    #[serde(default)]
    pub api_covers: Option<bool>,
    /// Accepted for source CLI compatibility; does not change routing (source quirk).
    #[serde(default)]
    pub requires_login: bool,
    #[serde(default)]
    pub requires_js: bool,
    #[serde(default)]
    pub own_account: bool,
    #[serde(default)]
    pub write_action: bool,
}

impl Default for DecisionRequest {
    fn default() -> Self {
        DecisionRequest {
            url: String::new(),
            need: default_need(),
            pages: 1,
            anti_bot: default_anti(),
            has_api: false,
            api_covers: None,
            requires_login: false,
            requires_js: false,
            own_account: false,
            write_action: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Decision {
    pub need: String,
    pub host: Option<String>,
    pub platform: Option<String>,
    pub primary: Channel,
    pub fallbacks: Vec<Channel>,
    pub recipes: Vec<String>,
    pub stop_conditions: Vec<String>,
    pub rationale: Vec<String>,
    pub forbidden: Vec<String>,
    pub channel_desc: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionError(pub String);

impl std::fmt::Display for DecisionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for DecisionError {}

/// Extract the lowercase host from a URL the way `urllib.parse.urlparse().hostname`
/// does: only when a scheme (`://`) is present; userinfo and port are stripped.
pub fn host_of(url: &str) -> Option<String> {
    let idx = url.find("://")?;
    let rest = &url[idx + 3..];
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let hostport = authority.rsplit('@').next().unwrap_or("");
    let host = if let Some(stripped) = hostport.strip_prefix('[') {
        stripped.split(']').next().unwrap_or("")
    } else {
        hostport.split(':').next().unwrap_or("")
    };
    if host.is_empty() {
        None
    } else {
        Some(host.to_lowercase())
    }
}

const X_HOSTS_OWN: [&str; 3] = ["x.com", "twitter.com", "www.x.com"];
const X_HOSTS_PUBLIC: [&str; 4] = ["x.com", "twitter.com", "www.x.com", "mobile.twitter.com"];

/// Run the decision tree.
pub fn decide(req: &DecisionRequest) -> Result<Decision, DecisionError> {
    if !NEEDS.contains(&req.need.as_str()) {
        let mut n: Vec<&str> = NEEDS.to_vec();
        n.sort_unstable();
        return Err(DecisionError(format!(
            "need 须为 {n:?}，收到 {:?}",
            req.need
        )));
    }
    if !ANTI_BOT.contains(&req.anti_bot.as_str()) {
        let mut n: Vec<&str> = ANTI_BOT.to_vec();
        n.sort_unstable();
        return Err(DecisionError(format!(
            "anti_bot 须为 {n:?}，收到 {:?}",
            req.anti_bot
        )));
    }
    if req.pages < 0 {
        return Err(DecisionError(format!(
            "pages 须为非负整数，收到 {}",
            req.pages
        )));
    }
    // Source: int(req.get("pages", 1) or 1) — zero is treated as one.
    let pages = if req.pages == 0 { 1 } else { req.pages };
    let host = host_of(&req.url);
    let h = host.clone().unwrap_or_default();
    let api_covers = req.api_covers.unwrap_or(req.has_api);
    let own = req.own_account || req.need == "own_account";
    let need = req.need.as_str();
    let anti = req.anti_bot.as_str();

    let mut out = Decision {
        need: req.need.clone(),
        host: host.clone(),
        platform: host
            .as_deref()
            .and_then(crate::platforms::platform_for_host)
            .map(str::to_string),
        primary: Channel::BrowserSearchOpen,
        fallbacks: vec![],
        recipes: vec![],
        stop_conditions: STOP_ALWAYS.iter().map(|s| s.to_string()).collect(),
        rationale: vec![],
        forbidden: vec![],
        channel_desc: String::new(),
    };

    let pick = |out: &mut Decision, primary: Channel, fallbacks: &[Channel], why: String| {
        debug_assert!(primary.verified(), "未验通道不得作主通道");
        out.primary = primary;
        out.fallbacks = fallbacks
            .iter()
            .copied()
            .filter(|f| *f != primary)
            .collect();
        out.rationale.push(why);
        out.channel_desc = primary.desc().to_string();
    };

    use Channel::*;

    // 0. Hard stop before any routing: a captcha is site intent, not a fault.
    if anti == "captcha" {
        out.forbidden.push("不许用打码/绕验证服务硬闯".into());
        out.forbidden.push("不许换 IP/指纹反复重试".into());
        pick(
            &mut out,
            HumanTakeoverStop,
            &[OfficialApiConnector],
            "已遇验证码：停手交人工或走正门 API，不烧信誉账".into(),
        );
        return Ok(out);
    }

    // 1. Own-account data / write actions / login content.
    if own || req.write_action || need == "login_content" {
        if X_HOSTS_OWN.contains(&h.as_str()) {
            out.forbidden
                .push("本人 X 喜欢/收藏不用官方 API 命令行耗额度".into());
            out.recipes.push("recipes/x.md#x-本人账号".into());
            pick(
                &mut out,
                LiveBrowser,
                &[OfficialApiConnector],
                "本人 X 数据走已登录浏览器/免费技能通道".into(),
            );
            return Ok(out);
        }
        pick(
            &mut out,
            LiveBrowser,
            &[OfficialApiConnector],
            "登录态内容/写动作只走已登录浏览器或连接器，抓取通道不碰凭据面".into(),
        );
        return Ok(out);
    }

    // 2. X public content: mirror API, never scrape x.com directly.
    if X_HOSTS_PUBLIC.contains(&h.as_str()) {
        out.forbidden
            .push("禁直抓 x.com（JS 壳+登录墙，plain HTTP 取不到）".into());
        out.forbidden.push("公开内容不用官方 API 耗额度".into());
        out.recipes.push("recipes/x.md#x-公开内容-fxembed".into());
        pick(
            &mut out,
            MirrorApiFxembed,
            &[LiveBrowser],
            "X 公开帖/串/时间线走 x-post-reader（FxEmbed 免 key）".into(),
        );
        return Ok(out);
    }

    // 3. platform-a closeable popup: apply recipe first, only an uncloseable one is a login wall.
    if anti == "popup_closeable" || h.ends_with("platform-a.com") {
        out.recipes.push("recipes/platform-a.md#登录弹窗".into());
        out.stop_conditions
            .push("弹窗按配方处置后仍关不掉 → 按登录墙停手回报".into());
        if anti == "login_wall" && !matches!(need, "interactive" | "media") {
            out.rationale.push("注意：输入标记为硬登录墙，但源规则对 platform-a 主机仍附弹窗配方与停表句（保留源行为）".into());
        }
        if matches!(need, "interactive" | "media") || anti == "popup_closeable" {
            pick(
                &mut out,
                LiveBrowser,
                &[BrowserSearchOpen],
                "platform-a 弹窗是可关弹窗非硬登录墙：浏览器任务+连点三次配方".into(),
            );
            return Ok(out);
        }
    }

    // 4. API present and covering: interface layer first.
    if req.has_api && api_covers {
        out.rationale.push(
            "接口层四问须逐项核：覆盖/同源/权限/寿命；契约事件（限流/日落/改价）触发降级".into(),
        );
        pick(
            &mut out,
            OfficialApiConnector,
            &[FirecrawlLocal, BrowserSearchOpen, LiveBrowser],
            "有官方 API/连接器且覆盖需求，接口层先行".into(),
        );
        return Ok(out);
    }

    // 5. Live state: search results do not count.
    if need == "live_state" {
        out.forbidden
            .push("搜索摘要/缓存页不建立实时价、库存、账号状态".into());
        pick(
            &mut out,
            LiveBrowser,
            &[OfficialApiConnector, FirecrawlKeyless],
            "实时状态只认活页/连接器当场读数".into(),
        );
        return Ok(out);
    }

    // 6. Discovery search.
    if need == "search" {
        out.recipes
            .push("docs/general-recipes.md#发现与一手回溯".into());
        pick(
            &mut out,
            BrowserSearchOpen,
            &[FirecrawlKeyless],
            "发现走 browser.search，入库回溯一手原文；周刊/转述只作索引".into(),
        );
        return Ok(out);
    }

    // 7. Site / multi-page crawl.
    if need == "site_crawl" || pages > 20 {
        out.stop_conditions
            .push("限速+退避+断点续爬；守 robots 与站点条款".into());
        out.stop_conditions
            .push("页数/深度设上限，超限先报再扩".into());
        out.recipes
            .push("docs/general-recipes.md#整站爬取-firecrawl-local".into());
        pick(
            &mut out,
            FirecrawlLocal,
            &[FirecrawlKeyless, HttpDirect, LiveBrowser],
            format!("多页（pages={pages}）整站爬取走本地 firecrawl-local，不依赖注册额度"),
        );
        return Ok(out);
    }

    // 8. Interactive state machines.
    if need == "interactive" {
        pick(
            &mut out,
            LiveBrowser,
            &[OfficialApiConnector],
            "需要交互状态机的取数走浏览器任务；执行者回报调度方委派".into(),
        );
        return Ok(out);
    }

    // 9. Single page.
    if req.requires_js {
        pick(
            &mut out,
            Moli,
            &[FirecrawlKeyless, FirecrawlLocal, LiveBrowser],
            "JS 渲染页走 moli 本地无头浏览器（实测通、峰值约71MB、无额度依赖）；失败换 Firecrawl"
                .into(),
        );
        return Ok(out);
    }
    if need == "structured" {
        pick(
            &mut out,
            FirecrawlLocal,
            &[HttpDirect, BrowserSearchOpen],
            "结构化抽取走本地 firecrawl（parse/markdown），字段回读核验".into(),
        );
        return Ok(out);
    }
    pick(
        &mut out,
        BrowserSearchOpen,
        &[HttpDirect, FirecrawlKeyless],
        "单页静态正文先 browser.open 文本抓取，失败再直连/Firecrawl".into(),
    );
    Ok(out)
}
