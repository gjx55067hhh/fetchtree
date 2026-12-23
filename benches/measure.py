#!/usr/bin/env python3
"""Measure fetchtree CLI latency and throughput on this machine (observed, local)."""
import json, statistics, subprocess, sys, time
b = sys.argv[1]
def timeit(args, n):
    ts = []
    for _ in range(n):
        t = time.perf_counter()
        subprocess.run([b] + args, capture_output=True, check=False)
        ts.append((time.perf_counter() - t) * 1000)
    ts.sort()
    return {"runs": n, "median_ms": round(statistics.median(ts), 3), "p95_ms": round(ts[int(0.95 * (n - 1))], 3), "min_ms": round(ts[0], 3)}
reqs = [json.dumps(r) for r in [
    {"url": "https://x.com/a/status/1"}, {"need": "site_crawl", "pages": 200}, {"requires_js": True},
    {"anti_bot": "captcha"}, {"need": "live_state"}, {"need": "structured", "has_api": True}]]
per_call = []
for r in reqs:
    per_call.append(timeit(["decide", "--json", r], 50))
# in-process-ish throughput approximation: sequential CLI calls include process spawn
t = time.perf_counter(); N = 300
for i in range(N):
    subprocess.run([b, "decide", "--json", reqs[i % len(reqs)]], capture_output=True)
elapsed = time.perf_counter() - t
out = {
    "binary": b,
    "decide_latency_per_scenario_ms": per_call,
    "decide_cli_calls": N,
    "decide_cli_elapsed_s": round(elapsed, 3),
    "decide_cli_calls_per_s": round(N / elapsed, 1),
    "health": timeit(["health"], 30),
    "gate_self": timeit(["self-test"], 30),
    "dashboard": timeit(["dashboard", "--out", "/tmp/ft-bench-dash"], 20),
    "note": "Wall-clock per CLI invocation, includes process startup; measured on the build box.",
}
print(json.dumps(out, indent=1))
