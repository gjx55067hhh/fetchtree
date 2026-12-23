#!/usr/bin/env python3
"""Differential check of the recipe gate: source recipe_gate.check vs `fetchtree gate`.
Uses the built-in 7-site library copied verbatim from the pack, plus adversarial task books."""
import importlib.util, json, os, random, subprocess, sys, tempfile
from pathlib import Path
src, binp, recipes = sys.argv[1], sys.argv[2], sys.argv[3]
spec = importlib.util.spec_from_file_location("rg", src); rg = importlib.util.module_from_spec(spec); spec.loader.exec_module(rg)
lib_py, errs = rg.load_recipes(recipes)
lib = {r["site"]: r for r in lib_py}
random.seed(20261223)
books = []
heads = ["## 站点配方", "##站点配方", "##  站点配方  ", "### 站点配方", "站点配方：", "## 备注", ""]
claims = ["", "无在册站点配方", "见下"]
for r in lib_py:
    for alias in r["aliases"]:
        for h in heads:
            for c in claims:
                for mode in ["all", "partial", "none", "spaced"]:
                    lines = r["lines"] if mode == "all" else r["lines"][:1] if mode == "partial" else []
                    if mode == "spaced":
                        lines = ["  ".join(l) for l in r["lines"]]
                    body = "\n".join(lines)
                    books.append(f"# 任务书 {alias}\n## 目标\n检查 {alias}\n{h}\n{c}\n{body}\n## 其他\n- 结束\n")
                    books.append(f"# 任务书\n{body}\n{h}\n目标 {alias}\n")
extra = ["", "# empty", "## 站点配方", "x.com twitter.com B站 小红书 YouTube 亚马逊 mp.weixin", "amazon.\n## 站点配方\n"]
books += extra
for _ in range(300):
    r = random.choice(lib_py)
    parts = [random.choice(["# t", "## 站点配方", "## x", random.choice(r["aliases"]), random.choice(r["lines"]), "无在册站点配方", "text"]) for _ in range(random.randint(1, 8))]
    books.append("\n".join(parts))
total = mism = 0; examples = []
with tempfile.TemporaryDirectory() as td:
    for b in books:
        py = rg.check(b, recipes)
        p = Path(td) / "tb.md"; p.write_text(b, encoding="utf-8")
        o = subprocess.run([binp, "gate", str(p), "--recipes", recipes, "--json"], capture_output=True, text=True)
        rs = json.loads(o.stdout)["failures"]
        total += 1
        # compare pass/fail and failure count; message text may differ in path wording
        if bool(py) != bool(rs) or len(py) != len(rs) or (o.returncode == 0) != (not py):
            mism += 1
            if len(examples) < 8:
                examples.append({"book": b, "py": py, "rs": rs, "rc": o.returncode})
print(json.dumps({"task_books": total, "mismatches": mism, "library_errors": errs, "examples": examples}, ensure_ascii=False, indent=1))
sys.exit(1 if mism else 0)
