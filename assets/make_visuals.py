#!/usr/bin/env python3
"""Generate dark-luxury banner, social preview and charts from real measured output."""
import json, math, os, subprocess
from PIL import Image, ImageDraw, ImageFont, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
A = os.path.join(ROOT, "assets")
SERIF = "/usr/share/fonts/truetype/sand-box/google/Cormorant Garamond/CormorantGaramond-VariableFont_wght.ttf"
SANS = "/usr/share/fonts/truetype/sand-box/google/Inter/Inter-VariableFont_opsz,wght.ttf"
CJK = "/usr/share/fonts/opentype/noto/NotoSerifCJK-Bold.ttc"
GOLD = (212, 175, 106); GOLD_L = (243, 226, 184); TEXT = (232, 228, 220); MUTED = (154, 149, 138)
OK = (111, 207, 151); WARN = (224, 177, 90); BAD = (224, 106, 106)

def font(p, s):
    return ImageFont.truetype(p, s)

def background(w, h):
    img = Image.new("RGB", (w, h), (11, 11, 15))
    px = img.load()
    for y in range(h):
        for x in range(w):
            d = math.hypot((x - w * 0.18) / w, (y + h * 0.1) / h)
            k = max(0.0, 1 - d * 1.6)
            px[x, y] = (int(11 + 20 * k), int(11 + 17 * k), int(15 + 22 * k))
    return img

def tree(draw, ox, oy, scale, color=GOLD):
    """Stylised decision tree: root -> branches -> leaves, with one stop leaf."""
    nodes = {"r": (0, 0), "a": (-150, 110), "b": (0, 110), "c": (150, 110),
             "a1": (-220, 230), "a2": (-90, 230), "b1": (-30, 230), "b2": (40, 230),
             "c1": (110, 230), "c2": (220, 230)}
    edges = [("r", "a"), ("r", "b"), ("r", "c"), ("a", "a1"), ("a", "a2"), ("b", "b1"), ("b", "b2"), ("c", "c1"), ("c", "c2")]
    P = {k: (ox + x * scale, oy + y * scale) for k, (x, y) in nodes.items()}
    for s, t in edges:
        x1, y1 = P[s]; x2, y2 = P[t]
        draw.line([(x1, y1 + 10 * scale), ((x1 + x2) / 2, (y1 + y2) / 2), (x2, y2 - 10 * scale)], fill=color, width=max(1, int(2 * scale)))
    for k, (x, y) in P.items():
        r = (16 if k == "r" else 11) * scale
        fill = (20, 20, 27)
        outline = BAD if k == "c2" else color
        draw.ellipse([x - r, y - r, x + r, y + r], fill=fill, outline=outline, width=max(1, int(2 * scale)))

def banner(w, h, path, compact=False):
    img = background(w, h)
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, w - 1, h - 1], outline=(38, 38, 51), width=2)
    d.line([(60, h - 70), (w - 60, h - 70)], fill=(60, 52, 36), width=1)
    tree(d, w * 0.80, h * 0.20, h / 520)
    d.text((70, h * 0.16), "OPEN SOURCE  ·  RUST CORE  ·  OFFLINE", font=font(SANS, int(h * 0.035)), fill=GOLD)
    d.text((66, h * 0.24), "FetchTree", font=font(SERIF, int(h * 0.26)), fill=GOLD_L)
    d.text((70, h * 0.56), "Data-acquisition decision tree · declarative recipe library · carry gate", font=font(SANS, int(h * 0.042)), fill=TEXT)
    d.text((70, h * 0.63), "数据获取决策树 · 声明式平台配方库 · 配方随书门 · 离线健康看板", font=font(CJK, int(h * 0.042)), fill=MUTED)
    d.text((70, h - 55), "No network  ·  No cookies  ·  No credentials  ·  Stops at captcha and login walls", font=font(SANS, int(h * 0.03)), fill=MUTED)
    img.save(path)

banner(1600, 500, os.path.join(A, "banner.png"))
banner(1280, 640, os.path.join(A, "social-preview.png"))

def chart_base(w, h, title, subtitle):
    img = background(w, h)
    d = ImageDraw.Draw(img)
    d.text((50, 34), title, font=font(SERIF, 48), fill=GOLD_L)
    d.text((52, 96), subtitle, font=font(SANS, 20), fill=MUTED)
    return img, d

# Chart 1: parity with the source implementation (differential results)
dec = json.load(open(os.path.join(ROOT, "docs/tdd/differential-result.json")))
gate = json.load(open(os.path.join(ROOT, "docs/tdd/differential-gate-result.json")))
img, d = chart_base(1400, 860, "Parity with the source implementation", "Differential runs: source Python vs fetchtree, same inputs (docs/tdd/*.json)")
stripped = dec["source_policy_citation_lines_stripped"]
text_after = dec["decision_mismatches_including_text"]
rows = [
    ("Decision inputs compared", dec["decision_cases"], dec["routing_mismatches"], "routing"),
    ("Recipe-gate task books compared", gate["task_books"], gate["mismatches"], ""),
]
y = 180
for label, total, mism, kind in rows:
    d.text((60, y), label, font=font(SANS, 26), fill=TEXT)
    d.text((60, y + 40), f"{total:,} cases", font=font(SERIF, 56), fill=GOLD)
    bx, bw = 520, 780
    d.rounded_rectangle([bx, y + 20, bx + bw, y + 70], 10, fill=(26, 26, 34), outline=(38, 38, 51))
    okw = bw * (total - mism) / total
    d.rounded_rectangle([bx, y + 20, bx + okw, y + 70], 10, fill=OK)
    pre = f"{kind} " if kind else ""
    d.text((bx, y + 84), f"{pre}match {total - mism:,}   {pre}mismatch {mism}", font=font(SANS, 22), fill=MUTED)
    y += 180
d.text((60, y), "Rejection table: 13/13 signals agree on next channel, permission tier and forbidden actions.", font=font(SANS, 22), fill=TEXT)
d.text((60, y + 36), "Two verdict strings differ only in wording, where an internal inventory name was neutralised.", font=font(SANS, 22), fill=MUTED)
d.text((60, y + 80), f"Decision text: {text_after:,} mismatches only after documented wording neutralisations, including stripping", font=font(SANS, 22), fill=TEXT)
d.text((60, y + 112), f"the trailing policy-source citation from {stripped:,} source forbidden lines. Without that stripping, text differs", font=font(SANS, 22), fill=TEXT)
d.text((60, y + 144), f"in those {stripped:,} cases (all in forbidden); routing mismatches: {dec['routing_mismatches']}.", font=font(SANS, 22), fill=TEXT)
img.save(os.path.join(A, "chart-parity.png"))

# Chart 2: performance (measured)
perf = json.load(open(os.path.join(ROOT, "docs/measurements/performance.json")))
labels = ["decide #1", "decide #2", "decide #3", "decide #4", "decide #5", "decide #6"]
med = [x["median_ms"] for x in perf["decide_latency_per_scenario_ms"]]
p95 = [x["p95_ms"] for x in perf["decide_latency_per_scenario_ms"]]
labels += ["health", "self-test", "dashboard"]
med += [perf["health"]["median_ms"], perf["gate_self"]["median_ms"], perf["dashboard"]["median_ms"]]
p95 += [perf["health"]["p95_ms"], perf["gate_self"]["p95_ms"], perf["dashboard"]["p95_ms"]]
img, d = chart_base(1400, 800, "CLI latency per invocation (measured)", "Wall-clock milliseconds including process startup, release build, build box (docs/measurements/performance.json)")
x0, y0, cw, ch = 110, 680, 1200, 480
d.line([(x0, y0), (x0 + cw, y0)], fill=(60, 52, 36), width=2)
maxv = max(p95) * 1.25
for i in range(5):
    v = maxv * i / 4
    yy = y0 - ch * i / 4
    d.line([(x0, yy), (x0 + cw, yy)], fill=(30, 30, 40), width=1)
    d.text((50, yy - 12), f"{v:.1f}", font=font(SANS, 18), fill=MUTED)
step = cw / len(labels)
for i, (lb, m, p) in enumerate(zip(labels, med, p95)):
    cx = x0 + step * i + step / 2
    hm = ch * m / maxv; hp = ch * p / maxv
    d.rectangle([cx - 40, y0 - hp, cx - 4, y0], fill=(90, 76, 48))
    d.rectangle([cx + 4, y0 - hm, cx + 40, y0], fill=GOLD)
    d.text((cx - 36, y0 - hp - 26), f"{p:.2f}", font=font(SANS, 16), fill=MUTED)
    d.text((cx + 6, y0 - hm - 26), f"{m:.2f}", font=font(SANS, 16), fill=GOLD_L)
    d.text((cx - 42, y0 + 14), lb, font=font(SANS, 18), fill=TEXT)
d.rectangle([1000, 40, 1024, 60], fill=GOLD); d.text((1032, 38), "median", font=font(SANS, 20), fill=TEXT)
d.rectangle([1130, 40, 1154, 60], fill=(90, 76, 48)); d.text((1162, 38), "p95", font=font(SANS, 20), fill=TEXT)
d.text((110, 745), f"Sequential throughput: {perf['decide_cli_calls_per_s']} decide calls/s over {perf['decide_cli_calls']} calls.", font=font(SANS, 20), fill=MUTED)
img.save(os.path.join(A, "chart-performance.png"))

# Chart 3: platform evidence status from the built-in library
binary = os.path.join(ROOT, "target/release/fetchtree")
rows = json.loads(subprocess.run([binary, "recipes", "list", "--json"], capture_output=True, text=True, check=True).stdout)
img, d = chart_base(1400, 760, "Platform library: recorded evidence status", "Status comes from the source playbooks' recorded evidence; FetchTree does not probe platforms live")
col = {"verified": OK, "present_unverified": WARN, "unverified": BAD}
y = 180
for r in rows:
    d.text((60, y), r["site"], font=font(SANS, 28), fill=TEXT)
    d.rounded_rectangle([360, y - 4, 700, y + 40], 20, outline=col[r["status"]], width=2)
    d.text((385, y + 2), r["status"], font=font(SANS, 24), fill=col[r["status"]])
    d.text((740, y + 4), "aliases: " + ", ".join(r["aliases"]), font=font(CJK, 22), fill=MUTED)
    y += 76
img.save(os.path.join(A, "chart-platform-status.png"))
print("ok")
