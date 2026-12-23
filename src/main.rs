//! fetchtree command-line interface.

use fetchtree::acceptance::{accept, FetchResult};
use fetchtree::dashboard::write_dashboard;
use fetchtree::decision::{decide, Channel, DecisionRequest, ANTI_BOT, NEEDS};
use fetchtree::gate::check_taskbook;
use fetchtree::health::{run_health, HealthOptions, Probe};
use fetchtree::ledger::{evaluate_ledger, Attempt};
use fetchtree::platforms::builtin_platforms;
use fetchtree::recipes::{builtin_recipes, Library};
use fetchtree::rejection::{judge_rejection, signals};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "fetchtree — data-acquisition decision tree, recipe library, carry gate and offline health dashboard

USAGE:
  fetchtree <command> [options]

COMMANDS:
  decide      Pick primary channel, fallbacks, stop conditions and recipes for a request
              [--url U] [--need N] [--pages N] [--anti-bot A] [--has-api] [--api-covers]
              [--requires-login] [--requires-js] [--own-account] [--write-action]
              [--json '{...}'] [--explain]
  signal      Judge a rejection signal: fetchtree signal <signal>
  signals     List known rejection signals
  channels    List registered channels and verification status
  recipes     list | show <site> | match <text-or-url>   [--dir D] [--json]
  gate        Check a task book carries registered site recipes: fetchtree gate <taskbook> [--recipes D] [--json]
  accept      Readback acceptance of a fetch result: fetchtree accept <result.json> [--json]
  ledger      Same-method failure ledger: fetchtree ledger <attempts.json> [--json]
  health      Offline health check [--recipes D] [--platforms D] [--probe name=cmd]... [--core name]... [--timeout S] [--json]
  dashboard   Write static offline dashboard: fetchtree dashboard --out DIR [--recipes D] [--platforms D]
  serve       Serve the interactive local workbench (loopback only): fetchtree serve [--bind 127.0.0.1] [--port 8765]
  demo        Write a zero-secret offline demo: fetchtree demo --out DIR
  self-test   Run built-in decision, rejection-table and gate cases [--json]
  needs       List the known need and anti-bot values

EXIT CODES: 0 ok/pass, 1 usage or input error, 2 gate/acceptance/health failure
";

/// Per-subcommand help, printed for `--help` / `-h` before the subcommand does anything.
fn subcommand_help(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "decide" => "fetchtree decide - pick the primary channel, fallbacks, stop conditions and recipes\n\nUSAGE:\n  fetchtree decide [options]\n\nOPTIONS:\n  --url U            Target URL\n  --need N           Need: single_page, structured, search, site_crawl, live_state, own_account, ...\n  --pages N          Page count (negative values are rejected)\n  --anti-bot A       Anti-bot state: none, popup_closeable, login_wall, captcha, ...\n  --has-api          An official API exists\n  --api-covers       The official API covers the need\n  --requires-login   Content requires login\n  --requires-js      Content requires JavaScript\n  --own-account      Own-account data\n  --write-action     Write action\n  --json '{...}'     Full request as JSON; its fields override the flags\n  --explain          Also print the decision summary on stderr\n  -h, --help         Print this help and exit\n\nEXIT CODES: 0 ok, 1 invalid input\n",
        "signal" => "fetchtree signal - judge a rejection signal\n\nUSAGE:\n  fetchtree signal <signal>\n\nARGUMENTS:\n  <signal>           For example 401, 403, 429, captcha, login_wall (see fetchtree signals)\n\nOPTIONS:\n  -h, --help         Print this help and exit\n\nEXIT CODES: 0 ok, 1 unknown signal\n",
        "signals" => "fetchtree signals - list the known rejection signals\n\nUSAGE:\n  fetchtree signals\n\nOPTIONS:\n  -h, --help         Print this help and exit\n\nEXIT CODES: 0 ok\n",
        "channels" => "fetchtree channels - list registered channels and their verification status\n\nUSAGE:\n  fetchtree channels\n\nOPTIONS:\n  -h, --help         Print this help and exit\n\nEXIT CODES: 0 ok\n",
        "needs" => "fetchtree needs - list the known need and anti-bot values\n\nUSAGE:\n  fetchtree needs\n\nOPTIONS:\n  -h, --help         Print this help and exit\n\nEXIT CODES: 0 ok\n",
        "recipes" => "fetchtree recipes - inspect the declarative recipe library\n\nUSAGE:\n  fetchtree recipes list [--dir D] [--json]\n  fetchtree recipes show <site> [--dir D] [--json]\n  fetchtree recipes match <text-or-url> [--dir D] [--json]\n\nOPTIONS:\n  --dir D            Recipe library directory (default: built-in library)\n  --json             Print JSON\n  -h, --help         Print this help and exit\n\nEXIT CODES: 0 ok, 1 usage error, 2 invalid library\n",
        "gate" => "fetchtree gate - check that a task book carries registered site recipes verbatim\n\nUSAGE:\n  fetchtree gate <taskbook> [--recipes D] [--json]\n\nARGUMENTS:\n  <taskbook>         Task book file (Markdown)\n\nOPTIONS:\n  --recipes D        Recipe library directory (default: built-in library; env RECIPE_GATE_DIR)\n  --json             Print JSON\n  -h, --help         Print this help and exit\n\nEXIT CODES: 0 pass, 1 usage or IO error, 2 gate failure\n",
        "accept" => "fetchtree accept - readback acceptance of a fetch result (HTTP 200 is not success)\n\nUSAGE:\n  fetchtree accept <result.json> [--json]\n\nARGUMENTS:\n  <result.json>      Fetch result as JSON\n\nOPTIONS:\n  --json             Accepted for compatibility; the output is always JSON\n  -h, --help         Print this help and exit\n\nEXIT CODES: 0 accepted, 1 usage or IO error, 2 rejected\n",
        "ledger" => "fetchtree ledger - same-method failure ledger (a second failure of the same method requires switching route)\n\nUSAGE:\n  fetchtree ledger <attempts.json> [--json]\n\nARGUMENTS:\n  <attempts.json>    Attempts as a JSON array\n\nOPTIONS:\n  --json             Accepted for compatibility; the output is always JSON\n  -h, --help         Print this help and exit\n\nEXIT CODES: 0 ok, 1 usage or IO error\n",
        "health" => "fetchtree health - offline health check\n\nUSAGE:\n  fetchtree health [options]\n\nOPTIONS:\n  --recipes D        Recipe library directory\n  --platforms D      Platform playbook directory\n  --probe name=cmd   Run a local probe command (repeatable; no shell)\n  --core name        Core file expected to be present (repeatable)\n  --timeout S        Probe timeout in seconds\n  --json             Print JSON\n  -h, --help         Print this help and exit\n\nEXIT CODES: 0 ok, 1 usage error, 2 FAIL\n",
        "dashboard" => "fetchtree dashboard - write the static offline dashboard (index.html and health.json)\n\nUSAGE:\n  fetchtree dashboard [--out DIR] [--recipes D] [--platforms D]\n\nOPTIONS:\n  --out DIR          Output directory (default: fetchtree-dashboard)\n  --recipes D        Recipe library directory\n  --platforms D      Platform playbook directory\n  -h, --help         Print this help and exit, without writing files\n\nEXIT CODES: 0 ok, 1 usage or IO error, 2 health FAIL\n",
        "serve" => "fetchtree serve - serve the interactive local workbench (loopback only, offline)\n\nUSAGE:\n  fetchtree serve [--bind IP] [--port PORT]\n\nOPTIONS:\n  --bind IP          Loopback address to bind (default: 127.0.0.1)\n  --port PORT        TCP port, 0 picks a free port (default: 8765)\n  -h, --help         Print this help and exit, without starting the server\n\nOnly Host headers naming 127.0.0.1, localhost or [::1] are accepted.\n\nEXIT CODES: runs until stopped; 1 bad bind or port\n",
        "demo" => "fetchtree demo - write a zero-secret offline demo (decisions, gate, acceptance, dashboard)\n\nUSAGE:\n  fetchtree demo [--out DIR]\n\nOPTIONS:\n  --out DIR          Output directory (default: fetchtree-demo)\n  -h, --help         Print this help and exit, without writing files\n\nEXIT CODES: 0 ok, 1 usage or IO error\n",
        "self-test" => "fetchtree self-test - run the built-in decision, rejection-table and gate cases\n\nUSAGE:\n  fetchtree self-test [--json]\n\nOPTIONS:\n  --json             Print JSON\n  -h, --help         Print this help and exit\n\nEXIT CODES: 0 all pass, 2 any failure\n",
        _ => return None,
    })
}

/// Dashed help spellings (`--help`, `-h`, `--help=...`, any letter case) are help
/// requests wherever they appear before `--`.
fn is_dashed_help(a: &str) -> bool {
    let l = a.to_ascii_lowercase();
    l == "--help" || l == "-h" || l.starts_with("--help=")
}

/// Bare help spellings (`help`, `-help`, `-help=...`, any letter case).
fn is_bare_help(a: &str) -> bool {
    let l = a.to_ascii_lowercase();
    l == "help" || l == "-help" || l.starts_with("-help=")
}

/// Commands whose positional argument is a file path.
fn positional_is_file(cmd: &str) -> bool {
    matches!(cmd, "gate" | "accept" | "ledger")
}

/// Help rule.
/// - `--help`, `-h` and case variants such as `--HELP` are help requests anywhere
///   before a `--` end-of-options marker.
/// - A bare `help`, `HELP` or `-help` is a help request only when it is not the
///   value of an option that takes a value and not in a positional slot the
///   command accepts.
/// - Exception: in a positional slot of `gate`, `accept` or `ledger`, a bare
///   spelling is treated as the file name when a file with that name exists in
///   the current directory, and as a help request otherwise (so `gate help`
///   checks the task book `help` when it exists).
fn wants_help(cmd: &str, args: &[String]) -> bool {
    let spec = cmd_spec(cmd);
    let honours_dd = spec.as_ref().is_some_and(|s| s.end_of_options);
    let mut positional = 0usize;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--" && honours_dd {
            return false;
        }
        if is_dashed_help(a) {
            return true;
        }
        if let Some(long) = a.strip_prefix("--") {
            let (k, has_eq) = match long.split_once('=') {
                Some((k, _)) => (k, true),
                None => (long, false),
            };
            if !has_eq && spec.as_ref().is_some_and(|s| s.value_opts.contains(&k)) {
                // The next argument is this option's value, never a bare help request.
                i += 2;
                continue;
            }
        } else {
            let slot_ok = spec
                .as_ref()
                .is_some_and(|s| s.max_positional.is_none_or(|m| positional < m));
            positional += 1;
            if is_bare_help(a) {
                if !slot_ok {
                    // Commands without positionals: a bare help is a help request.
                    // Extra positional for a command that takes positionals: not help.
                    return spec.as_ref().is_some_and(|s| s.max_positional == Some(0));
                }
                if !positional_is_file(cmd) {
                    // recipes/signal positionals are not file names: bare help stays help.
                    return true;
                }
                if !std::path::Path::new(a).is_file() {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

struct CmdSpec {
    /// Options that take a value.
    value_opts: &'static [&'static str],
    /// Options that are flags.
    flag_opts: &'static [&'static str],
    /// Maximum number of positional arguments (None = unlimited).
    max_positional: Option<usize>,
    /// Whether `--` ends option parsing (false keeps the reference CLI behaviour).
    end_of_options: bool,
}

fn cmd_spec(cmd: &str) -> Option<CmdSpec> {
    let s = |value_opts: &'static [&'static str],
             flag_opts: &'static [&'static str],
             max_positional: Option<usize>| {
        Some(CmdSpec {
            value_opts,
            flag_opts,
            max_positional,
            end_of_options: cmd != "decide",
        })
    };
    match cmd {
        "decide" => s(
            &["url", "need", "pages", "anti-bot", "json"],
            &[
                "has-api",
                "api-covers",
                "requires-login",
                "requires-js",
                "own-account",
                "write-action",
                "explain",
            ],
            Some(0),
        ),
        "signal" => s(&[], &[], Some(1)),
        "signals" | "channels" | "needs" => s(&[], &[], Some(0)),
        "recipes" => s(&["dir"], &["json"], None),
        "gate" => s(&["recipes"], &["json"], Some(1)),
        "accept" => s(&[], &["json"], Some(1)),
        "ledger" => s(&[], &["json"], Some(1)),
        "health" => s(
            &["recipes", "platforms", "probe", "core", "timeout"],
            &["json"],
            Some(0),
        ),
        "dashboard" => s(&["out", "recipes", "platforms"], &[], Some(0)),
        "serve" => s(&["bind", "port"], &[], Some(0)),
        "demo" => s(&["out"], &[], Some(0)),
        "self-test" => s(&[], &["json"], Some(0)),
        _ => None,
    }
}

/// Reject unknown options and unexpected positional arguments before the
/// subcommand runs, so a typo never starts a server or writes files.
fn validate_args(cmd: &str, raw: &[String]) -> Result<(), String> {
    let Some(spec) = cmd_spec(cmd) else {
        return Ok(());
    };
    let mut positional: Vec<&str> = Vec::new();
    let mut i = 0;
    let mut options_done = false;
    while i < raw.len() {
        let a = &raw[i];
        if a == "--" && spec.end_of_options && !options_done {
            options_done = true;
            i += 1;
            continue;
        }
        if let Some(long) = a.strip_prefix("--").filter(|_| !options_done) {
            let (k, has_eq) = match long.split_once('=') {
                Some((k, _)) => (k, true),
                None => (long, false),
            };
            if spec.value_opts.contains(&k) {
                let value = if has_eq {
                    long.split_once('=').map(|(_, v)| v.to_string())
                } else {
                    i += 1;
                    if i >= raw.len() {
                        return Err(format!("--{k} 需要一个值 / --{k} needs a value"));
                    }
                    raw.get(i).cloned()
                };
                if k == "out" && value.as_deref().is_none_or(|v| v.is_empty()) {
                    return Err("--out 不能为空 / --out must not be empty".into());
                }
            } else if !spec.flag_opts.contains(&k) || has_eq {
                return Err(format!(
                    "未知选项 {a} / unknown option {a}（见 fetchtree {cmd} --help）"
                ));
            }
        } else if a.starts_with('-') && a.len() > 1 && a.parse::<f64>().is_err() {
            return Err(format!(
                "未知选项 {a} / unknown option {a}（见 fetchtree {cmd} --help）"
            ));
        } else {
            positional.push(a);
            let positional = positional.len();
            if spec.max_positional.is_some_and(|m| positional > m) {
                return Err(format!(
                    "多余的参数 {a} / unexpected argument {a}（见 fetchtree {cmd} --help）"
                ));
            }
        }
        i += 1;
    }
    if cmd == "recipes" {
        let allowed = match positional.first().copied().unwrap_or("list") {
            "show" | "match" => 2,
            _ => 1,
        };
        if positional.len() > allowed {
            let extra = positional[allowed];
            return Err(format!(
                "多余的参数 {extra} / unexpected argument {extra}（见 fetchtree recipes --help）"
            ));
        }
    }
    Ok(())
}

/// Remove the first `--` end-of-options marker (outside option values) so the
/// subcommand sees the remaining arguments as positionals.
fn strip_end_of_options(cmd: &str, raw: &[String]) -> Vec<String> {
    if !cmd_spec(cmd).is_some_and(|s| s.end_of_options) {
        return raw.to_vec();
    }
    let spec = cmd_spec(cmd);
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let a = &raw[i];
        if a == "--" {
            out.extend(raw[i + 1..].iter().cloned());
            break;
        }
        out.push(a.clone());
        if let Some(long) = a.strip_prefix("--") {
            if !long.contains('=')
                && spec.as_ref().is_some_and(|s| s.value_opts.contains(&long))
                && i + 1 < raw.len()
            {
                out.push(raw[i + 1].clone());
                i += 1;
            }
        }
        i += 1;
    }
    out
}

struct Args {
    positional: Vec<String>,
    opts: Vec<(String, Option<String>)>,
}

impl Args {
    fn parse(raw: &[String], value_opts: &[&str]) -> Result<Args, String> {
        let mut a = Args {
            positional: vec![],
            opts: vec![],
        };
        let mut i = 0;
        while i < raw.len() {
            let s = &raw[i];
            if let Some(long) = s.strip_prefix("--") {
                let (k, v) = match long.split_once('=') {
                    Some((k, v)) => (k.to_string(), Some(v.to_string())),
                    None => (long.to_string(), None),
                };
                if value_opts.contains(&k.as_str()) && v.is_none() {
                    i += 1;
                    let val = raw.get(i).ok_or_else(|| format!("--{k} 需要一个值"))?;
                    a.opts.push((k, Some(val.clone())));
                } else {
                    a.opts.push((k, v));
                }
            } else {
                a.positional.push(s.clone());
            }
            i += 1;
        }
        Ok(a)
    }
    fn flag(&self, k: &str) -> bool {
        self.opts.iter().any(|(o, _)| o == k)
    }
    fn value(&self, k: &str) -> Option<&str> {
        self.opts
            .iter()
            .rev()
            .find(|(o, _)| o == k)
            .and_then(|(_, v)| v.as_deref())
    }
    fn values(&self, k: &str) -> Vec<&str> {
        self.opts
            .iter()
            .filter(|(o, _)| o == k)
            .filter_map(|(_, v)| v.as_deref())
            .collect()
    }
    fn check_known(&self, known: &[&str]) -> Result<(), String> {
        for (k, _) in &self.opts {
            if k == "json" && known.contains(&"json") {
                continue;
            }
            if !known.contains(&k.as_str()) && k != "help" {
                return Err(format!("未知选项 --{k}"));
            }
        }
        Ok(())
    }
}

fn print_json<T: serde::Serialize>(v: &T) {
    println!(
        "{}",
        serde_json::to_string_pretty(v).unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"))
    );
}

fn err(msg: impl AsRef<str>) -> u8 {
    eprintln!("error: {}", msg.as_ref());
    1
}

fn load_recipes(dir: Option<&str>) -> Library {
    let d = dir.map(str::to_string).or_else(|| {
        std::env::var("RECIPE_GATE_DIR")
            .ok()
            .filter(|s| !s.is_empty())
    });
    match d {
        Some(d) => Library::load_dir(Path::new(&d)),
        None => builtin_recipes(),
    }
}

fn read_file(p: &str) -> Result<String, String> {
    std::fs::read_to_string(p).map_err(|e| format!("无法读取 {p}: {e}"))
}

fn cmd_decide(raw: &[String]) -> u8 {
    let value_opts = ["url", "need", "pages", "anti-bot", "json"];
    let a = match Args::parse(raw, &value_opts) {
        Ok(a) => a,
        Err(e) => return err(e),
    };
    let known = [
        "url",
        "need",
        "pages",
        "anti-bot",
        "has-api",
        "api-covers",
        "requires-login",
        "requires-js",
        "own-account",
        "write-action",
        "json",
        "explain",
    ];
    if let Err(e) = a.check_known(&known) {
        return err(e);
    }
    if a.flag("help") {
        println!("{HELP}");
        return 0;
    }
    let pages = match a.value("pages") {
        Some(p) => match p.parse::<i64>() {
            Ok(n) => n,
            Err(_) => return err(format!("--pages 须为整数，收到 {p:?}")),
        },
        None => 1,
    };
    let has_api = a.flag("has-api");
    let mut req = DecisionRequest {
        url: a.value("url").unwrap_or("").to_string(),
        need: a.value("need").unwrap_or("single_page").to_string(),
        pages,
        anti_bot: a.value("anti-bot").unwrap_or("none").to_string(),
        has_api,
        api_covers: Some(a.flag("api-covers") || has_api),
        requires_login: a.flag("requires-login"),
        requires_js: a.flag("requires-js"),
        own_account: a.flag("own-account"),
        write_action: a.flag("write-action"),
    };
    if let Some(j) = a.value("json") {
        let v: serde_json::Value = match serde_json::from_str(j) {
            Ok(v) => v,
            Err(e) => return err(format!("--json 不是合法 JSON: {e}")),
        };
        let obj = match v.as_object() {
            Some(o) => o.clone(),
            None => return err("--json 须为 JSON 对象"),
        };
        let mut base = serde_json::to_value(&req).unwrap_or_default();
        if let Some(b) = base.as_object_mut() {
            for (k, val) in obj {
                b.insert(k, val);
            }
        }
        req = match serde_json::from_value(base) {
            Ok(r) => r,
            Err(e) => return err(format!("--json 字段非法: {e}")),
        };
    }
    match decide(&req) {
        Ok(d) => {
            print_json(&d);
            if a.flag("explain") {
                eprintln!(
                    "主通道={} 降级={:?} 理由={}",
                    d.primary.as_str(),
                    d.fallbacks.iter().map(|c| c.as_str()).collect::<Vec<_>>(),
                    d.rationale.join("；")
                );
            }
            0
        }
        Err(e) => err(e.to_string()),
    }
}

fn cmd_signal(raw: &[String]) -> u8 {
    let Some(sig) = raw.first() else {
        return err("用法: fetchtree signal <signal>");
    };
    match judge_rejection(sig) {
        Ok(j) => {
            print_json(&j);
            0
        }
        Err(e) => err(e),
    }
}

fn cmd_recipes(raw: &[String]) -> u8 {
    let a = match Args::parse(raw, &["dir"]) {
        Ok(a) => a,
        Err(e) => return err(e),
    };
    if let Err(e) = a.check_known(&["dir", "json"]) {
        return err(e);
    }
    let lib = load_recipes(a.value("dir"));
    if lib.recipes.is_empty() {
        for e in &lib.errors {
            eprintln!("FAIL {e}");
        }
        return 2;
    }
    let platforms = builtin_platforms().unwrap_or_default();
    match a.positional.first().map(String::as_str).unwrap_or("list") {
        "list" => {
            if a.flag("json") {
                let rows: Vec<_> = lib
                    .recipes
                    .iter()
                    .map(|r| {
                        let p = platforms.iter().find(|p| p.site == r.site);
                        serde_json::json!({"site": r.site, "aliases": r.aliases, "carry_lines": r.lines.len(), "status": p.map(|p| p.status.clone()), "file": r.file})
                    })
                    .collect();
                print_json(&rows);
            } else {
                println!("配方库 {}: {} 站", lib.source, lib.recipes.len());
                for r in &lib.recipes {
                    let st = platforms
                        .iter()
                        .find(|p| p.site == r.site)
                        .map(|p| p.status.as_str())
                        .unwrap_or("-");
                    println!(
                        "  {:<12} {:<20} aliases={} 随书行={} status={}",
                        r.site,
                        r.file,
                        r.aliases.join(","),
                        r.lines.len(),
                        st
                    );
                }
            }
            if lib.errors.is_empty() {
                0
            } else {
                for e in &lib.errors {
                    eprintln!("FAIL {e}");
                }
                2
            }
        }
        "show" => {
            let Some(site) = a.positional.get(1) else {
                return err("用法: fetchtree recipes show <site>");
            };
            let Some(r) = lib.find_site(site) else {
                return err(format!("未知站点 {site:?}"));
            };
            if a.flag("json") {
                let p = platforms.iter().find(|p| p.site == r.site);
                print_json(&serde_json::json!({"recipe": r, "platform": p}));
            } else {
                println!("site: {}\naliases: {}", r.site, r.aliases.join(", "));
                println!("随书行:");
                for l in &r.lines {
                    println!("  - {l}");
                }
                if let Some(p) = platforms.iter().find(|p| p.site == r.site) {
                    println!("status: {} — {}", p.status, p.status_note);
                    println!("通道顺序:");
                    for (i, c) in p.channel_order.iter().enumerate() {
                        println!("  {}. {c}", i + 1);
                    }
                    if !p.commands.is_empty() {
                        println!("命令与参数:");
                        for c in &p.commands {
                            println!("  - {c}");
                        }
                    }
                    if !p.observations.is_empty() {
                        println!("源记录实测:");
                        for o in &p.observations {
                            println!("  - [{}] {}: {}", o.date, o.result, o.detail);
                        }
                    }
                    if !p.rejections.is_empty() {
                        println!("被拒判读:");
                        for x in &p.rejections {
                            println!("  - {} | {} | {}", x.signal, x.verdict, x.next);
                        }
                    }
                    println!("合规: {}", p.compliance.join("；"));
                }
            }
            0
        }
        "match" => {
            let Some(text) = a.positional.get(1) else {
                return err("用法: fetchtree recipes match <text-or-url>");
            };
            let hits = lib.matching(text);
            if a.flag("json") {
                print_json(&hits);
            } else if hits.is_empty() {
                println!("无站点配方命中。通用停表：遇弹窗先分类（可关→处置，硬墙→停）；验证码/登录墙/风控试一次即停回报。");
            } else {
                for r in hits {
                    println!("## 站点配方 — {}", r.site);
                    for l in &r.lines {
                        println!("- {l}");
                    }
                }
            }
            0
        }
        other => err(format!("未知 recipes 子命令 {other:?}")),
    }
}

fn cmd_gate(raw: &[String]) -> u8 {
    let a = match Args::parse(raw, &["recipes"]) {
        Ok(a) => a,
        Err(e) => return err(e),
    };
    if let Err(e) = a.check_known(&["recipes", "json"]) {
        return err(e);
    }
    let Some(tb) = a.positional.first() else {
        return err("用法: fetchtree gate <taskbook> [--recipes D]");
    };
    let lib = load_recipes(a.value("recipes"));
    if lib.recipes.is_empty() {
        if a.flag("json") {
            print_json(
                &serde_json::json!({"pass": false, "failures": lib.errors, "reason": "单源缺失，未审不假绿"}),
            );
        } else {
            for e in &lib.errors {
                println!("FAIL {e}");
            }
            println!("RECIPE-GATE FAIL 单源缺失，未审不假绿");
        }
        return 2;
    }
    let text = match read_file(tb) {
        Ok(t) => t,
        Err(e) => return err(e),
    };
    let missing = check_taskbook(&text, &lib);
    let pass = missing.is_empty();
    if a.flag("json") {
        print_json(
            &serde_json::json!({"pass": pass, "failures": missing, "recipes_source": lib.source, "sites": lib.recipes.iter().map(|r| &r.site).collect::<Vec<_>>()}),
        );
    } else {
        println!(
            "配方库单源 {}: {} 站 {:?}",
            lib.source,
            lib.recipes.len(),
            lib.recipes.iter().map(|r| &r.site).collect::<Vec<_>>()
        );
        for m in &missing {
            println!("  FAIL {m}");
        }
        println!(
            "RECIPE-GATE {}",
            if pass {
                "OK 涉及站点配方已随书".to_string()
            } else {
                format!("FAIL {}", missing.len())
            }
        );
    }
    if pass {
        0
    } else {
        2
    }
}

fn cmd_accept(raw: &[String]) -> u8 {
    let a = match Args::parse(raw, &[]) {
        Ok(a) => a,
        Err(e) => return err(e),
    };
    let Some(p) = a.positional.first() else {
        return err("用法: fetchtree accept <result.json>");
    };
    let text = match read_file(p) {
        Ok(t) => t,
        Err(e) => return err(e),
    };
    let r: FetchResult = match serde_json::from_str(&text) {
        Ok(r) => r,
        Err(e) => return err(format!("结果文件不是合法的结果 JSON: {e}")),
    };
    let acc = accept(&r);
    print_json(&acc);
    if acc.accepted {
        0
    } else {
        2
    }
}

fn cmd_ledger(raw: &[String]) -> u8 {
    let filtered: Vec<String> = raw.iter().filter(|a| *a != "--json").cloned().collect();
    let raw = &filtered[..];
    let Some(p) = raw.first() else {
        return err("用法: fetchtree ledger <attempts.json>");
    };
    let text = match read_file(p) {
        Ok(t) => t,
        Err(e) => return err(e),
    };
    let attempts: Vec<Attempt> = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => return err(format!("账本不是合法 JSON: {e}")),
    };
    print_json(&evaluate_ledger(&attempts));
    0
}

fn health_opts(a: &Args) -> Result<HealthOptions, String> {
    let mut o = HealthOptions {
        recipes_dir: a.value("recipes").map(PathBuf::from),
        platforms_dir: a.value("platforms").map(PathBuf::from),
        probes: vec![],
    };
    let cores = a.values("core");
    let timeout: u64 = match a.value("timeout") {
        Some(t) => t
            .parse()
            .map_err(|_| format!("--timeout 须为整数，收到 {t:?}"))?,
        None => 30,
    };
    for p in a.values("probe") {
        let (name, cmd) = p
            .split_once('=')
            .ok_or_else(|| format!("--probe 须为 name=cmd，收到 {p:?}"))?;
        o.probes.push(Probe {
            name: name.to_string(),
            command: cmd.to_string(),
            core: cores.contains(&name),
            timeout_secs: timeout,
        });
    }
    Ok(o)
}

fn cmd_health(raw: &[String]) -> u8 {
    let a = match Args::parse(raw, &["recipes", "platforms", "probe", "core", "timeout"]) {
        Ok(a) => a,
        Err(e) => return err(e),
    };
    if let Err(e) = a.check_known(&["recipes", "platforms", "probe", "core", "timeout", "json"]) {
        return err(e);
    }
    let o = match health_opts(&a) {
        Ok(o) => o,
        Err(e) => return err(e),
    };
    let rep = run_health(&o);
    if a.flag("json") {
        print_json(&rep);
    } else {
        for i in &rep.items {
            println!("{:<4} {}: {}", i.status, i.name, i.detail);
        }
        println!(
            "汇总 PASS={} WARN={} FAIL={}（WARN=未验通道，不假绿）",
            rep.counts.pass, rep.counts.warn, rep.counts.fail
        );
    }
    if rep.counts.fail > 0 {
        2
    } else {
        0
    }
}

fn cmd_dashboard(raw: &[String]) -> u8 {
    let a = match Args::parse(raw, &["out", "recipes", "platforms"]) {
        Ok(a) => a,
        Err(e) => return err(e),
    };
    if let Err(e) = a.check_known(&["out", "recipes", "platforms"]) {
        return err(e);
    }
    let out = a.value("out").unwrap_or("fetchtree-dashboard");
    let opts = HealthOptions {
        recipes_dir: a.value("recipes").map(PathBuf::from),
        platforms_dir: a.value("platforms").map(PathBuf::from),
        probes: vec![],
    };
    match write_dashboard(Path::new(out), &opts) {
        Ok(d) => {
            println!("dashboard: {}", d.html.display());
            println!("data: {}", d.json.display());
            if d.health.counts.fail > 0 {
                2
            } else {
                0
            }
        }
        Err(e) => err(e),
    }
}

fn cmd_self_test(raw: &[String]) -> u8 {
    use fetchtree::selftest::*;
    let json = raw.iter().any(|a| a == "--json");
    let d = decision_cases();
    let df = d.iter().filter(|c| !c.pass).count();
    let table: Vec<_> = signals();
    let tf = table
        .iter()
        .filter(|s| {
            judge_rejection(s)
                .map(|j| !j.next.verified() || j.forbidden.is_empty())
                .unwrap_or(true)
        })
        .count();
    let g = gate_cases();
    let gf = g.iter().filter(|c| !c.1).count();
    let unverified_ok = d.iter().all(|c| c.primary.is_some_and(|p| p.verified()));
    if json {
        print_json(
            &serde_json::json!({"decision": d, "gate": g.iter().map(|c| serde_json::json!({"name": c.0, "pass": c.1})).collect::<Vec<_>>(), "rejection_table_failures": tf}),
        );
    } else {
        for c in &d {
            println!(
                "{} {}: primary={} want={}",
                if c.pass { "PASS" } else { "FAIL" },
                c.name,
                c.primary.map(|p| p.as_str()).unwrap_or("-"),
                c.want.as_str()
            );
        }
        for (n, ok) in &g {
            println!("{} {n}", if *ok { "PASS" } else { "FAIL" });
        }
        println!(
            "{} 未验通道永不作主通道",
            if unverified_ok { "PASS" } else { "FAIL" }
        );
        println!("rejection-table: {}/{} pass", table.len() - tf, table.len());
        println!("gate: {}/{} pass", g.len() - gf, g.len());
        println!("self-test: {}/{} pass", d.len() - df, d.len());
    }
    if df + tf + gf == 0 && unverified_ok {
        0
    } else {
        2
    }
}

fn cmd_demo(raw: &[String]) -> u8 {
    let a = match Args::parse(raw, &["out"]) {
        Ok(a) => a,
        Err(e) => return err(e),
    };
    let out = PathBuf::from(a.value("out").unwrap_or("fetchtree-demo"));
    if let Err(e) = std::fs::create_dir_all(out.join("inputs")) {
        return err(e.to_string());
    }
    let w =
        |p: PathBuf, s: String| std::fs::write(&p, s).map_err(|e| format!("{}: {e}", p.display()));
    let res: Result<(), String> = (|| {
        // decisions
        let mut decisions = vec![];
        for (name, v) in fetchtree::dashboard::example_requests() {
            let req: DecisionRequest = serde_json::from_value(v).map_err(|e| e.to_string())?;
            decisions.push(serde_json::json!({"scenario": name, "decision": decide(&req).map_err(|e| e.to_string())?}));
        }
        w(
            out.join("decisions.json"),
            serde_json::to_string_pretty(&decisions).map_err(|e| e.to_string())? + "\n",
        )?;

        // gate fixtures
        let lib = builtin_recipes();
        let pa = lib
            .find_site("platform-a")
            .ok_or("platform-a recipe missing")?;
        let carry: String = pa.lines.iter().fold(String::new(), |mut acc, l| {
            acc.push_str(l);
            acc.push('\n');
            acc
        });
        let green = format!(
            "# 任务书：<PLATFORM>核查\n## 目标\n浏览器打开<PLATFORM>核查弹窗\n## 站点配方\n{carry}"
        );
        let red = "# 任务书：<PLATFORM>核查\n## 目标\n浏览器打开<PLATFORM>核查弹窗\n## 站点配方\n弹窗出来多点几次关闭按钮就行。\n".to_string();
        w(out.join("inputs/taskbook-green.md"), green.clone())?;
        w(out.join("inputs/taskbook-red.md"), red.clone())?;
        let g = serde_json::json!({
            "green": {"failures": check_taskbook(&green, &lib)},
            "red_paraphrase": {"failures": check_taskbook(&red, &lib)},
        });
        w(
            out.join("gate.json"),
            serde_json::to_string_pretty(&g).map_err(|e| e.to_string())? + "\n",
        )?;

        // acceptance fixtures
        let samples = vec![
            (
                "complete",
                serde_json::json!({"status": 200, "body": "Widget 价格 USD 12.00 有货", "required_fields": ["price"], "fields": {"price": "12.00"}, "qualifiers": ["USD"]}),
            ),
            ("empty_200", serde_json::json!({"status": 200, "body": ""})),
            (
                "captcha_200",
                serde_json::json!({"status": 200, "body": "Please complete the CAPTCHA"}),
            ),
            (
                "explicit_refusal",
                serde_json::json!({"status": 200, "body": "Continued access by an unauthorized AI agent violates Amazon's Conditions of Use"}),
            ),
            (
                "live_state_from_cache",
                serde_json::json!({"status": 200, "body": "price 12", "need": "live_state", "source_kind": "cache"}),
            ),
        ];
        let mut accs = vec![];
        for (n, v) in samples {
            w(
                out.join(format!("inputs/result-{n}.json")),
                serde_json::to_string_pretty(&v).map_err(|e| e.to_string())? + "\n",
            )?;
            let r: FetchResult = serde_json::from_value(v).map_err(|e| e.to_string())?;
            accs.push(serde_json::json!({"sample": n, "acceptance": accept(&r)}));
        }
        w(
            out.join("acceptance.json"),
            serde_json::to_string_pretty(&accs).map_err(|e| e.to_string())? + "\n",
        )?;
        write_dashboard(&out.join("dashboard"), &HealthOptions::default())
            .map_err(|e| e.to_string())?;
        Ok(())
    })();
    match res {
        Ok(()) => {
            println!("demo written to {}", out.display());
            println!("open {}", out.join("dashboard/index.html").display());
            0
        }
        Err(e) => err(e),
    }
}

fn cmd_serve(raw: &[String]) -> u8 {
    let a = match Args::parse(raw, &["bind", "port"]) {
        Ok(a) => a,
        Err(e) => return err(e),
    };
    if let Err(e) = a.check_known(&["bind", "port"]) {
        return err(e);
    }
    let port = match a.value("port") {
        Some(p) => match p.parse::<u16>() {
            Ok(n) => n,
            Err(_) => return err(format!("--port 须为 0-65535 的整数，收到 {p:?}")),
        },
        None => 8765,
    };
    match fetchtree::workbench::serve(a.value("bind").unwrap_or("127.0.0.1"), port) {
        Ok(()) => 0,
        Err(e) => err(e),
    }
}

fn run() -> u8 {
    let mut argv: Vec<String> = Vec::new();
    for a in std::env::args_os().skip(1) {
        match a.into_string() {
            Ok(s) => argv.push(s),
            Err(bad) => {
                return err(format!(
                    "命令行参数不是合法 UTF-8 / argument is not valid UTF-8: {:?}（见 fetchtree --help）",
                    bad.to_string_lossy()
                ))
            }
        }
    }
    let Some(cmd) = argv.first() else {
        println!("{HELP}");
        return 0;
    };
    let rest = &argv[1..];
    if wants_help(cmd, rest) {
        if let Some(h) = subcommand_help(cmd) {
            print!("{h}");
            return 0;
        }
    }
    if let Err(e) = validate_args(cmd, rest) {
        return err(e);
    }
    let stripped = strip_end_of_options(cmd, rest);
    let rest = &stripped[..];
    match cmd.as_str() {
        "-h" | "--help" | "help" => {
            println!("{HELP}");
            0
        }
        "-V" | "--version" | "version" => {
            println!("fetchtree {}", fetchtree::VERSION);
            0
        }
        "decide" => cmd_decide(rest),
        "signal" => cmd_signal(rest),
        "signals" => {
            print_json(&signals());
            0
        }
        "channels" => {
            let rows: Vec<_> = Channel::ALL.iter().map(|c| serde_json::json!({"channel": c.as_str(), "verified": c.verified(), "desc": c.desc()})).collect();
            print_json(&rows);
            0
        }
        "recipes" => cmd_recipes(rest),
        "gate" => cmd_gate(rest),
        "accept" => cmd_accept(rest),
        "ledger" => cmd_ledger(rest),
        "health" => cmd_health(rest),
        "dashboard" => cmd_dashboard(rest),
        "serve" => cmd_serve(rest),
        "demo" => cmd_demo(rest),
        "self-test" => cmd_self_test(rest),
        "needs" => {
            print_json(&serde_json::json!({"needs": NEEDS, "anti_bot": ANTI_BOT}));
            0
        }
        other => err(format!("未知命令 {other:?}（见 fetchtree --help）")),
    }
}

fn main() -> ExitCode {
    ExitCode::from(run())
}
