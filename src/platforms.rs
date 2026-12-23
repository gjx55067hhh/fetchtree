//! Declarative platform playbooks (TOML), derived only from the source playbooks.

use crate::recipes::{norm, Library};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const BUILTIN: &[(&str, &str)] = &[
    ("amazon.toml", include_str!("../platforms/amazon.toml")),
    ("bilibili.toml", include_str!("../platforms/bilibili.toml")),
    (
        "platform-a.toml",
        include_str!("../platforms/platform-a.toml"),
    ),
    ("wechat.toml", include_str!("../platforms/wechat.toml")),
    ("x.toml", include_str!("../platforms/x.toml")),
    (
        "xiaohongshu.toml",
        include_str!("../platforms/xiaohongshu.toml"),
    ),
    ("youtube.toml", include_str!("../platforms/youtube.toml")),
];

pub const STATUSES: [&str; 3] = ["verified", "present_unverified", "unverified"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub date: String,
    pub result: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlatformRejection {
    pub signal: String,
    pub verdict: String,
    pub next: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Platform {
    pub site: String,
    pub display_name: String,
    pub aliases: Vec<String>,
    #[serde(default)]
    pub host_suffixes: Vec<String>,
    pub status: String,
    #[serde(default)]
    pub status_note: String,
    pub channel_order: Vec<String>,
    #[serde(default)]
    pub commands: Vec<String>,
    #[serde(default)]
    pub compliance: Vec<String>,
    pub carry_lines: Vec<String>,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub observations: Vec<Observation>,
    #[serde(default)]
    pub rejections: Vec<PlatformRejection>,
}

pub fn parse_platform(file: &str, text: &str) -> Result<Platform, String> {
    let p: Platform = toml::from_str(text).map_err(|e| format!("平台配方 {file} 解析失败: {e}"))?;
    if !STATUSES.contains(&p.status.as_str()) {
        return Err(format!(
            "平台配方 {file} 状态非法 {:?}（须为 {STATUSES:?}）",
            p.status
        ));
    }
    if p.carry_lines.is_empty() {
        return Err(format!("平台配方 {file} 无随书行"));
    }
    if p.aliases.is_empty() {
        return Err(format!("平台配方 {file} 无 aliases"));
    }
    Ok(p)
}

pub fn builtin_platforms() -> Result<Vec<Platform>, String> {
    BUILTIN.iter().map(|(f, t)| parse_platform(f, t)).collect()
}

pub fn load_platforms_dir(d: &Path) -> Result<Vec<Platform>, String> {
    if !d.is_dir() {
        return Err(format!("平台库目录不存在: {}", d.display()));
    }
    let mut files: Vec<_> = std::fs::read_dir(d)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("平台库目录为空: {}", d.display()));
    }
    files
        .iter()
        .map(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let t = std::fs::read_to_string(p).map_err(|e| format!("{name}: {e}"))?;
            parse_platform(&name, &t)
        })
        .collect()
}

/// Carry lines in the TOML playbooks must equal the single-source recipe markdown.
pub fn drift_check(platforms: &[Platform], lib: &Library) -> Vec<String> {
    let mut out = Vec::new();
    for p in platforms {
        match lib.find_site(&p.site) {
            None => out.push(format!("平台 {} 在配方单源中缺失", p.site)),
            Some(r) => {
                let a: Vec<String> = p.carry_lines.iter().map(|s| norm(s)).collect();
                let b: Vec<String> = r.lines.iter().map(|s| norm(s)).collect();
                if a != b {
                    out.push(format!(
                        "平台 {} 的随书行与单源 {} 不一致（漂移）",
                        p.site, r.file
                    ));
                }
                let mut pa = p.aliases.clone();
                let mut ra = r.aliases.clone();
                pa.sort();
                ra.sort();
                if pa != ra {
                    out.push(format!(
                        "平台 {} 的 aliases 与单源 {} 不一致（漂移）",
                        p.site, r.file
                    ));
                }
            }
        }
    }
    for r in &lib.recipes {
        if !platforms.iter().any(|p| p.site == r.site) {
            out.push(format!("单源配方 {} 没有对应平台文件", r.file));
        }
    }
    out
}

/// Match a host to a platform by exact suffix or dot-boundary suffix.
pub fn platform_for_host(host: &str) -> Option<&'static str> {
    const MAP: &[(&str, &[&str])] = &[
        ("amazon", &["amazon.com"]),
        ("bilibili", &["bilibili.com"]),
        ("platform-a", &["platform-a.com"]),
        ("wechat", &["mp.weixin.qq.com"]),
        ("x", &["x.com", "twitter.com"]),
        ("xiaohongshu", &["xiaohongshu.com"]),
        ("youtube", &["youtube.com", "youtu.be"]),
    ];
    let h = host.trim_end_matches('.');
    for (site, suffixes) in MAP {
        for s in *suffixes {
            if h == *s || h.ends_with(&format!(".{s}")) {
                return Some(site);
            }
        }
    }
    None
}
