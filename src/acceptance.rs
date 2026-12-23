//! Result acceptance: "HTTP 200 is not success". Classifies incomplete or blocked
//! fetch results using the failure classes from the source core rules.

use crate::decision::NEEDS;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FetchResult {
    #[serde(default)]
    pub status: Option<u16>,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub content_type: Option<String>,
    #[serde(default)]
    pub required_fields: Vec<String>,
    #[serde(default)]
    pub fields: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub qualifiers: Vec<String>,
    #[serde(default)]
    pub source_kind: Option<String>,
    #[serde(default)]
    pub need: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Failure {
    pub class: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Acceptance {
    pub accepted: bool,
    pub failures: Vec<Failure>,
    pub rule: String,
}

/// Invisible / format characters that can hide markers or fake a non-empty body.
pub fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{2800}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

/// Fold a Cyrillic (or Greek) look-alike letter to the Latin letter it imitates.
fn fold_homoglyph(c: char) -> char {
    match c {
        '\u{0430}' | '\u{03B1}' => 'a',
        '\u{0441}' => 'c',
        '\u{0435}' | '\u{0451}' => 'e',
        '\u{04BB}' | '\u{04CF}' => 'h',
        '\u{0456}' | '\u{03B9}' => 'i',
        '\u{0458}' => 'j',
        '\u{043E}' | '\u{03BF}' => 'o',
        '\u{0440}' | '\u{03C1}' => 'p',
        '\u{0455}' => 's',
        '\u{0443}' => 'y',
        '\u{0445}' | '\u{03C7}' => 'x',
        '\u{0442}' | '\u{03C4}' => 't',
        '\u{043A}' | '\u{03BA}' => 'k',
        '\u{043C}' => 'm',
        '\u{0432}' => 'b',
        '\u{043D}' => 'h',
        '\u{0410}' | '\u{0391}' => 'a',
        '\u{0412}' | '\u{0392}' => 'b',
        '\u{0421}' => 'c',
        '\u{0415}' | '\u{0395}' => 'e',
        '\u{041D}' | '\u{0397}' => 'h',
        '\u{0406}' | '\u{0399}' => 'i',
        '\u{0408}' => 'j',
        '\u{041A}' | '\u{039A}' => 'k',
        '\u{041C}' | '\u{039C}' => 'm',
        '\u{041E}' | '\u{039F}' => 'o',
        '\u{0420}' | '\u{03A1}' => 'p',
        '\u{0405}' => 's',
        '\u{0422}' | '\u{03A4}' => 't',
        '\u{0425}' | '\u{03A7}' => 'x',
        '\u{0423}' | '\u{03A5}' => 'y',
        _ => c,
    }
}

fn named_entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" | "ensp" | "emsp" | "thinsp" => ' ',
        "newline" | "tab" | "NewLine" | "Tab" => ' ',
        "shy" | "zwj" | "zwnj" | "lrm" | "rlm" => '\u{200B}',
        "period" => '.',
        "sol" => '/',
        "colon" => ':',
        "excl" => '!',
        "quest" => '?',
        "num" => '#',
        "ast" => '*',
        "lowbar" => '_',
        "comma" => ',',
        "semi" => ';',
        "lpar" => '(',
        "rpar" => ')',
        "lsqb" => '[',
        "rsqb" => ']',
        "plus" => '+',
        "equals" => '=',
        "minus" => '-',
        "hyphen" => '-',
        "percnt" => '%',
        "commat" => '@',
        _ => return None,
    })
}

/// Decode HTML character references (decimal, hexadecimal and common named ones).
/// Unknown or malformed references are left unchanged.
pub fn decode_html_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let decoded = after.find(';').filter(|&e| e > 0 && e <= 10).and_then(|e| {
            let ent = &after[..e];
            let ch = if let Some(num) = ent.strip_prefix('#') {
                let v = if let Some(h) = num.strip_prefix(['x', 'X']) {
                    u32::from_str_radix(h, 16).ok()
                } else {
                    num.parse::<u32>().ok()
                }?;
                char::from_u32(v).filter(|c| *c != '\0')?
            } else {
                named_entity(ent)?
            };
            Some((ch, e))
        });
        match decoded {
            Some((ch, e)) => {
                out.push(ch);
                rest = &after[e + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Normalise text for marker matching: decode HTML entities (twice, so double
/// encoding such as `&amp;#97;` is undone), drop invisible characters, fold
/// full-width ASCII (U+FF01..U+FF5E) and the ideographic space to ASCII, fold
/// Cyrillic/Greek look-alike letters to Latin, then lowercase.
pub fn normalize_text(s: &str) -> String {
    let once = decode_html_entities(s);
    let twice = if once.contains('&') {
        decode_html_entities(&once)
    } else {
        once
    };
    let mut out = String::with_capacity(twice.len());
    for c in twice.chars() {
        if is_invisible(c) {
            continue;
        }
        let c = match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            '\u{3000}' => ' ',
            _ => c,
        };
        let c = fold_homoglyph(c);
        out.extend(c.to_lowercase());
    }
    out
}

/// True when the text is empty after removing invisible characters and whitespace.
pub fn is_blank(s: &str) -> bool {
    normalize_text(s).trim().is_empty()
}

const CAPTCHA_MARKERS: &[&str] = &[
    "captcha",
    "验证码",
    "滑块验证",
    "recaptcha",
    "hcaptcha",
    "人机验证",
    "人机校验",
    "安全验证",
    "checking your browser",
    "verify you are human",
    "verify that you are human",
    "are you a robot",
    "just a moment...",
    "enable javascript and cookies to continue",
    "cf-chl",
    "challenge-platform",
    "cf-turnstile",
    "press & hold",
    "press and hold",
    "slide right to complete the puzzle",
    "pardon our interruption",
];
const LOGIN_MARKERS: &[&str] = &[
    "type=\"password\"",
    "type='password'",
    "type=password",
    "请先登录",
    "请登录后",
    "sign in to continue",
    "log in to continue",
    "login required",
    "登录后查看全部内容",
    "登录后查看",
];
const REFUSAL_MARKERS: &[&str] = &[
    "unauthorized ai agent",
    "access denied",
    "violates amazon's conditions of use",
];

/// Source kinds that count as a live reading.
pub const LIVE_SOURCE_KINDS: [&str; 3] = ["live_page", "official_api", "connector"];
/// Source kinds that never establish live state.
pub const STALE_SOURCE_KINDS: [&str; 2] = ["search_snippet", "cache"];

fn fail(class: &str, detail: impl Into<String>) -> Failure {
    Failure {
        class: class.into(),
        detail: detail.into(),
    }
}

fn field_empty(v: Option<&serde_json::Value>) -> bool {
    match v {
        None | Some(serde_json::Value::Null) => true,
        Some(serde_json::Value::String(s)) => is_blank(s),
        Some(serde_json::Value::Array(a)) => a.is_empty(),
        _ => false,
    }
}

/// Join runs of single ASCII letters separated by one space, dot, dash or
/// underscore, so "c a p t c h a" / "c.a.p.t.c.h.a" read as "captcha".
/// Only runs of at least four letters are joined.
pub fn join_spaced_letters(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let sep = |c: char| matches!(c, ' ' | '.' | '-' | '_');
    let single =
        |i: usize| chars[i].is_ascii_alphabetic() && (i == 0 || !chars[i - 1].is_alphanumeric());
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < n {
        if single(i) {
            // Collect letter (sep letter)* where each letter is single.
            let mut letters = vec![chars[i]];
            let mut j = i;
            while j + 2 < n
                && sep(chars[j + 1])
                && chars[j + 2].is_ascii_alphabetic()
                && (j + 3 >= n || !chars[j + 3].is_alphanumeric())
            {
                letters.push(chars[j + 2]);
                j += 2;
            }
            if letters.len() >= 4 {
                out.extend(letters);
                i = j + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn any_marker(hay: &str, markers: &[&str]) -> bool {
    markers.iter().any(|m| hay.contains(&normalize_text(m)))
}

pub fn accept(r: &FetchResult) -> Acceptance {
    let mut failures = Vec::new();
    if let Some(s) = r.status {
        match s {
            429 => failures.push(fail("rate_limited", "HTTP 429：限流，读 Retry-After 退避")),
            401 => failures.push(fail("login_wall", "HTTP 401：需登录")),
            403 => failures.push(fail(
                "forbidden",
                "HTTP 403：WAF/指纹/出口信誉拒绝，或资源真禁",
            )),
            s if s >= 400 => failures.push(fail("http_error", format!("HTTP {s}"))),
            _ => {}
        }
    }
    if is_blank(&r.body) {
        failures.push(fail(
            "empty_shell",
            "正文为空（或仅含空白/零宽字符）：HTTP 200 不算成",
        ));
    } else {
        let norm = normalize_text(&r.body);
        let joined = join_spaced_letters(&norm);
        let compact: String = joined.chars().filter(|c| !c.is_whitespace()).collect();
        if any_marker(&norm, CAPTCHA_MARKERS)
            || any_marker(&joined, CAPTCHA_MARKERS)
            || any_marker(&compact, CAPTCHA_MARKERS)
        {
            failures.push(fail(
                "captcha",
                "正文含验证码/人机验证特征：站点意志，停表交人工/正门",
            ));
        }
        if any_marker(&norm, LOGIN_MARKERS)
            || any_marker(&joined, LOGIN_MARKERS)
            || any_marker(&compact, LOGIN_MARKERS)
        {
            failures.push(fail("login_wall", "正文含登录页特征"));
        }
        if any_marker(&norm, REFUSAL_MARKERS)
            || any_marker(&joined, REFUSAL_MARKERS)
            || any_marker(&compact, REFUSAL_MARKERS)
        {
            failures.push(fail("explicit_refusal", "站点明示拒绝自动化访问"));
        }
    }
    for f in &r.required_fields {
        if field_empty(r.fields.get(f)) {
            failures.push(fail("fields_missing", format!("必需字段缺失或为空: {f}")));
        }
    }
    for q in &r.qualifiers {
        if !q.is_empty() && !r.body.contains(q.as_str()) {
            failures.push(fail("qualifier_lost", format!("限定词丢失: {q}")));
        }
    }
    let mut need_valid = true;
    if let Some(n) = r.need.as_deref() {
        if !NEEDS.contains(&n) {
            need_valid = false;
            failures.push(fail(
                "invalid_need",
                format!("need 取值非法: {n:?}（允许值: {}）", NEEDS.join(", ")),
            ));
        }
    }
    if need_valid && r.need.as_deref() == Some("live_state") {
        if let Some(k) = r.source_kind.as_deref() {
            let kn = normalize_text(k).trim().to_string();
            if STALE_SOURCE_KINDS.contains(&kn.as_str()) {
                failures.push(fail(
                    "stale_live_state",
                    format!("实时状态来自 {k}：搜索摘要/缓存页不建立当前价、库存、账号状态"),
                ));
            } else if !LIVE_SOURCE_KINDS.contains(&kn.as_str()) {
                failures.push(fail(
                    "unknown_source_kind",
                    format!(
                        "实时状态的 source_kind 未知: {k:?}（实时来源: {}；过期来源: {}）",
                        LIVE_SOURCE_KINDS.join(", "),
                        STALE_SOURCE_KINDS.join(", ")
                    ),
                ));
            }
        }
    }
    Acceptance {
        accepted: failures.is_empty(),
        failures,
        rule: "抓取结果须回读核验（正文非空/字段齐/限定词不丢）才算成，HTTP 200 不算成".into(),
    }
}
