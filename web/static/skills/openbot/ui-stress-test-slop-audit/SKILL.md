---
name: ui-stress-test-slop-audit
description: "Run a mechanical AI-slop and WCAG contrast scan, a three-layer anti-slop critique (conceptual, structural, visual), and an adversarial worst-case data stress-test on web UIs, dashboards, landing pages, or components. Use when reviewing, auditing, or hardening an existing interface before delivery."
---

# UI Stress-Test & Slop Audit

Pair this skill with `Anti-Design-Slop UI Craft` (hard refusals), `Art-Directed UI & Design Systems` (visual world and tokens), `Interface Polish & Interaction Specs` (motion numbers and checklists), and `Humanizer Copy & Anti-AI Writing` (prose).

This skill is for **auditing and breaking** a built or drafted interface before shipping. Do not rewrite an existing project's brand or design system unless asked; fix the deepest broken layer with the smallest clean change.

## 1. Run the offline mechanical slop and contrast linter

Start with deterministic facts before subjective critique. Run the bundled zero-dependency Python script on the project's UI files:

```bash
python3 -I scripts/ui_slop_lint.py path/to/src
python3 -I scripts/ui_slop_lint.py index.html styles.css --strict
python3 -I scripts/ui_slop_lint.py --contrast "#E6DFD3" "#141210"
```

The scanner checks `.html`, `.htm`, `.css`, `.scss`, `.jsx`, `.tsx`, `.js`, `.ts`, `.vue`, `.svelte`, and `.astro` files for high-signal mechanical AI-slop tells (purple/indigo/violet gradients, gradient-clipped headlines, oversized blur glow blobs, `transition: all`, `100vw` overflow traps, `overflow-x: hidden` on root, repeated `backdrop-filter: blur`, middle-dot metadata chains, decorative `->` UI arrows, em or en dashes in copy, un-tokenized hex colors, and missing `:focus-visible` or `prefers-reduced-motion` rules) and calculates exact WCAG 2.1 contrast ratios (4.5:1 body text, 3.0:1 large text and UI components).

Every static finding is a prompt to check ("is this earned by the brief?"), not an automatic ban.

## 2. Audit across three layers (fix the deepest layer first)

Rank findings by layer rather than by how easy they are to tweak. Restyling colors will not save a generic page structure.

1. **Conceptual layer (always fix first):**
   - Invented social proof: fake metrics, fabricated testimonials, unverified logo walls, or placeholder case-study counts. Remove or replace with real project facts.
   - Generic placeholder voice: interchangeable slogans that could belong to any startup.
2. **Structural layer (execution-sensitive; check the false-positive gate):**
   - Canonical abstract SaaS hero (centered headline + subhead + two generic CTAs + abstract 3D/gradient mock + logo strip). *Not slop when* a specific real product view, live metric, or real artifact sits directly below a focused headline with one concrete primary CTA.
   - Equal three-box icon feature grid ("Features / Why choose us") with vague 2-word titles. *Not slop when* the product genuinely has three parallel user actions or plans backed by concrete differences.
   - Arbitrary bento dashboard or card-inside-card clutter where density hides the primary decision. *Not slop when* modules map cleanly to distinct operator tasks with clear hierarchy.
   - Redundant subtitles, wrappers, or repeated totals: try deleting an element before rewriting it; keep it only if deletion removes a real distinction, instruction, accessible name, or recovery action.
3. **Visual and mechanical layer:**
   - Brand-hue drift (default blue/indigo/violet buttons smuggled into a non-blue brand).
   - Hard CSS floor violations: literal colors/fonts outside `:root`, `overflow-x: hidden` or `100vw` instead of `overflow-x: clip`, missing `minmax(0, 1fr)` on image grids, missing `min-width: 0; overflow-wrap: break-word` on display headings, single italic words inside roman headings, or uncapped containers stretching awkwardly at 1920px.

## 3. Adversarial worst-case data stress-test

Demo data is unconsciously chosen to flatter the layout ("Jane Doe", "12 items", every optional field filled). Test every component and screen against realistic production worst cases (never fake `"aaaaaaa"` spam):

- **Long realistic strings:** Long hyphenated names (`Aleksandra Wisniewska-Kowalczyk`), unbreakable emails (`bartholomew.fitzgerald@northwind-industries-holdings.example.com`), long translated labels or German/Dutch compounds, and non-Latin scripts.
- **Short and missing values:** One-letter or two-letter names (`Jo`), missing avatars, missing subtitles, optional metadata absent (watch for orphaned separators or collapsed heights).
- **Boundary counts and numbers:** `0` items (empty state with next action), `1` item (avoid `"1 members"` pluralization bugs), and large counts (`1,284` or `99,420`, checking `tabular-nums` alignment and badge overflow).
- **Viewport and neutral starting state:** Check desktop (1280x800 hero above the fold), ultrawide (1920px grows gutters, not text measure), and mobile (375px with zero horizontal scroll). Test operational views from a neutral starting state, not with the target drawer or filter pre-opened.
- **Overflow strategy:** Decide explicitly per field between single-line truncation with full-text access (`min-width: 0`, tooltip/detail view), controlled wrapping, or `line-clamp` (2 to 3 lines max), never silent clipping that hides meaning.

When auditing an interactive app or prototype, offer or wire a temporary "Demo data / Worst case" toggle so every break is immediately reproducible.

## 4. Reporting format

Report clearly in this order:
1. **Verified mechanical findings** (from `ui_slop_lint.py` and contrast checks).
2. **Conceptual and structural issues** (ranked deepest first, noting any patterns intentionally kept because they passed the false-positive gate).
3. **Worst-case stress-test failures** (exact input/viewport, observed failure signature, and minimal fix).
4. **What was verified live in a browser versus inspected only in code.**


## Files of this skill

When a step names one of these files, write it to that path first, in a folder of your own.

### `scripts/ui_slop_lint.py`

~~~~~python
#!/usr/bin/env python3
"""
ui_slop_lint.py: Offline static UI slop scanner and WCAG 2.1 contrast checker.

Zero external dependencies, no network calls, no subprocesses.
Inspired by agshinrajabov/no-slop-design (MIT) and Nutlope/hallmark (MIT).

Usage:
  python3 -I ui_slop_lint.py path/to/src
  python3 -I ui_slop_lint.py index.html styles.css --strict --json
  python3 -I ui_slop_lint.py --contrast "#E6DFD3" "#141210"
"""
from __future__ import annotations

import argparse
import json
import os
import re
import sys
from collections import Counter
from pathlib import Path

EXTS = {
    ".html", ".htm", ".css", ".scss", ".sass", ".less",
    ".jsx", ".tsx", ".js", ".ts", ".vue", ".svelte", ".astro",
}
SKIP_DIRS = {
    "node_modules", ".git", "dist", "build", ".next", ".nuxt",
    "out", "coverage", "vendor", "__pycache__", ".venv",
}

# (rule_id, severity, regex, message)
LINE_RULES = [
    (
        "purple-indigo-gradient",
        "HIGH",
        re.compile(
            r"(from-(violet|purple|indigo|fuchsia)-\d+|to-(violet|purple|indigo|fuchsia|pink)-\d+|"
            r"linear-gradient\([^)]*(#(7c3aed|8b5cf6|a855f7|6366f1|4f46e5|c084fc|d946ef|ec4899)|"
            r"\b(violet|purple|indigo|fuchsia)\b))",
            re.IGNORECASE,
        ),
        "Purple/indigo/violet gradient detected (common AI-slop signature).",
    ),
    (
        "gradient-clipped-text",
        "HIGH",
        re.compile(
            r"(bg-clip-text\s+text-transparent|text-transparent\s+bg-clip-text|-webkit-background-clip:\s*text)",
            re.IGNORECASE,
        ),
        "Gradient-clipped headline text detected.",
    ),
    (
        "oversized-glow-blob",
        "HIGH",
        re.compile(
            r"(blur-(2xl|3xl)|filter:\s*blur\(([6-9]\d|\d{3,})px\))",
            re.IGNORECASE,
        ),
        "Oversized blurred glow orb/blob detected.",
    ),
    (
        "neon-halo-shadow",
        "MED",
        re.compile(
            r"box-shadow\s*:\s*0\s+0\s+(1[6-9]|[2-9]\d|\d{3,})px\b",
            re.IGNORECASE,
        ),
        "Symmetric glowing box-shadow halo detected; prefer directional elevation.",
    ),
    (
        "transition-all",
        "HIGH",
        re.compile(r"\btransition\s*:\s*all\b|\btransition-all\b", re.IGNORECASE),
        "transition: all animates layout properties; list explicit properties (transform, opacity).",
    ),
    (
        "viewport-width-100vw",
        "HIGH",
        re.compile(r"\b100vw\b", re.IGNORECASE),
        "100vw causes horizontal overflow when scrollbars appear; use 100% and overflow-x: clip.",
    ),
    (
        "root-overflow-hidden",
        "MED",
        re.compile(r"(html|body)[^{]*\{[^}]*overflow-x\s*:\s*hidden", re.IGNORECASE),
        "overflow-x: hidden on html/body breaks position: sticky; prefer overflow-x: clip.",
    ),
    (
        "glassmorphism-blur",
        "MED",
        re.compile(r"backdrop-filter\s*:\s*blur\(|backdrop-blur-(md|lg|xl|2xl|3xl)", re.IGNORECASE),
        "Frosted glassmorphism blur detected; verify it is intentional and not card-wide slop.",
    ),
    (
        "hover-scale-card",
        "LOW",
        re.compile(r"hover:scale-10[5-9]|hover:scale-1[1-9]\d", re.IGNORECASE),
        "Aggressive hover scale detected; keep hover states crisp and restrained.",
    ),
    (
        "decorative-arrow-label",
        "LOW",
        re.compile(r">\s*[^<]{1,40}\s*(->|\u2192)\s*<"),
        "Trailing arrow glued to UI link/button text; check if decorative chrome.",
    ),
    (
        "middle-dot-chain",
        "LOW",
        re.compile(r"\u00b7[^<\n]{1,40}\u00b7"),
        "Repeated middle-dot metadata chain detected; consider spacing or short labels.",
    ),
    (
        "em-or-en-dash-copy",
        "MED",
        re.compile(r"[\u2013\u2014]"),
        "Em dash or en dash found; replace with comma, period, colon, or parentheses.",
    ),
    (
        "pulse-status-dot",
        "LOW",
        re.compile(r"animate-pulse|animate-ping", re.IGNORECASE),
        "Pulsing/pinging indicator detected; reserve for truly live/active state, not idle chrome.",
    ),
]


def parse_hex(color: str) -> tuple[int, int, int]:
    s = color.strip().lstrip("#")
    if len(s) == 3:
        s = "".join(c * 2 for c in s)
    if len(s) != 6 or not re.fullmatch(r"[0-9a-fA-F]{6}", s):
        raise ValueError(f"Invalid hex color: {color!r} (expected #RGB or #RRGGBB)")
    return int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16)


def rel_luminance(rgb: tuple[int, int, int]) -> float:
    def channel(v: int) -> float:
        x = v / 255.0
        return x / 12.92 if x <= 0.03928 else ((x + 0.055) / 1.055) ** 2.4

    r, g, b = rgb
    return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)


def contrast_ratio(fg: str, bg: str) -> float:
    l1 = rel_luminance(parse_hex(fg))
    l2 = rel_luminance(parse_hex(bg))
    hi, lo = max(l1, l2), min(l1, l2)
    return (hi + 0.05) / (lo + 0.05)


def collect_files(paths: list[str]) -> list[Path]:
    found: list[Path] = []
    for raw in paths:
        p = Path(raw)
        if not p.exists():
            print(f"Warning: path not found: {raw}", file=sys.stderr)
            continue
        if p.is_file():
            if p.suffix.lower() in EXTS:
                found.append(p)
        else:
            for root, dirs, files in os.walk(p):
                dirs[:] = [d for d in dirs if d not in SKIP_DIRS]
                for fn in sorted(files):
                    fp = Path(root) / fn
                    if fp.suffix.lower() in EXTS:
                        found.append(fp)
    return found


def scan_file(path: Path) -> tuple[list[dict], dict]:
    findings: list[dict] = []
    text = path.read_text(encoding="utf-8", errors="replace")
    lines = text.splitlines()

    for idx, line in enumerate(lines, start=1):
        for rule_id, sev, rx, msg in LINE_RULES:
            if rx.search(line):
                findings.append({
                    "file": str(path),
                    "line": idx,
                    "severity": sev,
                    "rule": rule_id,
                    "message": msg,
                    "snippet": line.strip()[:120],
                })

    meta = {
        "has_css": path.suffix.lower() in {".css", ".scss", ".sass", ".less"} or "<style" in text.lower(),
        "has_focus_visible": ":focus-visible" in text or "focus-visible:" in text,
        "has_reduced_motion": "prefers-reduced-motion" in text or "motion-reduce:" in text,
        "has_animations": bool(re.search(r"@keyframes|\banimation\s*:|\btransition\s*:|\btransition-", text)),
        "has_root_tokens": ":root" in text or "@theme" in text,
    }

    # Check raw hex literals in pure CSS files outside :root / @theme blocks
    if path.suffix.lower() in {".css", ".scss"}:
        in_root = False
        brace_depth = 0
        raw_hex_lines = []
        for idx, line in enumerate(lines, start=1):
            if re.search(r"(:root|@theme)\b", line):
                in_root = True
            if in_root:
                brace_depth += line.count("{") - line.count("}")
                if brace_depth <= 0 and "}" in line:
                    in_root = False
                    brace_depth = 0
                continue
            if re.search(r"#[0-9a-fA-F]{3,8}\b", line) and not line.strip().startswith(("/*", "*", "//")):
                raw_hex_lines.append(idx)
        if len(raw_hex_lines) >= 4:
            findings.append({
                "file": str(path),
                "line": raw_hex_lines[0],
                "severity": "MED",
                "rule": "un-tokenized-hex-colors",
                "message": f"{len(raw_hex_lines)} raw hex color lines outside :root/@theme; route palette through CSS tokens.",
                "snippet": f"lines: {raw_hex_lines[:6]}",
            })

    return findings, meta


def main() -> int:
    ap = argparse.ArgumentParser(description="Offline UI slop scanner and WCAG 2.1 contrast checker.")
    ap.add_argument("paths", nargs="*", help="Files or directories to scan.")
    ap.add_argument("--contrast", nargs=2, metavar=("FG_HEX", "BG_HEX"), help="Calculate WCAG contrast ratio.")
    ap.add_argument("--json", action="store_true", help="Output JSON.")
    ap.add_argument("--strict", action="store_true", help="Exit 1 if any HIGH finding is reported.")
    args = ap.parse_args()

    if args.contrast:
        fg, bg = args.contrast
        ratio = contrast_ratio(fg, bg)
        result = {
            "foreground": fg,
            "background": bg,
            "ratio": round(ratio, 2),
            "aa_normal_4_5": ratio >= 4.5,
            "aa_large_or_ui_3_0": ratio >= 3.0,
            "aaa_normal_7_0": ratio >= 7.0,
        }
        if args.json:
            print(json.dumps(result, indent=2))
        else:
            print(
                f"Contrast {fg} on {bg}: {result['ratio']}:1 | "
                f"AA text (>=4.5): {'PASS' if result['aa_normal_4_5'] else 'FAIL'} | "
                f"AA large/UI (>=3.0): {'PASS' if result['aa_large_or_ui_3_0'] else 'FAIL'} | "
                f"AAA (>=7.0): {'PASS' if result['aaa_normal_7_0'] else 'FAIL'}"
            )
        return 0 if result["aa_normal_4_5"] else 1

    if not args.paths:
        ap.print_help()
        return 2

    files = collect_files(args.paths)
    all_findings: list[dict] = []
    any_css = False
    any_focus_visible = False
    any_animations = False
    any_reduced_motion = False

    for fp in files:
        flist, meta = scan_file(fp)
        all_findings.extend(flist)
        any_css = any_css or meta["has_css"]
        any_focus_visible = any_focus_visible or meta["has_focus_visible"]
        any_animations = any_animations or meta["has_animations"]
        any_reduced_motion = any_reduced_motion or meta["has_reduced_motion"]

    if any_css and not any_focus_visible:
        all_findings.append({
            "file": "(project)",
            "line": 0,
            "severity": "HIGH",
            "rule": "missing-focus-visible",
            "message": "No :focus-visible styling found across scanned stylesheets/templates.",
            "snippet": "",
        })
    if any_animations and not any_reduced_motion:
        all_findings.append({
            "file": "(project)",
            "line": 0,
            "severity": "HIGH",
            "rule": "missing-reduced-motion",
            "message": "Animations/transitions detected with no prefers-reduced-motion fallback.",
            "snippet": "",
        })

    counts = Counter(f["severity"] for f in all_findings)
    if args.json:
        print(json.dumps({"files_scanned": len(files), "counts": dict(counts), "findings": all_findings}, indent=2))
    else:
        print(f"Scanned {len(files)} file(s): HIGH={counts['HIGH']} MED={counts['MED']} LOW={counts['LOW']}")
        for f in all_findings:
            loc = f"{f['file']}:{f['line']}" if f["line"] else f["file"]
            print(f"[{f['severity']}] {f['rule']} at {loc}: {f['message']}")
            if f["snippet"]:
                print(f"    {f['snippet']}")

    if args.strict and counts["HIGH"] > 0:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
~~~~~
