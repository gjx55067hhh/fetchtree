<p align="center"><img src="assets/banner.png" alt="FetchTree banner" width="100%"></p>

# FetchTree

**A local decision engine for data acquisition.** FetchTree turns a request's traits
into a channel decision, judges rejection signals, keeps a declarative per-site recipe
library, mechanically checks that a task book carries the registered recipe verbatim,
verifies that a fetch result is actually complete, and renders an offline health dashboard.

[中文文档](README.zh-CN.md)

- Single static Rust binary, no runtime, **no network I/O**.
- Stores **no cookies, credentials or login state**.
- Does **not** bypass anti-bot systems, solve captchas, spoof fingerprints or rotate proxies.
  Captchas, login walls and explicit refusals route to *stop / human takeover / official channel*.

## Why

Scraping failures are rarely "the site is down". They are usually a wrong channel
(an empty JavaScript shell read as static HTML), a misread signal (a closeable popup
treated as a login wall), or a "success" that is really an empty page. FetchTree encodes
these rules as an executable decision tree with stop conditions, so an agent or a person
gets the same answer every time and can audit why.

## Install

Requires Rust 1.85 or newer.

```bash
git clone <repository-url> fetchtree
cd fetchtree
cargo install --path . --locked
fetchtree --version
```

Or build without installing: `cargo build --release` then `./target/release/fetchtree --help`.

## Quick start

```bash
# Which channel should fetch this X post?
fetchtree decide --url https://x.com/a/status/1

# Whole-site crawl, 200 pages
fetchtree decide --need site_crawl --pages 200

# Full request as JSON (overrides flags)
fetchtree decide --json '{"need":"single_page","requires_js":true}'

# What does a 429 mean, and what must not be done?
fetchtree signal 429

# Which recipe applies to this URL? (prints the verbatim carry lines)
fetchtree recipes match https://www.bilibili.com/video/BV1

# Does this task book carry the registered recipe verbatim?
fetchtree gate taskbook.md

# Is this fetch result actually complete? ("HTTP 200 is not success")
fetchtree accept result.json

# Offline health check and static dashboard
fetchtree health
fetchtree dashboard --out ./dashboard     # open dashboard/index.html

# Interactive local workbench (loopback only, offline, zero-secret)
# decide a request, run the recipe gate on a pasted/loaded task book,
# submit a fetch result for acceptance, and view health
fetchtree serve                           # http://127.0.0.1:8765/  (--port 0 = random port)

# Zero-secret offline demo: decisions, gate, acceptance and dashboard
fetchtree demo --out ./demo
```

## Commands

| Command | Purpose | Exit codes |
|---|---|---|
| `decide` | primary channel, fallbacks, stop conditions, recipes, rationale | 0, 1 invalid input |
| `signal <s>` / `signals` | rejection verdict / list signals | 0, 1 unknown signal |
| `channels` | channel registry with verification flags | 0 |
| `recipes list\|show <site>\|match <text>` | recipe library (`--dir` to override) | 0, 1, 2 invalid library |
| `gate <taskbook>` | recipe carry gate (`--recipes DIR`, env `RECIPE_GATE_DIR`) | 0 pass, 2 fail, 1 IO |
| `accept <result.json>` | readback acceptance | 0 accepted, 2 rejected, 1 IO |
| `ledger <attempts.json>` | same-method failure ledger (2nd failure ⇒ switch route) | 0, 1 |
| `health` | offline health; optional `--probe name=cmd`, `--core name` | 0, 2 FAIL |
| `dashboard --out DIR` | static offline HTML + JSON | 0, 2 |
| `serve` | interactive local workbench on loopback (`--bind 127.0.0.1`, `--port 8765`); only `Host` values `127.0.0.1`, `localhost`, `[::1]` (optional port) are accepted, others get 403 | runs until stopped, 1 bad bind/port |
| `demo --out DIR` | offline demo | 0 |
| `self-test` | built-in decision (16), rejection (13) and gate (8) cases | 0, 2 |

All commands accept `--json` where structured output differs from the default. Arguments that are not valid UTF-8 are rejected with exit code 1.

`fetchtree --help` lists all commands. Every subcommand accepts `--help` or `-h` (anywhere among its arguments), prints its own help and exits 0 without running, starting a server or writing files. Case variants such as `--HELP` are treated as help too. Help rule: `--help`, `-h` and case variants such as `--HELP` are help requests anywhere before a `--` marker. A bare `help`, `HELP` or `-help` is a help request only when it is not an option value and not in a positional slot the command accepts. Exception: for `gate`, `accept` and `ledger`, whose positional argument is a file, a bare spelling in that slot is read as the file when a file with that name exists, and as help otherwise; so `gate help` checks the task book `help` if it exists and prints help if it does not. Note: when `gate help` prints help because no file named `help` exists, the file is actually missing; use `gate ./help` or `gate -- help` to get the file error. For `recipes` and `signal`, whose positionals are not file names, a bare spelling in the positional slot is still help. `--` ends option parsing for every command except `decide`, which keeps the reference CLI behaviour; arguments after `--` are positionals, so `gate -- help` reads the file `help`. Unknown options, and unexpected positional arguments for commands that take none, are usage errors (exit 1) and never start a server or write files. `fetchtree <command> --help` shows that command's options and exit codes.

`api_covers` default: in the library, the workbench API and `decide --json` input read by
those, an omitted `api_covers` defaults to the value of `has_api`. The `decide` CLI
keeps the reference CLI behaviour instead: it builds the request from flags first, where
`api_covers` is true only with `--api-covers` or `--has-api`, and a `--json` object only
overrides the fields it contains. So `fetchtree decide --json '{"need":"structured","has_api":true}'`
routes as `api_covers=false` (`firecrawl_local`), while the same object sent to the library
or `POST /api/decide` routes as `api_covers=true` (`official_api_connector`). Pass
`"api_covers"` explicitly in CLI `--json` input when it matters; the workbench UI always does.

Decision recipe pointers (`file#anchor`) resolve to files shipped in this repository: site recipes in `recipes/` (anchors are explicit `<a id="...">` markers) and general recipes in `docs/general-recipes.md`.

## Decision tree

Priority order (identical to the reference implementation):

1. **Captcha encountered** → stop, human takeover or official API. Never solve or retry around it.
2. **Own-account data, write action or login-only content** → logged-in browser or official connector.
3. **X public content** → FxEmbed mirror; never scrape x.com directly.
4. **platform-a closeable popup** → browser task with the popup recipe; uncloseable ⇒ login wall.
5. **Official API present and covering** → API first, keep UI fallback.
6. **Live state** (price, stock, account state) → live page or connector, never search snippets.
7. **Search / discovery** → search first, then trace back to the primary source.
8. **Site crawl or more than 20 pages** → local crawler, with rate limits and page caps.
9. **Interactive** → browser task.
10. **JS single page** → headless renderer; **structured** → local extractor; otherwise text fetch.

Unverified channels are never chosen as primary.

## Recipe library

Seven platforms from the source playbooks: `amazon`, `bilibili`, `platform-a`, `wechat`,
`x`, `xiaohongshu`, `youtube`.

- `recipes/<site>.md` — single source of the lines a task book must carry verbatim.
- `platforms/<site>.toml` — declarative playbook: channel order, commands, dated recorded
  observations, rejection readings, compliance notes, and an evidence status
  (`verified`, `present_unverified`, `unverified`).

`health` fails if the two drift apart. Status reflects recorded evidence in the source
playbooks; FetchTree does not probe platforms live.

<p align="center"><img src="assets/chart-platform-status.png" alt="Platform evidence status" width="90%"></p>

## Recipe carry gate

If a task book mentions any alias of a registered site, it must contain a `## 站点配方`
section with every carry line of that site, verbatim after whitespace normalisation.
Alias matching ignores case, invisible characters and HTML entities, and treats the
ideographic full stop `。` as `.` (so `X。com` is caught); this is stricter than the
reference gate.
Writing "无在册站点配方" for a registered site fails. A missing library makes the
standalone gate fail instead of passing silently.

## Result acceptance

```json
{"status": 200, "body": "Widget price USD 12.00", "required_fields": ["price"],
 "fields": {"price": "12.00"}, "qualifiers": ["USD"], "need": "live_state", "source_kind": "live_page"}
```

Before matching, the body is normalised: HTML entities (numeric and common named) are
decoded, invisible/format characters are removed, full-width ASCII is folded, and
Cyrillic/Greek look-alike letters are folded to Latin; letter-spaced spellings such as
`c a p t c h a` or `c.a.p.t.c.h.a` are joined. Challenge phrases such as "Press & Hold",
"Slide right to complete the puzzle", "Pardon Our Interruption" and `cf-turnstile`, and the
login phrase "登录后查看全部内容", are recognised.

Rejects empty bodies, captcha / login / explicit-refusal pages, missing or empty required
fields, lost qualifiers, live-state needs served from search snippets or caches, and HTTP
401/403/429/other errors, each with a failure class.

## Dashboard

<p align="center"><img src="assets/dashboard-preview.png" alt="FetchTree dashboard" width="80%"></p>

Static HTML and JSON, generated locally, no external assets, works from `file://`.

## Verification

<p align="center"><img src="assets/chart-parity.png" alt="Parity with the source implementation" width="90%"></p>

How to read the parity chart: the decision bar shows **routing mismatches: 0** over 57,600
inputs. Decision *text* agrees (0 mismatches) **only after** the documented wording
neutralisations, which include stripping the trailing policy-source citation from
**11,136** source `forbidden` lines; without that stripping the text differs in those
11,136 cases (all in `forbidden`), while routing is unaffected. The recipe-gate bar
shows 0 mismatches over 2,657 task books.

The committed demo output in `docs/demo-output/` is generated by `fetchtree demo`;
`cargo test` regenerates it into a temporary directory and fails if any committed file
differs from the binary's output (demo generation is deterministic: no timestamps).

<p align="center"><img src="assets/chart-performance.png" alt="Measured CLI latency" width="90%"></p>

See [FINAL_RELEASE_SPEC.md](FINAL_RELEASE_SPEC.md) for measured results, coverage,
documented deviations and known limitations.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## License

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option.

Use FetchTree only for data you are allowed to access, and respect robots.txt and site terms.
