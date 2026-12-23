# FetchTree 0.1.0 — FINAL RELEASE SPEC (local release candidate)

Status: local release candidate for independent audit. **Not published** to GitHub, crates.io or PyPI.
Date: 2026-12-23 (Asia/Shanghai).

## 1. What was built

| Item | Detail |
|---|---|
| Crate / binary | `fetchtree` 0.1.0, library + CLI, Rust 2021, MSRV 1.85 |
| Language | Rust core + CLI (single static binary). The dashboard is static HTML/JSON emitted by the same binary, so no JS toolchain or server is needed |
| Dependencies | `serde`, `serde_json`, `toml`; CLI parsing hand-written; `#![forbid(unsafe_code)]` |
| License | MIT OR Apache-2.0 |
| Source | handover pack `fetchtree.tar.gz`, sha256 `338a3dec252c887970dfd99c3280b6920d8021e30b2b5d6e82ab101b3801e99f` |

Components:

- **Decision tree** (`src/decision.rs`): rule-for-rule port of the source channel decision script, including the four always-on stop conditions, forbidden actions and recipe pointers.
- **Rejection table** (`src/rejection.rs`): 13 signals with verdict, next channel, forbidden actions and permission tier P0–P3.
- **Recipe library**: `recipes/*.md` (single-source carry lines, byte-identical copies of the 7 source recipe files) and `platforms/*.toml` (declarative playbooks derived only from the source platform playbooks), with drift detection between them.
- **Recipe carry gate** (`src/gate.rs`): port of the source gate.
- **Result acceptance** (`src/acceptance.rs`): "HTTP 200 is not success" readback checks with failure classes from the source core rules.
- **Failure ledger** (`src/ledger.rs`): second consecutive failure of the same method ⇒ switch route, escalating layer → channel → environment → human.
- **Health** (`src/health.rs`) and **dashboard** (`src/dashboard.rs`): offline checks and a static, zero-secret HTML dashboard.
- **Demo**: `fetchtree demo --out DIR` writes decisions, gate results, acceptance results and the dashboard; committed output in `docs/demo-output/`.

FetchTree does **not** fetch anything: no network I/O, no cookies, credentials or login state.
It implements no anti-bot bypass, captcha solving, fingerprint spoofing or proxy rotation.

## 2. Process record

1. Requirements: `REQUIREMENTS.md` (written before code).
2. Release spec (定版): `RELEASE_SPEC.md` (written before code).
3. Red: tests written first; `docs/tdd/red-run.log` records `cargo test` failing to compile all test targets (library declared no modules). Commit `3ec0f6d`.
4. Green: implementation; commit `13072bd`.
5. Differential testing against the source Python exposed one gate bug (section slicing started after the heading's newline instead of before it, which mattered when the next line was itself a `## ` heading). Fixed, then re-run: 0 mismatches.
6. One test expectation was corrected during green: `second_same_method_failure_requires_route_switch` expected the first escalation level to be `channel`; the source rule orders escalation 层→通道→环境→人工, so the first level is `layer`. The test was wrong, not the code.
7. Refactor: clippy `-D warnings` cleanups, rustfmt.
8. Independent audit of `9f6ec07` returned CONDITIONAL PASS with six must-fix items. Regression tests for items 2–6 were added first; the red run is `docs/tdd/audit-fix-red-run.log` (15 of 16 failed on `9f6ec07`; the 16th, `serve_refuses_non_loopback_bind`, passed only because `serve` did not exist yet). Item 1 was reproduced by re-running the committed differential script (11,136 text mismatches). Then the fixes were implemented.
9. Re-audit of `4b13992` returned CONDITIONAL PASS with two must-fix items (stale committed demo output; parity chart label read as unconditional agreement) and five suggestions. Regression tests were added first and committed as the red phase `80f6da4`; `docs/tdd/reaudit-fix-red-run.log` records 12 of 14 new tests failing on `4b13992` (the other two, `demo_generation_is_deterministic` and `acceptance_normalisation_keeps_ordinary_pages_accepted`, are guards that already held). Two in-process unit tests for the new Host check, favicon route and normalisers were added after the red commit.
10. Third audit of `19b4269` returned CONDITIONAL PASS with one must-fix item (subcommand `--help` / `-h` inconsistent, with side effects for `serve`, `demo` and `dashboard`) and small suggestions. Regression tests were added first and committed as the red phase `8c70fe2`; `docs/tdd/third-audit-red-run.log` records 7 of 9 new tests failing on `19b4269` (the other two, top-level help and ordinary Cyrillic text, are guards that already held).
11. Fourth audit of `df47095` passed with no must-fix items and left non-blocking CLI suggestions. Regression tests were added first and committed as the red phase `5903b97`; `docs/tdd/fourth-audit-red-run.log` records 8 of 11 new tests failing on `df47095` (the other three check documented invocations, unrelated gate text and documented demo options). One red test expected `demo --HELP` to exit 1; it was relaxed in the fix commit to accept either help (exit 0) or a usage error, as the suggestion allows. With the fix, case variants of help print help.
12. Fifth audit of `f88a699` passed with no must-fix items but found a regression from the bare-help change (a file or option value named `help` was read as help). Regression tests were added first and committed as the red phase `83aa54e`; `docs/tdd/fifth-audit-red-run.log` records 9 of 10 new tests failing on `f88a699`. In the fix commit, two of those new tests were corrected because of mistakes in the test fixtures, not in the requirements: the task book written as `help` mentioned only `X`, which is not a registered alias, so the gate passed it; and the test directory pre-created a file named `help`, which made `demo --out help` fail with a filesystem error. A third new test expected `signal help` to be processed as a signal, which conflicts with the existing test that `signal help` prints help; since `signal` positionals are not file names, it was replaced by a `ledger help` test. No existing test was changed.
13. Sixth review of `5c9f727` returned CONDITIONAL PASS with one must-fix item: `decide` treated `--` as end of options, so `decide --` and `decide --need search --` ran the default decision and exited 0, while the docs say `--` ends options for every command except `decide`, and on `f88a699` both exited 1 as unknown option `--`. Regression tests were added first and committed as the red phase `f27da24`; `docs/tdd/sixth-review-red-run.log` records 2 of the 4 new tests failing (the behaviour test for `decide --` / `decide --need search --` / `decide -- --need search` / `decide --url ... --`, and the documentation check for the `gate help` missing-file note). The fix sets `end_of_options` to false for `decide` only, so `decide` treats `--` as an unknown option and exits 1 again, while other commands still accept `--` as end of options. The exit code stays 1 as on `f88a699`; the Python reference exits 2 for these inputs, which is the known difference in usage-error exit codes. Both READMEs and this spec now also note that when `gate help` prints help because no file named `help` exists, the file is actually missing, and that `gate ./help` or `gate -- help` reports the file error. No existing test was changed.

## 3. Observed results (measured on the build box)

| Check | Command | Result |
|---|---|---|
| Format | `cargo fmt --check` | exit 0 |
| Lint | `cargo clippy --all-targets --locked -- -D warnings` | exit 0, no warnings |
| Tests | `cargo test --locked` | **134 passed, 0 failed** (acceptance 7, adversarial 16, audit_fixes 20, cli 8, cli_strict 11, decide_dashdash 4, decision 12, health 4, help_fixes 9, help_position 10, platforms 3, reaudit_fixes 16, recipe_gate 11, rejection 3) |
| Coverage | `cargo llvm-cov --locked --summary-only` (cargo-llvm-cov 0.6.21, LLVM 19) | lines **89.44%** (2388/2670), regions 84.60%, functions 85.00%. `src/workbench.rs` stays lower than the other modules because the spawned `serve` processes are stopped with SIGKILL by the tests, so their coverage profile is not written; the server paths are exercised by the integration tests |
| Self-test | `fetchtree self-test` | decision 16/16, rejection table 13/13, gate 8/8 |
| Health | `fetchtree health` | PASS=9 WARN=0 FAIL=0 |
| Install | `cargo install --path . --locked --root /tmp/ft-install` | installed; `--version` → `fetchtree 0.1.0`; demo and health run from the installed binary outside the repo |
| Package | `cargo package --locked` | `fetchtree-0.1.0.crate` builds and verifies |

Full logs: `docs/verification/commands.log`, `docs/verification/coverage.txt`.

### Differential parity with the source implementation

- Decision tree: **57,600** input combinations (10 URLs × 9 needs × 5 anti-bot states × 2 page counts × 6 boolean flags). **0 routing mismatches** on primary, fallbacks, stop conditions, host. Forbidden/rationale text: **0 mismatches after** mapping back the documented wording neutralisations, which include stripping the trailing policy-source citation "（… 定版）" from one `forbidden` line that the public build intentionally omits (11,136 source lines carry that citation). **Without** that stripping the text differs in exactly those 11,136 cases, all in `forbidden`; routing is unaffected. The 9f6ec07 version of `docs/tdd/differential.py` tried to strip a placeholder string that does not occur in the source, so its recorded "0" was not reproducible (a re-run gave 11,136); the script now strips the citation generically and records the count as `source_policy_citation_lines_stripped`. `docs/tdd/differential-result.json`.
- Rejection table: 13/13 signals agree on next channel, permission tier and forbidden list; 2 verdict strings differ only in wording (an internal inventory term was replaced by a neutral one).
- Recipe gate: **2,657** task books (systematic heading/claim/carry combinations plus 300 seeded random books) over the 7-site library. **0 mismatches** in pass/fail, failure count and exit code. `docs/tdd/differential-gate-result.json`.
- Re-run after the re-audit fixes: decision 57,600 cases, routing mismatches 0, text mismatches 0 after stripping, `source_policy_citation_lines_stripped` 11,136 (identical to the committed `differential-result.json`); recipe gate 2,657 task books, 0 mismatches (identical to the committed gate result). The gate is now stricter than the source only for upper-case, invisible-character, entity and `。` alias spellings, none of which occur in the differential corpus.
- `assets/chart-parity.png` labels the decision bar "routing match 57,600 routing mismatch 0" and its caption states that decision text has 0 mismatches only after documented wording neutralisations, including stripping the trailing policy-source citation from 11,136 source `forbidden` lines, and that without stripping the text differs in those 11,136 cases. README.md and README.zh-CN.md repeat this directly under the chart.
- Committed demo output: `committed_demo_output_matches_binary_output` runs `fetchtree demo` into a temporary directory and compares every file with `docs/demo-output/`; `demo_generation_is_deterministic` checks two runs are identical (the demo writes no timestamps). `docs/demo-output/dashboard/{health.json,index.html}` and `assets/dashboard-preview.png` (headless-Chrome screenshot of that dashboard) were regenerated.
- The differential scripts read the source pack, which is not part of this repository.

### Performance (observed, release build, 8-core x86_64 build box)

Wall-clock per CLI invocation, including process startup (`docs/measurements/performance.json`):

| Command | median ms | p95 ms |
|---|---|---|
| `decide` (6 scenarios) | 0.57–0.69 | 0.75–0.93 |
| `self-test` | 0.72 | 0.89 |
| `health` | 1.10 | 1.52 |
| `dashboard` | 1.67 | 1.98 |

Sequential throughput: 1,567 `decide` CLI calls/s over 300 calls.

## 4. Platform library and evidence

The pack contains **7** platform playbooks, not 16. No platforms or platform facts were added.

| Site | Status in library | Basis in source |
|---|---|---|
| amazon | unverified | renderer explicitly refused by the site; public-page route "must be verified each time" |
| bilibili | unverified | 412, HTML risk page, renderer timeout recorded |
| platform-a | present_unverified | tooling present, login state not verified |
| wechat | verified | public article direct read recorded as successful |
| x | verified | mirror trending recorded as successful |
| xiaohongshu | unverified | no dedicated channel; logged-in browser only |
| youtube | verified | metadata read recorded as successful |

These statuses are **recorded evidence from the source playbooks**, not live observations made by FetchTree.

## 5. Documented deviations from the source

1. `requires_login` is accepted but does not change routing, as in the source.
2. Source quirk preserved: a platform-a host with `anti_bot=login_wall` and a non-interactive need still gets the popup recipe and popup stop sentence; FetchTree adds a rationale note making this visible.
3. Recipe pointers use repository-relative paths. Site pointers target `recipes/<site>.md#<anchor>` (anchors are explicit `<a id="...">` markers in the recipe files); the two general-recipe pointers target `docs/general-recipes.md#发现与一手回溯` and `docs/general-recipes.md#整站爬取-firecrawl-local`. A test checks that every pointer emitted by the decision grid resolves to a shipped file and anchor.
4. Wording neutralisations without routing effect: internal role wording ("子 agent / 父 agent") → "执行者 / 调度方"; an internal policy reference removed from one forbidden line; internal inventory term → "额度登记"; `<PLATFORM>` → `platform-a`; local paths and private environment notes removed from channel descriptions and playbooks.
5. `platform` field added to decision output (informational).
6. Unknown JSON fields are rejected (stricter than the source).
7. Negative `pages` is rejected (the source accepted it).

## 6. Simulated vs observed

- Observed: everything in section 3.
- Recorded, not re-observed: platform observations and statuses carried over from the source playbooks.
- Simulated: none. The demo uses synthetic example inputs (clearly example data) evaluated by the real engine; no platform was contacted.

## 7. Desensitization

Earlier scan of worktree and full git history for personal names, internal agent names, company names/domains, internal IPs, tokens/keys, home paths, private tool inventories and the original platform name behind `platform-a`: **0 hits**. Git author is a neutral local identity. After the third-audit fixes the worktree was rescanned with the same categories: no sensitive terms. The build path of this checkout appeared in `docs/tdd/red-run.log` and was replaced by `.` in the current file; older copies remain in earlier commits, which were not rewritten.

## 8. Known limitations

- Acceptance normalises HTML entities, invisible/format characters, full-width ASCII, Cyrillic/Greek look-alike letters and letter-spaced spellings, but it is still a marker heuristic: challenge pages worded differently from the documented markers can pass, and ordinary pages that quote a marker phrase can be rejected.
- `source_kind` is validated only when `need` is `live_state`; for other needs any `source_kind` is accepted. A missing `source_kind` under `live_state` is not rejected.
- Qualifier checks compare the raw body, so a qualifier split by a zero-width character is reported as lost (fails closed).
- The recipe gate matches aliases case-insensitively, ignores invisible characters and HTML entities, and treats `。`/`．`, the halfwidth ideographic full stop `｡` (U+FF61) and the dot look-alikes U+2024, U+2027, U+22C5 and U+FE52 as `.`. U+00B7 MIDDLE DOT is read as `.` only when the token after it is exactly `com` or `weixin` (the suffixes used by registered aliases), so `X·com` is caught while `统计 X·comScore 的交叉数据` passes; verbatim carry-line comparison is unchanged.
- Every subcommand prints its own English help for `--help` or `-h`, anywhere among its arguments, and exits 0 before parsing, running or writing anything. Help is detected before argument validation, so `fetchtree serve --bogus --help` also prints help. An unknown command followed by `--help` is still an error (exit 1).
- Before a subcommand runs, its arguments are checked against that command's known options. An empty output directory (`--out=` or `--out` followed by an empty string) is rejected with exit 1 and nothing is written. `recipes list|show|match` reject extra positional arguments with exit 1. Unknown options (including `-bogus`-style short options and `--flag=value` on flags) and unexpected positional arguments for commands that take none (`decide`, `signals`, `channels`, `needs`, `self-test`, `health`, `dashboard`, `serve`, `demo`) exit 1 without running or writing anything. Help rule: `--help`, `-h` and case variants such as `--HELP` are help requests anywhere before a `--` marker. A bare `help`, `HELP` or `-help` is a help request only when it is not an option value and not in a positional slot the command accepts. Exception: for `gate`, `accept` and `ledger`, whose positional argument is a file, a bare spelling in that slot is read as the file when a file with that name exists, and as help otherwise; so `gate help` checks the task book `help` if it exists and prints help if it does not. Note: when `gate help` prints help because no file named `help` exists, the file is actually missing; use `gate ./help` or `gate -- help` to get the file error. For `recipes` and `signal`, whose positionals are not file names, a bare spelling in the positional slot is still help. `--` ends option parsing for every command except `decide`, which keeps the reference CLI behaviour; arguments after `--` are positionals, so `gate -- help` reads the file `help`. `ledger --json` is accepted as documented.
- Recipe-gate alias matching does not decode `x%2Ecom` and does not join `x . com` or `x[.]com`, so those spellings of a site name are not matched. Other dot look-alikes (U+2219, U+FF65, U+30FB, ● U+25CF) are not treated as `.`.
- Homoglyph folding covers a fixed list of Cyrillic and Greek look-alikes (now including lowercase Cyrillic т, к, м, в, н); other confusable scripts or characters outside that list are not folded.
- The workbench (`serve`) binds to loopback only, accepts only `Host` values `127.0.0.1`, `localhost` and `[::1]` (optional port; missing or duplicate `Host` is refused with 403) and has no authentication; it is meant for a single local user. It uses the built-in recipe library only (no `--recipes` override).

- Acceptance uses marker heuristics (captcha/login/refusal phrases); unusual pages may be misclassified. Markers are documented in `src/acceptance.rs`.
- Health probes run user-supplied commands without a shell; quoting with spaces inside arguments is not supported.
- `api_covers` default differs by entry point. In the library and the workbench API (`POST /api/decide`), an omitted `api_covers` defaults to `has_api`. The `decide` CLI keeps the reference CLI behaviour: the request is built from flags first (`api_covers` true only with `--api-covers` or `--has-api`), and `--json` overrides only the fields present. So `fetchtree decide --json '{"need":"structured","has_api":true}'` gives `firecrawl_local`, while the same object through the library or workbench gives `official_api_connector`. Kept for source parity; pass `"api_covers"` explicitly in CLI `--json` input. The workbench UI always sends the field.
- The CI workflow (`.github/workflows/ci.yml`) has not run on a hosted runner because nothing was published; it was validated locally only for the Linux/1.85.1 path.
- No crates.io publish dry-run beyond `cargo package --locked`.

## 9. Artefacts

- Visuals: `assets/banner.png`, `assets/social-preview.png`, `assets/dashboard-preview.png`, `assets/chart-parity.png`, `assets/chart-performance.png`, `assets/chart-platform-status.png`, `assets/workbench-preview.png` (headless-Chrome screenshot of `serve` on the health tab) (charts generated by `assets/make_visuals.py` from the JSON measurement files).
- Docs: `README.md`, `README.zh-CN.md`, `REQUIREMENTS.md`, `RELEASE_SPEC.md`, `CHANGELOG.md`, `SECURITY.md`.
