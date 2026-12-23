# Changelog

## 0.1.0 — release candidate (local, not published)

- Fix: `decide` treated `--` as end of options since the previous change, so `decide --` and `decide --need search --` ran the default decision and exited 0. `decide` now treats `--` as an unknown option and exits 1, as on the earlier CLI and as documented; other commands still accept `--` as end of options.
- Docs: both READMEs and the spec now note that when `gate help` prints help because no file named `help` exists, the file is actually missing; use `gate ./help` or `gate -- help` to get the file error.

- Channel decision tree ported rule-for-rule from the reference implementation (16 built-in cases).
- Rejection-signal verdict table (13 signals) with permission tiers and forbidden actions.
- Declarative recipe library: 7 single-source recipe files plus 7 TOML platform playbooks, with drift detection.
- Recipe carry gate compatible with the reference gate.
- Result acceptance ("HTTP 200 is not success"), same-method failure ledger.
- Offline health check with optional local probes (WARN, never fake green) and static offline dashboard.
- Zero-secret offline demo.

## Unreleased — audit fixes

- Differential script: the source policy-source citation is now stripped generically before comparing `forbidden` text; result records `source_policy_citation_lines_stripped` (11,136). The earlier committed script used a placeholder that did not match the source, so its "0 text mismatches" was not reproducible.
- CLI: arguments that are not valid UTF-8 exit 1 with an error instead of panicking (exit 101).
- New `serve` command: interactive local workbench bound to loopback only, embedded page, JSON API for decide / gate / accept / health, 2 MiB body limit, CSP restricting loads to the same origin.
- Recipe gate: site alias matching is case-insensitive (and ignores invisible characters).
- Acceptance: invisible/zero-width characters removed and full-width ASCII folded before checks; zero-width-only bodies count as empty; captcha markers extended (human-verification and browser-check interstitial phrases); `need` must be a known value; `live_state` `source_kind` is case-normalised, stale kinds rejected, unknown kinds rejected.
- Recipe pointers: general-recipe pointers now target `docs/general-recipes.md`; explicit anchors added to `recipes/x.md` and `recipes/platform-a.md`.
- Health: `unverified_never_primary` checks a 17,280-case systematic grid instead of 16 self-test cases.
- CI: Rust toolchain action pinned to commit SHAs.

## Unreleased — re-audit fixes

- Demo output: `docs/demo-output/dashboard/health.json` and `index.html` regenerated with the current binary (health detail now includes the 17,280-case grid result); `assets/dashboard-preview.png` re-rendered from the regenerated dashboard. New tests compare the committed demo output with a fresh `fetchtree demo` run and check that demo generation is deterministic.
- Parity chart: `assets/chart-parity.png` now labels the decision bar as routing match/mismatch and states that decision text agrees only after documented wording neutralisations, including stripping the trailing policy-source citation from 11,136 source `forbidden` lines. Both READMEs state this directly under the chart.
- Workbench: `serve` accepts only `Host` values `127.0.0.1`, `localhost` and `[::1]` (optional port) and answers 403 otherwise, including missing or duplicate `Host` (DNS-rebinding defence). `/favicon.ico` returns 204.
- Recipe gate: the ideographic full stop `。` (and `．`) is treated as `.` in alias matching, so `X。com` is caught.
- Acceptance: HTML entities (numeric and common named, including double encoding) are decoded; more invisible/format characters are removed (U+115F, U+1160, U+17B4, U+17B5, U+180B–U+180F, U+2065, U+2800, U+3164, U+FE00–U+FE0F, U+FFA0, U+FFF9–U+FFFB, U+E0000–U+E0FFF); Cyrillic/Greek look-alike letters are folded to Latin; letter-spaced spellings (`c a p t c h a`, `c.a.p.t.c.h.a`) and markers split by whitespace are joined; added challenge phrases "Press & Hold", "Slide right to complete the puzzle", "Pardon Our Interruption", `cf-turnstile`, and login phrase "登录后查看全部内容".
- Docs: the `decide --json` `api_covers` default (reference CLI behaviour, differs from the library/workbench default when omitted) is documented in both READMEs and the spec; CLI behaviour unchanged.

## Unreleased — third-audit fixes

- Help: every subcommand (`decide`, `signal`, `signals`, `channels`, `recipes`, `gate`, `accept`, `ledger`, `health`, `dashboard`, `serve`, `demo`, `self-test`, `needs`) prints its own English help for `--help` or `-h`, anywhere among its arguments, and exits 0. Previously `serve --help` started the server, `demo --help` and `dashboard --help` wrote their default output directories, and `gate`, `accept`, `ledger` and `signal` reported usage errors. Top-level `--help` is unchanged.
- Acceptance: lowercase Cyrillic `т` (U+0442) and Greek `τ` are folded to Latin `t`, which is why the homoglyph `сартсһа` was accepted; lowercase Cyrillic `к`, `м`, `в`, `н` and Greek `κ` are folded as well.
- Recipe gate: the halfwidth ideographic full stop `｡` (U+FF61) is treated as `.` in alias matching, so `X｡com` is caught.
- Docs: the build path in `docs/tdd/red-run.log` was replaced by a relative path.

## Unreleased — fourth-audit CLI suggestions

- `demo` rejects unknown options and unexpected positional arguments with a usage error (exit 1) and writes nothing.
- Every subcommand rejects unknown options (and unexpected positional arguments where the command takes none) with exit 1 before running, so a typo never starts `serve` or writes `demo`/`dashboard` output.
- Bare `help` and `-help`, and case variants such as `--HELP`, `-HELP` and `HELP`, are treated as help requests for every subcommand: the subcommand's help is printed, exit 0, no side effects.
- `ledger --json` is accepted as documented (previously it was read as a file name).
- Top-level `--help` lists `needs`.
- Recipe gate: dot look-alikes U+2024, U+2027, U+22C5, U+00B7 and U+FE52 are treated as `.` in alias matching. `x%2Ecom`, `x . com` and `x[.]com` are not matched.

## Unreleased — fifth-audit fixes

- Fixed a regression from the bare-help change: a positional file or option value named `help` was read as a help request. `--help`, `-h` and case variants such as `--HELP` remain help requests anywhere before `--`. A bare `help`, `HELP` or `-help` is help only when it is not an option value and not in a positional slot the command accepts; for `gate`, `accept` and `ledger` a bare spelling in the file slot is read as the file when that file exists, otherwise as help. `recipes` and `signal` positionals are not file names, so bare help there stays help.
- `--` ends option parsing for every command except `decide` (reference CLI behaviour kept); `gate -- help` reads the file `help`.
- Recipe gate: U+00B7 MIDDLE DOT is read as `.` only when followed by exactly `com` or `weixin`, so `统计 X·comScore 的交叉数据` no longer fails while `X·com` is still caught.
- `demo --out=` / `dashboard --out=` (empty value) exit 1 and write nothing.
- `recipes list|show|match` reject extra positional arguments with exit 1.
