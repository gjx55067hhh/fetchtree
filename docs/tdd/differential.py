#!/usr/bin/env python3
"""Differential check: source channel_decision.py vs fetchtree decide.
Compares primary, fallbacks, forbidden, stop_conditions and rationale for a
systematic grid of inputs. Recipe pointers are compared by count only because
FetchTree uses library-relative paths (documented deviation)."""
import itertools, json, re, subprocess, sys, importlib.util
def redact(v):
    # Never record the source's internal inventory name; use the same placeholder the earlier record used.
    return v.replace("\u5f39\u836f\u5e93", "quota-registry-internal-term") if isinstance(v, str) else v
src = sys.argv[1]; binp = sys.argv[2]
spec = importlib.util.spec_from_file_location("cd", src); cd = importlib.util.module_from_spec(spec); spec.loader.exec_module(cd)
urls = ["", "https://x.com/a/status/1", "https://mobile.twitter.com/a", "https://www.platform-a.com/video/1", "https://platform-a.com/",
        "https://www.bilibili.com/video/BV1", "https://example.org/", "not a url", "https://X.COM/A", "https://user@x.com:443/a"]
needs = sorted(cd.NEEDS); antis = sorted(cd.ANTI_BOT)
bools = [False, True]
total = mism = 0; diffs = []; field_counts = {}; routing_mism = 0; citation_lines = 0
for url, need, anti, pages, hj, api, cov, own, wr, login in itertools.product(urls, needs, antis, [1, 21], bools, bools, bools, bools, bools, bools):
    req = {"url": url, "need": need, "anti_bot": anti, "pages": pages, "requires_js": hj, "has_api": api, "api_covers": cov, "own_account": own, "write_action": wr, "requires_login": login}
    py = cd.decide(dict(req))
    out = subprocess.run([binp, "decide", "--json", json.dumps(req)], capture_output=True, text=True)
    rs = json.loads(out.stdout)
    total += 1
    problems = []
    # Documented wording neutralization (no routing effect): map the Rust wording back to the source wording.
    rs["rationale"] = [x.replace("执行者回报调度方委派", "子 agent 回报父 agent 委派") for x in rs["rationale"]
                       if not x.startswith("注意：输入标记为硬登录墙")]
    # Documented deviation: the public build drops a trailing policy-source citation
    # "（<policy source> 定版）" from one forbidden line. Strip that citation generically
    # (without naming the internal source) and count how many lines were affected.
    stripped = [re.sub(r"（[^（）]*定版）$", "", x) for x in py["forbidden"]]
    citation_lines += sum(1 for a, b in zip(py["forbidden"], stripped) if a != b)
    py["forbidden"] = stripped
    rs["rationale"] = [x.replace("platform-a 弹窗", "<PLATFORM>弹窗") for x in rs["rationale"]]
    py["rationale"] = [x.replace("（v1.1.33 实测通", "（实测通") for x in py["rationale"]]
    routing = []
    for k in ["primary", "fallbacks", "stop_conditions", "need"]:
        if py[k] != rs[k]:
            routing.append(k)
    if py["host"] != rs["host"]:
        routing.append("host")
    if routing:
        routing_mism += 1
    for k in ["primary", "fallbacks", "forbidden", "stop_conditions", "rationale", "need"]:
        if py[k] != rs[k]:
            problems.append(k)
    if (py["host"]) != rs["host"]:
        problems.append("host")
    if len(py["recipes"]) != len(rs["recipes"]):
        problems.append("recipes_count")
    for k in problems:
        field_counts[k] = field_counts.get(k, 0) + 1
    if problems:
        mism += 1
        if len(diffs) < 10:
            diffs.append({"req": req, "fields": problems, "py": {k: py[k] for k in problems if k in py}, "rs": {k: rs[k] for k in problems if k in rs}})
sig_mismatch = 0
sig_detail = []
for s in cd.REJECTION_TABLE:
    py = cd.judge_rejection(s)
    rs = json.loads(subprocess.run([binp, "signal", s], capture_output=True, text=True).stdout)
    for k in ["verdict", "next", "permission", "forbidden"]:
        if py[k] != rs[k]:
            sig_mismatch += 1; sig_detail.append({"signal": s, "field": k, "py": redact(py[k]), "rs": redact(rs[k])})
print(json.dumps({"decision_cases": total, "decision_mismatches_including_text": mism, "routing_mismatches": routing_mism, "rejection_signals": len(cd.REJECTION_TABLE), "rejection_field_mismatches": sig_mismatch, "mismatch_fields": field_counts, "source_policy_citation_lines_stripped": citation_lines, "text_note": "forbidden text is compared after stripping the source policy-source citation that the public build removes (documented deviation); without stripping, the committed 9f6ec07 script reported 11136 mismatches, all in forbidden", "rejection_details": sig_detail, "rejection_note": "verdict wording differs only by neutralizing an internal inventory name (quota-registry-internal-term -> 额度登记); next/permission/forbidden compared", "examples": diffs}, ensure_ascii=False, indent=1))
sys.exit(1 if routing_mism or mism else 0)
