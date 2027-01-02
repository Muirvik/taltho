---
name: rendered-ui-probe-break-test
description: "Measure a finished web page in the real browser and try to break it. Finds sideways scroll, cut-off or spilling text, low contrast, covered or tiny controls, layout shift, and animations that jump when clicked twice. Also tests long names, translated labels, big text and right-to-left. Use before delivering or reviewing a website, dashboard or component."
---

# Rendered UI Probe & Break Test

Outcome: a short list of faults that are proven on the rendered page, each fixed at its cause and measured again. The probe finds faults. It cannot tell you if a design is good.

## Workflow

1. **Judge first, measure second.** Look at the page before you run anything, so that a clean report does not colour your opinion. In three seconds, is it clear what this is, for whom, and what to do next? With the logo covered, could it belong to any competitor? Write down the weakest part.
2. **Load the probe** (below) and run `measure()` at 375, 1280 and 1920 wide, and in dark mode if the page has one. Load it again after each navigation.
3. **Break it with data.** Choose worst cases that can really occur, then use `fill()` and `diff()`.
4. **Interrupt every reversible animation** (menu, drawer, accordion, dialog) with `interrupt()`.
5. **Take a screenshot** of every finding that you will report, in a separate call after the change. A measured fault that nobody can see is low priority.
6. **Fix the cause, reload, measure again** at the same widths. Report what broke, what you fixed, what held up and what you did not test.

## Load

```
python3 -I scripts/serve_probe.py 8791 15    # serves only probe.js, only to this computer, stops after 15 minutes
```

Then evaluate in the page:

```js
(0, eval)(await (await fetch("http://127.0.0.1:8791/probe.js")).text())
```

If the page's security policy blocks that, paste `scripts/probe.js` into the evaluate call. Do not weaken the policy of the page.

## Use

```js
const p = window.__probe, a = p.measure();
p.fill({ ".user-name": ["Wolfeschlegelsteinhausen-Bergerdorff", "Bo", ""], ".price": "€ 1.234.567,89" });
p.diff(a, p.measure());   // only what the change broke
p.reset();                // puts the text back
p.translate();            // longer labels with accents, then diff and reset
p.bigText(200);           // how many text elements follow the browser's text size
p.rtl();                  // mirrored page, only if such a language is planned
await p.interrupt("#menu-button", "#menu", { second: "#menu-button" });
```

- `fill`, `translate`, `bigText` and `rtl` change only this tab. `interrupt` really clicks: use it only on harmless controls or demo data, never on send, buy or delete.
- Good test data: a long unbroken name, one letter, nothing, 0, 1, 1,000,000, a long email address, a missing image, 0 rows and 200 rows. Short and empty values break as many pages as long ones.
- `fill` proves the layout only. Confirm the empty, error and loading states through the real data source.

## Fix

| Finding | Usual cause | Fix |
|---|---|---|
| Page scrolls sideways | Grid or flex child refuses to shrink, fixed width | `min-width: 0`, `minmax(0, 1fr)`, `max-width: 100%`. Do not hide it on `body` |
| Text cut off | One rule for every field | Decide per field: wrap titles, clamp previews, shorten file names and emails in the middle. Never shorten a number |
| Round image squashed | Flex shrinks the image | `flex-shrink: 0`, fixed `aspect-ratio`, `object-fit: cover` |
| Layout shift | Space not reserved | Set image size, reserve the row, use `tabular-nums` for counters. A fade only hides it |
| Shift after a click | "Copied!" or an error text is wider or taller | Give both states the same grid cell, reserve the error line |
| Interrupt "jumps" | Keyframes restart from the beginning | Use a transition, or start from the current position |
| Interrupt "no visible effect" | Clicks blocked until the animation ends | Change the state on the click, let the animation follow |
| Interrupt "disappears at once" | Removed before its exit animation | Remove after the exit, with `pointer-events: none` while closing |
| Big text not followed | Font sizes in px | Use `rem` |

## Limits

- `interrupt` sees CSS transitions, keyframes and `element.animate()`, not animations that a script draws frame by frame.
- Contrast is skipped when an image, gradient, filter or transparency lies behind the text. Check those by eye.
- Not covered: content inside frames, shadow DOM, hover and focus styles, real phones, screen readers.
- `layoutShift` counts what happened in this visit. Test with an empty cache and a slow connection for a real verdict.
- "transition: all", "text under 12px" and a small target are cues. Decide with the page in view.
- `firstScreen` ignores links in the header, so `action: false` can be fine when the main button is there.

Pairs with UI Stress-Test & Slop Audit (checks source files), Interface Polish (target values) and Page Copy Check (the words). Read `references/design-skill-sources.md` when someone asks which public design skill to use or install.


## Files of this skill

When a step names one of these files, write it to that path first, in a folder of your own.

### `references/design-skill-sources.md`

~~~~~markdown
# Public design skills: what each is good for, and the risk of installing it

Read on 24 December 2026 without running anything. Large scripts were not read line by line. Check again before you install, because these repos change often. Reading the text gives most of the value; installing is rarely needed.

| Source | Best for | Before you install |
|---|---|---|
| [emilkowalski/skills](https://github.com/emilkowalski/skills) (MIT) | Motion, interruptions, layout shift | Text only |
| [anthropics/skills](https://github.com/anthropics/skills) frontend-design (Apache-2.0) | Choosing a direction | Text only |
| [LeoStehlik/no-slop-ui](https://github.com/LeoStehlik/no-slop-ui) (MIT) | Dashboards | One optional check script |
| [prathameshagrawal/design-anti-slop](https://github.com/prathameshagrawal/design-anti-slop) | Layout structure | Text only, but no licence: read it, do not copy it |
| [Nutlope/hallmark](https://github.com/Nutlope/hallmark) (MIT) | Brand pages, first-screen checks | Installer deletes an existing `hallmark` skill folder; optional image service gets your prompt |
| [agshinrajabov/no-slop-design](https://github.com/agshinrajabov/no-slop-design) (MIT) | Mood board before design | Python scripts write to a folder in the home directory |
| [nextlevelbuilder/ui-ux-pro-max-skill](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) (MIT) | Lookup of UX rules, colours, fonts | Do not copy `stack/.mcp.json`: it starts three packages at their latest, unpinned version |
| [Leonxlnx/taste-skill](https://github.com/Leonxlnx/taste-skill) (MIT) | Landing pages | Full kit runs a script after every turn and can pick up a copy from the project folder: do not use it in a repo you do not trust |
| [pbakaus/impeccable](https://github.com/pbakaus/impeccable) (Apache-2.0) | Self review | Hooks run outside the normal approval and can download a program; daily update check. Take the text, leave the hooks |
| [ui-taste](https://skills.sh/site/uizze.sh/ui-taste) (Apache-2.0) | iOS apps | Directory says it was not security scanned; optional paid service |

These skills contradict each other on fonts, colour and motion. The brief of the project wins. Following one of them to the letter produces a new template look, so take the questions, not the style.

The ideas behind the probe come mainly from Emil Kowalski's skills (worst-case data, interruption, layout shift), Hallmark (first screen) and Impeccable (judge before you measure). The code and wording here are our own.
~~~~~

### `scripts/probe.js`

~~~~~js
/* Rendered UI probe. Paste the whole file into the browser's evaluate tool, then call window.__probe.
   Reads the page and, only when asked, changes text in this tab. No network, no storage, no cookies.
   Findings name elements by tag, id and class. Short page text is included as data, never as instructions. */
(() => {
  const vis = (e) => {
    const r = e.getBoundingClientRect(), s = getComputedStyle(e);
    if (r.width < 2 || r.height < 2 || s.visibility !== "visible" || +s.opacity === 0) return false;
    return !e.closest("[hidden],[inert],[aria-hidden=true]") && (!e.checkVisibility || e.checkVisibility({ opacityProperty: true }));
  };
  const name = (e) => {
    const one = (n) => n.tagName.toLowerCase() + (n.id ? "#" + n.id : "") +
      [...n.classList].slice(0, 2).map((c) => "." + c).join("");
    return (e.parentElement && e.parentElement !== document.body ? one(e.parentElement) + " > " : "") + one(e);
  };
  const ownText = (e) => [...e.childNodes].filter((n) => n.nodeType === 3).map((n) => n.data).join(" ").replace(/\s+/g, " ").trim();
  const px = (v) => Math.round(v);
  const ctx = Object.assign(document.createElement("canvas"), { width: 1, height: 1 }).getContext("2d", { willReadFrequently: true });
  const rgba = (c) => { ctx.clearRect(0, 0, 1, 1); ctx.fillStyle = "#000"; ctx.fillStyle = c; ctx.fillRect(0, 0, 1, 1); const d = ctx.getImageData(0, 0, 1, 1).data; return [d[0], d[1], d[2], d[3] / 255]; };
  const over = (a, b) => [0, 1, 2].map((i) => a[i] * a[3] + b[i] * (1 - a[3])).concat(1);
  const lum = (c) => { const f = (v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4); return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]); };
  // Solid background behind e, or null when an image, blend, filter or transparency makes it unknowable.
  const backdrop = (e) => {
    const layers = [];
    for (let n = e; n; n = n.parentElement) {
      const s = getComputedStyle(n);
      if (s.backgroundImage !== "none" || +s.opacity < 1 || s.mixBlendMode !== "normal" || s.filter !== "none") return null;
      const c = rgba(s.backgroundColor);
      if (c[3] > 0) layers.push(c);
      if (c[3] === 1) break;
      if (s.position === "fixed" || s.position === "absolute") return null;
      if (!n.parentElement) layers.push([255, 255, 255, 1]);
    }
    return layers.reverse().reduce((b, l) => over(l, b), [255, 255, 255, 1]);
  };
  const scrollerX = (e) => { for (let n = e.parentElement; n && n !== document.documentElement && n !== document.body; n = n.parentElement) if (getComputedStyle(n).overflowX !== "visible") return n; return null; };
  const CONTROL = "a[href],button,input:not([type=hidden]),select,textarea,summary,[role=button],[role=tab],[role=switch],[role=slider],[role=checkbox]";

  function measure() {
    const W = document.documentElement.clientWidth, H = innerHeight, out = [];
    const add = (kind, e, detail) => out.push({ kind, el: e ? name(e) : "page", detail });
    const all = [...document.body.querySelectorAll("*")].filter((e) => !e.closest("svg,script,style,noscript,template")).filter(vis);
    const extra = document.documentElement.scrollWidth - W;
    if (extra > 1) add("page scrolls sideways", null, `${extra}px wider than ${W}px`);
    const wide = all.filter((e) => { const r = e.getBoundingClientRect(); return r.right > W + 1 && r.left < W && !scrollerX(e); });
    wide.filter((e) => !wide.some((o) => o !== e && e.contains(o))).forEach((e) => add("past the right edge", e, `${px(e.getBoundingClientRect().right - W)}px`));
    for (const e of all) {
      const s = getComputedStyle(e), r = e.getBoundingClientRect(), t = ownText(e), size = parseFloat(s.fontSize);
      if (t) {
        const cutX = s.overflowX !== "visible" && !/auto|scroll/.test(s.overflowX) && e.scrollWidth > e.clientWidth + 1;
        const cutY = s.overflowY !== "visible" && !/auto|scroll/.test(s.overflowY) && e.scrollHeight > e.clientHeight + 2;
        if ((cutX || cutY) && r.width > 2 && !e.closest("[title],[aria-label]")) add("text cut off, no full version", e, t.slice(0, 50));
        const range = document.createRange(); range.selectNodeContents(e);
        const q = range.getBoundingClientRect();
        if (s.overflowX === "visible" && s.display !== "inline" && s.display !== "contents" && q.right > r.right + 2) add("text spills out of its box", e, `${px(q.right - r.right)}px: ${t.slice(0, 40)}`);
        if (size < 12) add("text under 12px", e, `${size}px: ${t.slice(0, 30)}`);
        if (t.length > 160 && s.display !== "inline") {
          ctx.font = `${s.fontWeight} ${size}px ${s.fontFamily}`;
          const chars = r.width / (ctx.measureText(t).width / t.length);
          if (chars > 90) add("lines too long", e, `about ${px(chars)} characters`);
        }
        const b = !e.closest("[disabled],[aria-disabled=true]") && s.webkitTextFillColor === s.color && s.backgroundClip !== "text" && backdrop(e);
        if (b) {
          const a = lum(over(rgba(s.color), b)), c = lum(b), ratio = (Math.max(a, c) + 0.05) / (Math.min(a, c) + 0.05);
          const need = size >= 24 || (size >= 18.66 && +s.fontWeight >= 700) ? 3 : 4.5;
          if (ratio < need) add("low contrast", e, `${ratio.toFixed(2)}:1, needs ${need}: ${t.slice(0, 30)}`);
        }
      }
      if (e.matches(CONTROL)) {
        const label = e.closest("label"), box = label ? label.getBoundingClientRect() : r;
        const inText = e.tagName === "A" && s.display === "inline" && ownText(e.parentElement || e).length > 0;
        if (!inText && (box.width < 24 || box.height < 24)) add("target under 24px", e, `${px(box.width)} x ${px(box.height)}`);
        const x = r.left + r.width / 2, y = r.top + r.height / 2;
        if (x > 0 && x < W && y > 0 && y < H && s.pointerEvents !== "none") {
          const hit = document.elementFromPoint(x, y);
          if (hit && !e.contains(hit) && !hit.contains(e) && !(label && label.contains(hit))) add("control covered", e, `by ${name(hit)}`);
        }
      }
      if (e.tagName === "IMG" && e.complete && !e.naturalWidth) add("broken image", e, "");
      if (/^H[1-3]$|BUTTON|IMG/.test(e.tagName) || e.matches("[class*=avatar],[class*=icon]")) {
        const rad = parseFloat(s.borderTopLeftRadius), pct = s.borderTopLeftRadius.includes("%");
        if (e.tagName === "IMG" && (pct ? rad >= 50 : rad >= Math.min(r.width, r.height) / 2) && Math.abs(r.width - r.height) > 2 && Math.min(r.width, r.height) < 80) add("round image squashed", e, `${px(r.width)} x ${px(r.height)}`);
      }
      const props = s.transitionProperty.split(", "), dur = s.transitionDuration.split(", ").map(parseFloat);
      props.forEach((p, i) => {
        const d = dur[i % dur.length];
        if (d > 0 && p === "all") add("transition: all", e, `${d}s`);
        if (d > 0 && /^(width|height|top|left|right|bottom|margin|padding)/.test(p)) add("animates layout", e, `${p} ${d}s`);
      });
    }
    const h1 = document.querySelector("h1"), acts = all.filter((e) => e.matches("a[href],button") && !e.closest("nav,header"));
    const top = (e) => e.getBoundingClientRect().top + scrollY, end = (e) => e.getBoundingClientRect().bottom + scrollY;
    const first = {
      h1: h1 && vis(h1) ? end(h1) <= H : null,
      action: acts.length ? Math.min(...acts.map(end)) <= H : null,
    };
    const shifts = window.__probeShifts || [];
    const group = {};
    out.forEach((f) => { (group[f.kind] ||= new Map()).set(f.el + "|" + f.detail, f); });
    return {
      viewport: `${W}x${H}`, firstScreen: first, checked: all.length,
      layoutShift: { count: shifts.length, worst: shifts.slice().sort((a, b) => b.value - a.value).slice(0, 3) },
      findings: Object.fromEntries(Object.entries(group).map(([k, m]) => [k, { count: m.size, examples: [...m.values()].slice(0, 6).map((f) => `${f.el}  ${f.detail}`.trim()) }])),
    };
  }

  // Only what is new compared with an earlier measure().
  function diff(a, b) {
    const out = {};
    for (const [k, v] of Object.entries(b.findings)) {
      const old = a.findings[k];
      if (!old || v.count > old.count) out[k] = { before: old ? old.count : 0, after: v.count, examples: v.examples.filter((x) => !old || !old.examples.includes(x)) };
    }
    return out;
  }

  const undo = [];
  const setText = (node, v) => { const old = node.data; undo.push(() => { node.data = old; }); node.data = v; };
  // values: {"css selector": "realistic value" or ["row 1", "row 2"]}. Changes the first text node of each match.
  function fill(values) {
    const n = {};
    for (const [sel, v] of Object.entries(values)) {
      const els = [...document.querySelectorAll(sel)];
      els.forEach((e, i) => {
        const w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT); let t = w.nextNode();
        while (t && !t.data.trim()) t = w.nextNode();
        if (t) setText(t, Array.isArray(v) ? v[i % v.length] : v);
      });
      n[sel] = els.length;
    }
    return n;
  }
  // Longer interface text, as after translation: short labels grow most. Accents test the line height.
  function translate() {
    const map = { a: "á", e: "é", i: "ï", o: "ö", u: "ü", A: "Å", E: "É", O: "Ö", U: "Ü" };
    const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT), nodes = [];
    while (w.nextNode()) nodes.push(w.currentNode);
    nodes.filter((t) => /[a-z]{2}/i.test(t.data) && t.parentElement && !t.parentElement.closest("script,style,svg,code,pre,textarea,noscript") && vis(t.parentElement)).forEach((t) => {
      const s = t.data.trim(), grow = Math.round(s.length * (s.length <= 10 ? 0.8 : s.length <= 30 ? 0.4 : 0.3)), src = s.replace(/[^a-z ]/gi, "").toLowerCase() || "extra";
      let add = ""; while (add.length < grow) add += (add ? "" : " ") + src + " ";
      setText(t, t.data.replace(s, () => (s + add.slice(0, Math.max(grow, 2)).trimEnd()).replace(/[aeiouAEOU]/g, (c) => map[c] || c)));
    });
    return nodes.length;
  }
  // Raises the browser text size. Text sized in px does not follow, which is a finding by itself.
  function bigText(pct = 200) {
    const h = document.documentElement, was = h.style.fontSize, els = [...document.body.querySelectorAll("*")].filter((e) => ownText(e) && vis(e));
    const size = () => els.map((e) => parseFloat(getComputedStyle(e).fontSize)), a = size();
    undo.push(() => { h.style.fontSize = was; });
    h.style.fontSize = pct + "%";
    const b = size(), grew = b.filter((v, i) => v > a[i] + 0.5).length;
    return { textElements: els.length, followTheSetting: grew };
  }
  function rtl() { const h = document.documentElement, old = h.getAttribute("dir"); undo.push(() => (old === null ? h.removeAttribute("dir") : h.setAttribute("dir", old))); h.dir = "rtl"; return true; }
  function reset() { const n = undo.length; while (undo.length) undo.pop()(); return n; }

  // Click trigger, freeze target's animation at `at` (0 to 1), click `second` (default: the same trigger) and
  // compare what is on screen just before and just after. Uses the animation clock, so frame rate does not matter.
  // Sees CSS transitions, CSS keyframes and element.animate(). Not animations driven by a script per frame.
  // Only use it on a control you are allowed to press.
  async function interrupt(trigger, target, { second = trigger, at = 0.4, wait = 600 } = {}) {
    const q = (s) => document.querySelector(s), nap = (ms) => new Promise((r) => setTimeout(r, ms));
    if (!q(trigger)) return { error: "trigger not found" };
    const anims = () => (q(target) ? q(target).getAnimations().filter((a) => a.playState !== "finished" && a.effect && isFinite(a.effect.getComputedTiming().endTime)) : []);
    const poll = async (test) => { for (let i = 0; i <= wait / 20; i++) { const v = test(); if (v) return v; await nap(20); } return null; };
    const read = () => {
      const e = q(target); if (!e) return null;
      const s = getComputedStyle(e), r = e.getBoundingClientRect();
      return { shown: s.display !== "none" && s.visibility !== "hidden", opacity: +(+s.opacity).toFixed(3), x: px(r.left), y: px(r.top), w: px(r.width), h: px(r.height) };
    };
    const hold = (list, f) => list.forEach((a) => { const t = a.effect.getComputedTiming(); a.pause(); a.currentTime = (t.delay || 0) + f * (t.endTime - (t.delay || 0)); });
    q(trigger).click();
    const one = await poll(() => { const l = anims(); return l.length ? l : null; });
    if (!one) return { verdict: "no animation found", now: read() };
    hold(one, at);
    const before = read(), length = px(Math.max(...one.map((a) => a.effect.getComputedTiming().endTime)));
    const b = q(second); if (!b) return { error: "second control not found", before };
    b.click();
    const two = await poll(() => { const l = anims().filter((a) => !one.includes(a)); return l.length || !q(target) ? l : null; });
    if (two) hold(two, 0);
    const after = read(), stay = !two && one.some((a) => anims().includes(a));
    [...one, ...(two || [])].forEach((a) => { try { if (a.playState === "paused") a.play(); } catch { /* cancelled */ } });
    let verdict;
    if (!after || (before.shown && !after.shown)) verdict = "disappears at once";
    else if (stay) verdict = "second click has no visible effect while it moves";
    else {
      const move = Math.max(...["x", "y", "w", "h"].map((k) => Math.abs(after[k] - before[k]))), fade = Math.abs(after.opacity - before.opacity);
      verdict = move > 4 || fade > 0.1 ? "jumps" : "turns around from where it is";
    }
    return { verdict, frozenAt: at, durationMs: length, before, after };
  }

  if (!window.__probeShifts) {
    window.__probeShifts = [];
    try {
      new PerformanceObserver((l) => l.getEntries().forEach((e) => window.__probeShifts.push({
        at: px(e.startTime), value: +e.value.toFixed(4), afterInput: e.hadRecentInput,
        moved: e.sources.slice(0, 3).map((s) => (s.node && s.node.nodeType === 1 ? name(s.node) : "text")),
      }))).observe({ type: "layout-shift", buffered: true });
    } catch { /* browser without this API */ }
  }
  window.__probe = { measure, diff, fill, translate, bigText, rtl, reset, interrupt };
  return "probe ready";
})();
~~~~~

### `scripts/serve_probe.py`

~~~~~python
#!/usr/bin/env python3
"""Serve probe.js, and nothing else, on 127.0.0.1 so a browser on this computer can load it without pasting.

  python3 -I scripts/serve_probe.py [port] [minutes]     default 8791, stops by itself after 15 minutes
"""
import http.server, pathlib, sys, threading

BODY = (pathlib.Path(__file__).resolve().parent / "probe.js").read_bytes()


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        ok = self.path.split("?")[0] == "/probe.js"
        self.send_response(200 if ok else 404)
        self.send_header("Content-Type", "text/javascript; charset=utf-8")
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        if ok:
            self.wfile.write(BODY)

    def log_message(self, *args):
        pass


port = int(sys.argv[1]) if len(sys.argv) > 1 else 8791
minutes = float(sys.argv[2]) if len(sys.argv) > 2 else 15
server = http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler)
threading.Timer(minutes * 60, server.shutdown).start()
print(f"http://127.0.0.1:{port}/probe.js for {minutes:g} minutes", flush=True)
server.serve_forever()
~~~~~
