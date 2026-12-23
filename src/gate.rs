//! Recipe carry gate: a task book that mentions a registered site must carry
//! every carry line of that site's recipe verbatim inside its 站点配方 section.

use crate::recipes::{norm, Library};

const HEADING: &str = "站点配方";

fn is_section_heading(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("##") else {
        return false;
    };
    if rest.starts_with('#') {
        return false;
    }
    rest.trim() == HEADING
}

/// Extract the 站点配方 section. Mirrors the source: a `## 站点配方` heading line
/// starts the section, which ends at the next line starting with `## `; otherwise,
/// if the word appears anywhere, everything after its first occurrence is used.
pub fn recipe_section(text: &str) -> Option<&str> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let trimmed_end = line.trim_end_matches(['\n', '\r']);
        if is_section_heading(trimmed_end) {
            // Source slices from the regex match end, i.e. before the heading's line break.
            let start = offset + trimmed_end.len();
            let rest = &text[start.min(text.len())..];
            let end = rest.find("\n## ").unwrap_or(rest.len());
            return Some(&rest[..end]);
        }
        offset += line.len();
    }
    text.find(HEADING).map(|i| &text[i..])
}

/// Key used for alias matching: drops invisible characters, decodes HTML entities,
/// folds full-width forms and lowercases (as acceptance does), and treats the
/// ideographic full stop `。` and full-width stop as `.`.
pub fn alias_key(s: &str) -> String {
    let n = crate::acceptance::normalize_text(s).replace(
        [
            '\u{3002}', '\u{FF0E}', '\u{FF61}', '\u{2024}', '\u{2027}', '\u{22C5}', '\u{FE52}',
        ],
        ".",
    );
    middle_dot_as_site_dot(&n)
}

/// Domain suffixes that follow the dot in registered site aliases.
const DOT_SUFFIXES: [&str; 2] = ["com", "weixin"];

/// U+00B7 MIDDLE DOT is also a word separator in running text, so it is read as
/// "." only when the token after it is exactly a domain suffix used by a
/// registered alias (and therefore not continued by more letters or digits).
fn middle_dot_as_site_dot(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        if c == '\u{00B7}' && i > 0 && chars[i - 1].is_alphanumeric() {
            let mut j = i + 1;
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '-') {
                j += 1;
            }
            let token: String = chars[i + 1..j].iter().collect();
            if DOT_SUFFIXES.contains(&token.as_str()) {
                out.push('.');
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// Check a task book against a library. Returns failure messages (empty = pass).
/// As in the source, a missing/empty library yields no failures here; the
/// standalone CLI reports the missing source separately.
pub fn check_taskbook(text: &str, lib: &Library) -> Vec<String> {
    let mut missing = Vec::new();
    if lib.recipes.is_empty() {
        return missing;
    }
    missing.extend(lib.errors.iter().cloned());
    let sec = recipe_section(text);
    // Alias matching is case-insensitive (stricter than the source; see FINAL_RELEASE_SPEC).
    let hay = alias_key(text);
    for r in &lib.recipes {
        let hit: Vec<&String> = r
            .aliases
            .iter()
            .filter(|a| !a.is_empty() && hay.contains(&alias_key(a)))
            .collect();
        if hit.is_empty() {
            continue;
        }
        let Some(sec) = sec else {
            missing.push(format!("涉及在册站点「{}」（命中 {}，配方 {}）但任务书无「站点配方」节，配方未随书，禁止派工", r.site, hit[0], r.file));
            continue;
        };
        if sec.contains("无在册站点配方") {
            missing.push(format!(
                "涉及在册站点「{}」（配方 {}）却写「无在册站点配方」，与单源矛盾，须逐条附配方原文",
                r.site, r.file
            ));
            continue;
        }
        let nsec = norm(sec);
        for ln in &r.lines {
            if !nsec.contains(&norm(ln)) {
                let short: String = ln.chars().take(60).collect();
                missing.push(format!("站点「{}」配方未随书逐字携带（缺行: {short}…；源 {}，须原文附入「站点配方」节）", r.site, r.file));
            }
        }
    }
    missing
}
