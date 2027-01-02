---
name: slop-sans-ai-cliche-taxonomy
description: "Spot, explain and fix stock AI-cliché phrases using the Slop Sans taxonomy (tech buzzwords, email/outreach, social/LinkedIn, technical docs, filler, hype), plus its OpenType typography technique and detection philosophy. Use when writing or auditing English prose for AI-slop tells, or when someone asks about Slop Sans, AI-text detection, or whether a phrase is a cliché."
---

# Slop Sans & AI Cliché Taxonomy

Grounded in Slop Sans by Michael Ryaboy / Context.dev (github.com/context-dot-dev/slopsans, editor at slopsans.context.dev): a 697 KB OpenType font that underlines AI clichés as you type. Use this skill to spot, explain and fix stock AI phrasing, and to know what Slop Sans can and cannot prove.

## 1. When to use

- Writing or editing English prose (emails, posts, docs, articles, landing copy) and you need a concrete list of AI-cliché tells.
- Auditing a draft for "sounds like AI" phrases before shipping.
- Someone asks about Slop Sans, AI-text detection, or whether a phrase is a cliché.

For an automated sweep of a delivered page use the `page-copy-check` skill; for a full bilingual rewrite use `Humanizer Copy & Anti-AI Writing`.

## 2. The cliché taxonomy

Full machine-readable list: `source/phrases.txt` in github.com/context-dot-dev/slopsans (113 template lines). The recurring families, with representative examples:

- **Tech/business buzzwords:** "delve into the intricacies", "a rich tapestry of", "in today's rapidly evolving landscape", "unlock/unleash the power of", "leverage cutting-edge technology", "revolutionize the way", "game-changer", "paradigm shift", "a testament to", "at the heart of".
- **Email/outreach:** "hope this email finds you well", "I'm reaching out to", "please don't hesitate to reach out", "looking forward to hearing from you", "touch base", "circle back", "move the needle", "at your earliest convenience", "just wanted to follow up".
- **Social/LinkedIn:** "hot take:", "let that sink in", "drop a comment below", "follow for more", "what are your thoughts", "agree or disagree", "tag someone who", "save this post", "the future is here", "progress over perfection".
- **Technical/docs:** "in this tutorial, we'll", "let's dive in", "robust and scalable", "seamless integration", "works out of the box", "under the hood", "best practices", "step-by-step guide", "as an AI language model", "great question", "I hope this helps".
- **Filler/transitions:** "furthermore", "moreover", "in conclusion", "it's worth noting", "at the end of the day", "when it comes to", "in an era where".
- **Hype/staging:** "here's the thing", "the bottom line", "let's be honest", "buckle up", "picture this", "the result?", "but wait, there's more".

## 3. Detection philosophy (what Slop Sans teaches)

- **A flag is a style cue, never proof of authorship.** The font's own UI says "Style cues can't establish authorship." Never claim a text is AI-written from a match alone.
- **Context is everything.** "Let that sink in" gets underlined, but "Let that sink into the sand" does not. Judge the phrase inside its sentence, not in isolation.
- **English only.** The taxonomy does not cover Dutch. Apply the same instinct to Dutch clichés, but do not expect the font to catch them.
- **Literal and technical use is fine.** "A robust regression model" or "seamless integration" in a spec is not slop when it is the precise term.
- A passage score can disagree with the underlines; the two are independent signals.

## 4. How Slop Sans works (and the typography lesson)

- **Underlines:** OpenType contextual alternates (GSUB `calt`) over curated templates, mined phrases and a small Naive Bayes fit. COLR paints the red lines. No JavaScript is needed for highlighting.
- **Passage score:** stylistic set 3 (GPOS `ss03`) changes glyph advance widths by learned integer weights; the editor measures a hidden copy with `ss03` off and on and compares the width delta to a calibrated cutoff. This runs locally.
- The base face is Inter (SIL OFL). No Geist outlines are bundled.
- **Typography lesson for UI work:** feedback can live in the type itself, with no script. But some apps disable contextual alternates, and shaping runs split at line wraps or formatting changes, so an underline can break mid-phrase. Never rely on `calt` for anything load-bearing.

## 5. Using the tool

- Web editor: slopsans.vercel.app (README, verified 2026-12-24; slopsans.context.dev was also reported). Offline editor: `dist/index.html` in Chrome, which loads `combined.js` and loads `neural.js` (44 MiB, MiniLM plus ONNX Runtime Web) only when the MiniLM scorer is selected. The repo contains no browser extension; extension notes in other skills refer to a separate build. Install `SlopSans.ttf` (4.9 MB) for editors that support contextual alternates, or serve `SlopSans.woff2` (681 KB, the tweet's 697 KB is approximate).
- The editor needs 45+ words, checks only the first 160 words, and caps input at 8000 characters. The tweet itself links no repo; the repo was found via the author's Context.dev profile. `source/phrases.txt` has 113 lines.
- Safety: static site, no telemetry, no external calls in the scoring path; the optional MiniLM model (44 MiB) loads locally only when selected.
- License: no top-level LICENSE, but redistribution must keep `OFL.txt` (Inter), `EcoGPT-LICENSE.txt` and `ThirdPartyNotices.txt`. Cite Michael Ryaboy / Context.dev. Benchmark note from DESIGN.md: at a 1% human false-positive budget Slop Sans caught 443 of 485 machine continuations on the filtered reserve against 164 for EcoGPT, but on the six development sources the difference was only 1.8 percentage points (95% interval -11.1 to +8.4). Treat that as ranking evidence, not proof.
- Never use Slop Sans as a production site font: `ss01` to `ss03` distort letter widths; it is a writing aid, not a display face.

## 6. Apply when writing

Run a de-slop pass over the draft against section 2, using section 3 to avoid false positives. Fix the cliché, keep the fact. For a full bilingual sweep, cross-check with the humanizer audit script.
