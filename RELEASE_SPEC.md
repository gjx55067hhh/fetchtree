# FetchTree — Release Specification (定版文件, pre-implementation)

Status: draft written before implementation; finalized after tests with measured results
in `FINAL_RELEASE_SPEC.md`.

## Product

- Name: `fetchtree` (binary `fetchtree`, library crate `fetchtree`)
- Version: 0.1.0 (release candidate, local only, not published)
- Language: Rust 2021, MSRV 1.85
- License: MIT OR Apache-2.0
- Runtime dependencies: `serde`, `serde_json`, `toml` (recipe parsing). CLI parsing is
  hand-written to keep the dependency surface small.

## CLI contract

| Command | Purpose | Exit codes |
|---|---|---|
| `fetchtree decide [flags] [--json '{...}'] [--explain]` | channel decision | 0 ok, 1 invalid input |
| `fetchtree signal <signal> [--json]` | rejection verdict | 0 ok, 1 unknown signal |
| `fetchtree signals` | list signals | 0 |
| `fetchtree channels [--json]` | channel registry with verification flags | 0 |
| `fetchtree recipes list\|show <site>\|match <text-or-url> [--dir D] [--json]` | recipe library | 0 ok, 1 unknown site, 2 library invalid |
| `fetchtree gate <taskbook> [--recipes D] [--json]` | recipe carry gate | 0 pass, 2 fail, 1 usage/IO |
| `fetchtree accept <result.json> [--json]` | result readback acceptance | 0 accepted, 2 rejected, 1 usage/IO |
| `fetchtree ledger <attempts.json> [--json]` | same-method failure ledger / route switching | 0 ok, 1 usage |
| `fetchtree health [--recipes D] [--platforms D] [--probe name=cmd]... [--core name]... [--json]` | offline health | 0 ok (WARN allowed), 2 FAIL |
| `fetchtree dashboard --out DIR [--recipes D] [--platforms D]` | static offline dashboard | 0 ok, 2 health FAIL |
| `fetchtree self-test [--json]` | built-in decision/table/gate cases | 0 all pass, 2 failure |
| `fetchtree demo --out DIR` | zero-secret offline demo (decisions, gate, acceptance, dashboard) | 0 |

`decide` flags mirror the source: `--url --need --pages --anti-bot --has-api --api-covers
--requires-login --requires-js --own-account --write-action --json`. As in the source CLI,
`--has-api` implies `api_covers` unless JSON overrides it.

## Decision output (JSON)

```json
{
  "need": "single_page",
  "host": "x.com",
  "platform": "x",
  "primary": "mirror_api_fxembed",
  "fallbacks": ["live_browser"],
  "recipes": ["recipes/x.md#x-公开内容-fxembed"],
  "stop_conditions": ["..."],
  "rationale": ["..."],
  "forbidden": ["..."],
  "channel_desc": "..."
}
```

`platform` is an addition: the library platform matched from the URL host (or null).
It is informational and never changes the source routing order.

## Documented deviations / preserved quirks

1. `requires_login` is accepted (as in the source CLI) but, as in the source `decide()`,
   does not change routing; `login_content` / `own_account` / `write_action` do.
2. Source quirk preserved: for a platform-a host with `anti_bot=login_wall` and a
   non-interactive need, the source attaches the popup recipe and the stop condition
   "弹窗按配方处置后仍关不掉 → 按登录墙停手回报". FetchTree keeps this behavior and
   reports it in the rationale so it is visible.
3. Recipe pointers use library-relative paths (`recipes/x.md#...`) instead of the
   source's internal `recipes.md#...` anchors.
4. Internal environment notes in channel descriptions (local paths, dates of private
   measurements) are replaced by neutral descriptions; routing is unchanged.

## Recipe library

- `recipes/<site>.md`: single source of carry lines, exact source format.
- `platforms/<site>.toml`: declarative playbook (display name, aliases, status,
  channel order, commands, observations, rejection rows, compliance, carry lines).
- Both embedded in the binary; `--dir` / `--recipes` / `--platforms` override with a
  directory on disk. `RECIPE_GATE_DIR` env override supported as in the source.

## Acceptance rules (R11)

Input JSON: `{"status": 200, "body": "...", "content_type": "text/html",
"required_fields": ["price"], "fields": {"price": "12.00"}, "qualifiers": ["USD"],
"source_kind": "live_page|search_snippet|cache|api", "need": "live_state"}`.

- empty/whitespace body → `empty_shell`
- captcha markers → `captcha`
- login page markers (password form / login redirect text) → `login_wall`
- explicit refusal markers (e.g. "unauthorized AI agent") → `explicit_refusal`
- required field missing or empty → `fields_missing`
- qualifier absent from body → `qualifier_lost`
- need `live_state` and source_kind in search_snippet/cache → `stale_live_state`
- status 429 → `rate_limited`; 401 → `login_wall`; 403 → `forbidden`; other ≥400 → `http_error`
- otherwise accepted. HTTP 200 alone never accepts an empty or blocked body.

## Health model (R13)

Items: recipe library parse, platform library parse, carry-line drift, decision
self-test, rejection-table invariants, gate self-test, acceptance self-test.
Each optional probe: command exits 0 → PASS, non-zero/timeout/not found → WARN,
unless named with `--core` → FAIL. Summary counts; FAIL → exit 2.

## Release gates

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`,
line coverage ≥ 80%, desensitization grep = 0 hits, dashboard renders offline.
