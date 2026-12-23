//! Recipe library: single-source per-site markdown files with verbatim carry lines.

use serde::Serialize;
use std::path::Path;

/// Built-in single-source recipe files, copied from the handover pack.
pub const BUILTIN: &[(&str, &str)] = &[
    ("amazon.md", include_str!("../recipes/amazon.md")),
    ("bilibili.md", include_str!("../recipes/bilibili.md")),
    ("platform-a.md", include_str!("../recipes/platform-a.md")),
    ("wechat.md", include_str!("../recipes/wechat.md")),
    ("x.md", include_str!("../recipes/x.md")),
    ("xiaohongshu.md", include_str!("../recipes/xiaohongshu.md")),
    ("youtube.md", include_str!("../recipes/youtube.md")),
];

#[derive(Debug, Clone, Serialize)]
pub struct Recipe {
    pub site: String,
    pub aliases: Vec<String>,
    pub lines: Vec<String>,
    pub file: String,
    #[serde(skip)]
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Library {
    pub recipes: Vec<Recipe>,
    pub errors: Vec<String>,
    pub source: String,
}

fn split_aliases(s: &str) -> Vec<String> {
    s.split([',', '，', '、'])
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(str::to_string)
        .collect()
}

/// Parse one recipe file in the source format.
pub fn parse_recipe(file: &str, text: &str) -> Recipe {
    let stem = file.strip_suffix(".md").unwrap_or(file);
    let mut site = stem.to_string();
    let mut aliases = Vec::new();
    let mut lines = Vec::new();
    for raw in text.lines() {
        let s = raw.trim();
        if let Some(v) = s.strip_prefix("site:") {
            let v = v.trim();
            if !v.is_empty() {
                site = v.to_string();
            }
        } else if let Some(v) = s.strip_prefix("aliases:") {
            aliases = split_aliases(v);
        } else if let Some(v) = s.strip_prefix("- ") {
            lines.push(v.trim().to_string());
        }
    }
    let mut errors = Vec::new();
    if aliases.is_empty() {
        errors.push(format!(
            "配方坏账 {file}: 缺 aliases 行（站点命中靠 alias，无 alias 永不触发）"
        ));
    }
    if lines.is_empty() {
        errors.push(format!(
            "配方坏账 {file}: 无「- 」随书行（无逐字判据=空配方）"
        ));
    }
    Recipe {
        site,
        aliases,
        lines,
        file: file.to_string(),
        errors,
    }
}

pub fn builtin_recipes() -> Library {
    let mut lib = Library {
        source: "builtin".into(),
        ..Default::default()
    };
    for (f, t) in BUILTIN {
        let r = parse_recipe(f, t);
        lib.errors.extend(r.errors.iter().cloned());
        lib.recipes.push(r);
    }
    lib
}

impl Library {
    /// Load `*.md` recipes from a directory (sorted by file name).
    pub fn load_dir(d: &Path) -> Library {
        let mut lib = Library {
            source: d.display().to_string(),
            ..Default::default()
        };
        if !d.is_dir() {
            lib.errors.push(format!(
                "配方库单源不存在: {}（须建 recipes/ 并按格式落每站一文件）",
                d.display()
            ));
            return lib;
        }
        let mut files: Vec<_> = match std::fs::read_dir(d) {
            Ok(rd) => rd
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "md") && p.is_file())
                .collect(),
            Err(e) => {
                lib.errors
                    .push(format!("配方库单源不可读: {}（{e}）", d.display()));
                return lib;
            }
        };
        files.sort();
        if files.is_empty() {
            lib.errors.push(format!(
                "配方库单源为空: {}（无 *.md 配方文件）",
                d.display()
            ));
            return lib;
        }
        for p in files {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            match std::fs::read_to_string(&p) {
                Ok(t) => {
                    let r = parse_recipe(&name, &t);
                    lib.errors.extend(r.errors.iter().cloned());
                    lib.recipes.push(r);
                }
                Err(e) => lib.errors.push(format!("配方文件不可读 {name}: {e}")),
            }
        }
        lib
    }

    /// Recipes whose alias occurs in `text` (substring match, as in the source).
    pub fn matching(&self, text: &str) -> Vec<&Recipe> {
        let key = crate::gate::alias_key(text);
        self.recipes
            .iter()
            .filter(|r| {
                r.aliases
                    .iter()
                    .any(|a| !a.is_empty() && key.contains(&crate::gate::alias_key(a)))
            })
            .collect()
    }

    pub fn find_site(&self, site: &str) -> Option<&Recipe> {
        self.recipes.iter().find(|r| r.site == site)
    }
}

/// Remove all whitespace (source `_norm`).
pub fn norm(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}
