# FetchTree — Requirements (v0.1.0 release candidate)

Derived from the sanitized handover pack `fetchtree.tar.gz`
(sha256 `338a3dec252c887970dfd99c3280b6920d8021e30b2b5d6e82ab101b3801e99f`, 28 files).
The pack contains: an executable channel decision tree (`channel_decision.py`),
a dispatch-time recipe gate (`recipe_gate.py`), acceptance/health scripts, core rules
(`CRAWLER-CORE.md`), theory + rejection table (`THEORY.md`), tool/asset inventories,
and seven per-platform playbooks with single-source recipe files.

## 1. Goal

A production-grade, installable local tool that turns the pack's data-acquisition
knowledge into a deterministic **decision + gate + health** engine:

1. Given structured traits of an acquisition request, pick a primary channel, a
   fallback chain, stop conditions, recipe pointers and rationale.
2. Given a rejection signal, return a mechanical verdict (mechanism, next channel,
   forbidden actions, permission tier).
3. Hold a declarative, per-platform recipe library derived **only** from the source
   playbooks, and mechanically enforce that dispatch task books carry the recipe text verbatim.
4. Judge whether a fetch result is actually complete ("HTTP 200 is not success").
5. Run an offline health check over the bundled library and decision invariants, and
   optionally probe locally installed tools without faking green.
6. Render a local, zero-secret, offline HTML dashboard of the above.

## 2. Scope boundaries (hard)

- FetchTree **does not fetch**: it performs no network I/O and stores no cookies,
  credentials or login state. It decides, gates, verifies and reports.
- It **does not** implement anti-bot bypass, fingerprint spoofing, captcha solving,
  proxy rotation or access-control circumvention. Signals that indicate site intent
  (captcha, login wall, explicit refusal) route to *stop / human takeover / official channel*.
- Platform facts come only from the pack. Channels or platforms not in the pack are
  not invented. The pack contains **7** platform playbooks (amazon, bilibili,
  platform-a, wechat, x, xiaohongshu, youtube), not 16; the library ships exactly those 7.

## 3. Functional requirements

| ID | Requirement | Source |
|---|---|---|
| R1 | Decision tree with the source's priority order: captcha stop → own-account/write/login content → X public mirror → platform-a popup → official API (only if covered) → live state → search → site crawl (or pages > 20) → interactive → JS single page → structured → static single page | channel_decision.py |
| R2 | All 16 source self-test cases reproduce the same primary channel | channel_decision.py SELF_TESTS |
| R3 | Unverified channels (tabstack) are never selected as primary; fallback lists never contain the primary or duplicates | CHANNELS, pick() |
| R4 | Four always-on stop conditions on every decision | STOP_ALWAYS |
| R5 | Input validation: unknown need / anti_bot / non-integer or negative pages → error, CLI exit 1 | decide() |
| R6 | Rejection table with 13 signals, each with verdict, next (verified) channel, forbidden list, permission tier P0–P3 | REJECTION_TABLE, THEORY §5 |
| R7 | Recipe file parser for the source format (`site:`, `aliases:`, `---`, `- ` carry lines); bad ledgers (no alias / no carry line) reported | recipe_gate.py |
| R8 | Recipe gate: task book mentioning a registered alias must contain a 站点配方 section carrying every carry line verbatim after whitespace normalization; "无在册站点配方" for a registered site fails; missing library → check returns [] but standalone CLI fails (no fake green) | recipe_gate.py |
| R9 | Declarative platform library (TOML) with channel order, commands, dated observations, rejection rows, compliance, carry lines and verification status (verified / present_unverified / unverified) | platforms-*.md, recipes/*.md |
| R10 | Carry lines in the TOML library must be identical to the single-source recipe markdown files (drift check) | recipe_gate single-source rule |
| R11 | Result acceptance: empty body, login page, captcha page, explicit refusal page, missing/empty required fields, lost qualifiers, live-state need served from search snippet/cache → fail with a failure class from CRAWLER-CORE | CRAWLER-CORE 硬钉子, 失败分类 |
| R12 | Same-method failure ledger: second failure of the same method requires switching route (layer → channel → environment → human) | CRAWLER-CORE |
| R13 | Health: library integrity, decision invariants, gate self-test, drift; optional `--probe name=cmd` runs a local command; unverified → WARN, core failure → FAIL / exit 2 | data_acquisition_health.py, acceptance.py |
| R14 | Dashboard: static HTML + JSON generated locally, no external assets, no secrets | pack target |
| R15 | CLI with JSON output, stable exit codes, `--help`, `--version` | production usability |
| R16 | Bilingual docs, CI, dual MIT/Apache-2.0 license | owner requirements |

## 4. Non-functional requirements

- Rust 1.85 (MSRV), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` clean.
- Deterministic output; no network; no unsafe code.
- Unit + integration + adversarial tests; line coverage ≥ 80%.
- Desensitized: no personal names, internal agent names, company names/domains,
  internal IPs, tokens, home paths, cookies or private business identifiers.

## 5. Language choice

Rust core + CLI: single static binary, no runtime, strict typing for the rule tables,
easy embedding. The dashboard is static HTML generated by the same binary, so no
frontend toolchain or server is required.
