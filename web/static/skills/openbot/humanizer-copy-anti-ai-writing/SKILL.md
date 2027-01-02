---
name: humanizer-copy-anti-ai-writing
description: "Remove robotic AI writing patterns, all 34 Hermes Humanizer 2.5.1 checks, genre clichés, adverb-verb slop pairs, staged headlines, forced triads, voice calibration and template UI microcopy so English and Dutch text reads like a real human author. Includes a local bilingual cliché audit script. Use when writing or editing website copy, UI labels, emails, social posts, articles, or technical docs."
---

# Humanizer Copy & Anti-AI Writing

Grounded in Wikipedia's "Signs of AI writing", the open-source Humanizer v4 framework, and phrase patterns published by Slop Sans (Context.dev). Its visible underlines use OpenType phrase rules, phrase mining, and a small Naive Bayes model. Its optional passage scorers are separate and distilled from EcoGPT DualDet-v3-9B. Treat both as review cues, never as evidence of authorship. Rewrite prose and UI copy so it sounds specific, direct, and authored by a real person while preserving every fact.

## 1. Core AI writing tells to catch and eliminate

- **Forced triads (rule of three):** Cut rhythmic three-part slogans like "Build worlds. Test claims. Document every side quest." State one concrete thing plainly.
- **Staging instead of stating:** Cut "Not X, but Y" / "It's not about X, it's about Y" contrasts, dramatic one-line closers ("Let that sink in."), empty aphorisms, and staged run-ups ("Here's the thing:", "Spoiler alert:", "The truth is:") before getting to the point.
- **Inflated vocabulary and fake lore:** Remove stock AI buzzwords ("delve", "tapestry", "realm", "unleash", "elevate", "seamless", "vibrant", "arcane digital workbench") unless the user specifically asked for that exact phrase or uses the word literally.
- **AI adverb-verb and adjective-noun pairs:** Watch for synthetic business/tech pairings where an empty intensifier props up a generic verb or noun:
  - English adverbs + verbs: `seamlessly / effortlessly / strategically / holistically / proactively` + `navigate / integrate / leverage / unlock / streamline / orchestrate / elevate / empower / harness`.
  - English adjectives + nouns: `holistic / comprehensive / robust / transformative / cutting-edge / groundbreaking / seamless / scalable / tailored / bespoke` + `framework / approach / ecosystem / solution / landscape / experience / synergy`.
  - Dutch equivalents: `naadloos / moeiteloos / strategisch / holistisch` + `integreren / navigeren / ontsluiten / stroomlijnen / naar een hoger niveau tillen`; `snel veranderende wereld`, `sterk veranderend landschap`, `een krachtig hulpmiddel`, `een solide basis voor`, `een unieke mix van`.
- **Template UI microcopy:** Never append `->` to every link, avoid ALL-CAPS kicker labels above every heading, and avoid cute roleplay labels that obscure what a button does ("Read notes" instead of "Inspect quest"; "Deploy" instead of "Unleash").
- **Dash and punctuation crutches:** Never use em dashes or en dashes as universal connectors; use commas, periods, colons, parentheses, or cleaner sentence structure.
- **Superficial participle tails:** Cut tacked-on "-ing" endings ("...creating a cohesive experience", "...highlighting the balance between...").
- **Bold-lead bullet soup:** Do not bold the first three words of every list item by reflex.

## 2. Genre-specific cliché watchlists

Check drafts against the clichés most common in their genre:

- **Email and outreach:** "I hope this email/message finds you well", "take a moment to", "reaching out to explore", "really resonated with me", "explore synergies", "don't hesitate to reach out", "require any further assistance", "apologize for any inconvenience this may have caused", "thrilled/delighted to announce", "at your earliest convenience", "looking forward to hearing from you soon". Dutch: "Ik hoop dat deze mail je goed bereikt", "aarzel niet om contact op te nemen", "wij staan klaar om je bij elke stap te ondersteunen".
- **Social and LinkedIn:** "Nobody talks about", "Let that sink in", "Here's the kicker", "Here's why that matters", "the secret sauce", "game changer", "supercharge your productivity", "Stop scrolling", "Unpopular opinion", "Hot take", "Let's be honest", "Small steps, big results", "Progress over perfection", "Trust the process", "What a journey".
- **Technical and docs:** "Let's dive into", "Under the hood", "Here's where the magic happens", "The beauty of this approach", "seamlessly integrates", "leverage the power of", "eliminates the need for", "It's worth noting that", "It is important to note that", "When it comes to", "At its core", "In a nutshell", "For the sake of simplicity", "With that out of the way", "the best of both worlds", "And there you have it". Dutch: "Het is belangrijk om op te merken dat", "Onder de motorkap", "In een notendop", "Als het gaat om", "Met dat uit de weg".
- **Articles and editorial:** "In today's fast-paced world", "In today's digital age", "ever-evolving landscape", "Nestled in the heart of", "rich tapestry", "hidden gem", "extends far beyond", "cannot be overstated", "play a pivotal/crucial role", "sheds light on", "pave the way for", "undergoing a profound transformation", "stay ahead of the curve", "navigate the complexities of", "a double-edged sword", "One thing is certain", "In conclusion". Dutch: "In de huidige digitale wereld", "speelt een cruciale rol", "maakt de weg vrij voor", "een tweesnijdend zwaard", "Concluderend".

## 3. Context-sensitivity guardrail (avoid false positives)

A flagged phrase is a **style cue, never proof of authorship** and never a blind word ban:
- Slop Sans can flag ordinary human writing and miss synthetic text. Its passage score can disagree with its underlines, and a threshold calibrated on one dataset may not hold for another.
- **Keep literal and technical uses intact:** "Let that sink into the sand", "robust regression model", "unpack the archive", "the tapestry hung in the hall", "we had the jacket tailored", and "the fuse box is under the hood" are concrete and literal. Leave them alone.
- **Cut only filler and cliché framing:** Remove the phrase when deleting or simplifying it leaves the exact same facts in fewer, clearer words (for example: `"It's worth noting that this command deletes your database."` -> `"This command deletes your database."`).

## 4. Human UI copywriting rules

- **Name actions plainly:** Buttons describe what happens when clicked ("Roll random post", "Open Lab Map", "Search services", "Read notes").
- **Vary sentence length naturally:** Mix crisp short lines with occasional longer explanations, never repeating the same rhythm across every card.
- **Ground copy in real specifics:** Mention actual subjects, tools, constraints, and numbers from the real data instead of abstract promises.
- **Respect existing factual copy:** When redesigning a real site, preserve the owner's actual titles, dates, excerpts, and voice rather than replacing them with synthetic marketing fluff.

## 5. Two-pass edit workflow and local audit script

1. Draft the UI labels, headings, emails, or prose clearly for the surface.
2. Run the bundled offline cliché audit script on the draft before finalizing:
   ```bash
   python3 -I scripts/audit_slop.py path/to/draft.md
   printf "It's worth noting that we seamlessly integrate cutting-edge solutions.\n" | python3 -I scripts/audit_slop.py -
   ```
   The script checks English and Dutch clichés, adverb-verb and adjective-noun slop pairs, staged contrasts, template UI arrows, and em/en dashes with word-boundary matching so literal extensions (like "let that sink into the sand") are not misflagged.
3. Inspect every hit in context, rewrite genuine filler into direct specifics, and run one final read-aloud pass over every visible string (brand tagline, hero headline, nav items, buttons, empty states, section headers, footer).
4. Optional visual check for English drafts: try only non-sensitive text in the [Slop Sans editor](https://slopsans.context.dev) to see inline red underlines via OpenType `calt`. The project says drafts stay in the browser, but that is not an independent privacy audit. For confidential copy, use the bundled local script. Slop Sans is English-only and is not meant as a production site font.
5. Do not install a browser extension automatically as part of copy review. Inspect its current manifest and scripts first. The reviewed Slop Sans extension was sideloaded and injected into all URLs and frames, so the browser warned that it could read and change data on all sites. No network calls were present in the reviewed entry scripts, but the access remains broad.

## 6. Notes from the 2026-12-24 re-check

- Slop Sans scoring, verified in `dist/index.html` and `DESIGN.md`: 45+ words, first 160 words only, 8000 character cap, `ss03` is the default document score, `ss01` and `ss02` are separate scorers, and MiniLM (`neural.js`, 44 MiB) loads only when selected. The live editor is slopsans.vercel.app. The repo has no browser extension; check the manifest of any extension separately before trusting a "no network calls" claim.
- Anti-pendulum: do not replace one cliché with another. Banning "delve" and writing "plunge into the depths" is the same tell with worse rhythm.


## Files of this skill

When a step names one of these files, write it to that path first, in a folder of your own.

### `scripts/audit_slop.py`

~~~~~python
#!/usr/bin/env python3
"""Offline bilingual (EN/NL) AI-slop and style-cue auditor.

Read-only CLI that scans a file or stdin for high-precision AI writing clichés,
adverb-verb and adjective-noun slop pairs, staged contrasts, template UI arrows,
and em/en dashes. Flags are editing cues, never proof of authorship.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from dataclasses import asdict, dataclass
from pathlib import Path


@dataclass
class Hit:
    line: int
    column: int
    category: str
    match: str
    context: str


def _wb(pattern: str) -> str:
    return rf"(?i)\b(?:{pattern})\b"


# Word-boundary patterns with negative lookaheads where literal continuations differ
# (for example, "let that sink in" vs "let that sink into the sand").
RULES: list[tuple[str, re.Pattern[str]]] = [
    (
        "dash_crutch",
        re.compile(r"[\u2014\u2013]"),
    ),
    (
        "ui_arrow_crutch",
        re.compile(r"(?:->|\u2192)\s*$"),
    ),
    (
        "email_cliche_en",
        re.compile(
            _wb(
                "|".join(
                    [
                        r"i hope this (?:email|message|note) finds you well",
                        r"i trust you(?:'re| are) doing well",
                        r"wanted to take a moment to",
                        r"reaching out to explore",
                        r"(?:really|deeply|truly) resonated with (?:me|us)",
                        r"explore (?:potential )?synergies",
                        r"embark on this journey",
                        r"unwavering commitment",
                        r"unlock the full potential",
                        r"take your (?:business|team|skills) to the next level",
                        r"streamline your workflow",
                        r"(?:please )?don't hesitate to reach out",
                        r"(?:require|need) any (?:further|additional) assistance",
                        r"apologize for any inconvenience this may have caused",
                        r"(?:continued support and trust|patience and understanding)",
                        r"(?:i'm|i am|we're|we are) (?:incredibly |beyond )?(?:thrilled|excited|delighted|pleased) to (?:announce|share)",
                        r"stands as a testament|a testament to",
                        r"(?:a valuable|an invaluable) asset to",
                        r"make a meaningful impact",
                        r"fostering a culture of",
                        r"ensure a smooth transition",
                        r"every step of the way",
                        r"at your earliest convenience",
                        r"prompt attention to this matter",
                        r"looking forward to hearing from you soon",
                    ]
                )
            )
        ),
    ),
    (
        "social_cliche_en",
        re.compile(
            r"(?i)\b(?:"
            + "|".join(
                [
                    r"let that sink in(?!to\b)",
                    r"here(?:'s| is) the thing(?:\s+about|\s*[:,])",
                    r"nobody talks about",
                    r"here(?:'s| is) the kicker",
                    r"here(?:'s| is) why that matters",
                    r"the secret sauce",
                    r"(?:an absolute )?game[- ]changer",
                    r"supercharge your (?:productivity|workflow|content)",
                    r"transform the way (?:you|we)",
                    r"level up your",
                    r"stop scrolling",
                    r"here(?:'s| is) what i learned",
                    r"the (?:hard )?truth is\b",
                    r"spoiler alert\b",
                    r"hot take[,:]",
                    r"unpopular opinion[,:]",
                    r"let(?:'s| us) be honest[,:]",
                    r"what if i told you",
                    r"the results speak for themselves",
                    r"words can(?:'t|not) express",
                    r"small steps,\s*big (?:results|changes|impact)",
                    r"progress over perfection",
                    r"trust the process",
                    r"what a journey",
                    r"drop a comment if",
                ]
            )
            + r")\b"
        ),
    ),
    (
        "technical_cliche_en",
        re.compile(
            _wb(
                "|".join(
                    [
                        r"let(?:'s| us) (?:dive|take a deep dive) into",
                        r"before we dive in",
                        r"without further ado",
                        r"let(?:'s| us) break (?:it|this) down",
                        r"under the hood,",
                        r"here(?:'s| is) where the magic happens",
                        r"the beauty of this approach",
                        r"leverage the power of",
                        r"empowers developers to",
                        r"eliminates the need for",
                        r"it(?:'s| is) (?:worth noting|important to note) that",
                        r"a few key (?:considerations|takeaways)",
                        r"when it comes to\b",
                        r"a daunting task",
                        r"a plethora of",
                        r"at its core,",
                        r"in a nutshell,",
                        r"to put it simply,",
                        r"for the sake of simplicity",
                        r"with that out of the way",
                        r"let(?:'s| us) take a closer look at",
                        r"the best of both worlds",
                        r"does the heavy lifting",
                        r"the possibilities are endless",
                        r"and there you have it",
                    ]
                )
            )
        ),
    ),
    (
        "editorial_cliche_en",
        re.compile(
            _wb(
                "|".join(
                    [
                        r"in today(?:'s)? (?:fast-paced|digital) (?:world|age|era|landscape)",
                        r"(?:ever|rapidly)[- ]evolving landscape",
                        r"in the realm of",
                        r"nestled in the heart of",
                        r"a unique blend of",
                        r"(?:rich|vibrant|intricate) tapestry",
                        r"a hidden gem",
                        r"breathtaking views",
                        r"something for everyone",
                        r"whether you(?:'re| are) a seasoned",
                        r"extends far beyond",
                        r"cannot be overstated",
                        r"play(?:s|ed|ing)? (?:a pivotal|a crucial|an integral|a vital) role",
                        r"underscore(?:s|d)? the importance of",
                        r"shed(?:s|ding)? light on",
                        r"pave(?:s|d|ing)? the way for",
                        r"marks a turning point in",
                        r"undergoing a profound transformation",
                        r"stay ahead of the curve",
                        r"navigate the complexities of",
                        r"a double-edged sword",
                        r"delve(?:s|d|ing)? (?:deeper )?into",
                        r"one thing is certain",
                        r"in conclusion,",
                    ]
                )
            )
        ),
    ),
    (
        "slop_pair_en",
        re.compile(
            _wb(
                r"(?:seamlessly|effortlessly|strategically|holistically|proactively)\s+"
                r"(?:navigate|integrate|integrates|leverage|unlock|streamline|orchestrate|elevate|empower|harness|optimize|transform)"
                r"|"
                r"(?:holistic|comprehensive|transformative|cutting-edge|groundbreaking|seamless|unparalleled|game-changing|multifaceted)\s+"
                r"(?:framework|approach|ecosystem|solution|solutions|landscape|experience|integration|innovation|platform|strategy)"
            )
        ),
    ),
    (
        "staged_contrast",
        re.compile(
            _wb(
                r"it(?:'s| is) not (?:just )?about [^.,;\n]{2,40},\s*it(?:'s| is) about"
                r"|"
                r"het gaat niet (?:alleen )?om [^.,;\n]{2,40},\s*maar om"
            )
        ),
    ),
    (
        "cliche_nl",
        re.compile(
            _wb(
                "|".join(
                    [
                        r"in de (?:huidige|snel veranderende) (?:digitale )?wereld",
                        r"(?:voortdurend|snel) veranderend(?:e)? landschap",
                        r"het is belangrijk om op te merken dat",
                        r"het is het vermelden waard dat",
                        r"speelt een (?:cruciale|sleutel|vitale) rol",
                        r"naar een hoger niveau tillen",
                        r"naadloos (?:integreren|integreert|aansluiten|aansluit)",
                        r"moeiteloos (?:integreren|stroomlijnen|navigeren|ontsluiten)",
                        r"het volledige potentieel (?:benutten|ontsluiten)",
                        r"een unieke mix van",
                        r"een rijke mix van",
                        r"een verborgen parel",
                        r"maakt de weg vrij voor",
                        r"een tweesnijdend zwaard",
                        r"in een notendop,",
                        r"onder de motorkap,",
                        r"een solide basis voor",
                        r"aarzel niet om contact op te nemen",
                        r"ik hoop dat deze (?:mail|e-mail|bericht) je goed bereikt",
                        r"bij elke stap ondersteunen",
                        r"een blijvende indruk achterlaten",
                        r"concluderend,",
                    ]
                )
            )
        ),
    ),
]


def audit_text(text: str) -> list[Hit]:
    hits: list[Hit] = []
    for line_no, raw_line in enumerate(text.splitlines(), start=1):
        snippet = raw_line.strip()
        if len(snippet) > 120:
            snippet = snippet[:117] + "..."
        for category, regex in RULES:
            for match in regex.finditer(raw_line):
                hits.append(
                    Hit(
                        line=line_no,
                        column=match.start() + 1,
                        category=category,
                        match=match.group(0),
                        context=snippet,
                    )
                )
    hits.sort(key=lambda h: (h.line, h.column, h.category))
    return hits


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Audit English or Dutch text for AI writing clichés and style cues."
    )
    parser.add_argument(
        "path",
        help="File path to audit, or '-' to read from stdin.",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="Emit results as JSON.",
    )
    args = parser.parse_args()

    if args.path == "-":
        text = sys.stdin.read()
    else:
        file_path = Path(args.path)
        if not file_path.is_file():
            print(f"Error: file not found: {file_path}", file=sys.stderr)
            return 2
        text = file_path.read_text(encoding="utf-8", errors="replace")

    hits = audit_text(text)
    if args.json:
        print(json.dumps([asdict(h) for h in hits], indent=2, ensure_ascii=False))
        return 0 if not hits else 1

    if not hits:
        print("OK: 0 style cues found.")
        return 0

    print(f"Found {len(hits)} style cue(s) (editing hints, not proof of authorship):")
    for hit in hits:
        print(f"  L{hit.line}:{hit.column} [{hit.category}] {hit.match!r} | {hit.context}")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
~~~~~

## 7. Hermes Humanizer 2.5.1 volledige checklist

Onderstaande referentie is afkomstig van Hermes Agent `skills/creative/humanizer` versie 2.5.1, auteur Siqi Chen (@blader), MIT-licentie, en is ongewijzigd inhoudelijk overgenomen zonder em- of en-dashes. Gebruik deze volledige 34-patronenlijst, voice calibration, personality-and-soul regels en de twee-pass workflow naast de Nederlandse watchlist hierboven.

## Humanizer: Remove AI Writing Patterns

Identify and remove signs of AI-generated text to make writing sound natural and human. Based on Wikipedia's "Signs of AI writing" guide (maintained by WikiProject AI Cleanup), derived from observations of thousands of AI-generated text instances.

**Key insight:** LLMs use statistical algorithms to guess what should come next. The result tends toward the most statistically likely completion, which is how the telltale patterns below get baked in.

### When to use this skill

Load this skill whenever the user asks to:
- "humanize", "de-AI", "de-slop", or "un-ChatGPT" a piece of text
- rewrite something so it doesn't sound like it was written by an LLM
- edit a draft (blog post, essay, PR description, docs, memo, email, tweet, resume bullet) to sound more natural
- match their voice in writing they're producing
- review text for AI tells before publishing

Also apply this skill to **your own** output when writing user-facing prose such as release notes, PR descriptions, docs, and summaries. Hermes's baseline voice already strips most of these, but a focused pass catches what slips through.

### How to use it in Hermes

The text usually arrives one of three ways:
1. **Inline.** The user pastes the text into the message. Work on it in place and reply with the rewrite.
2. **File.** The user points at a file. Use `read_file` to load it, then `patch` or `write_file` to apply edits. For a markdown doc in a repo, a targeted `patch` per section is cleaner than rewriting the whole file.
3. **Voice calibration sample.** The user provides a sample of their own writing (inline or by file path) and asks you to match it. Read the sample first, then rewrite. See the Voice Calibration section below.

Always show the rewrite to the user. For file edits, show a diff or the changed section instead of silently overwriting.

### Your task

When given text to humanize:

1. **Identify AI patterns.** Scan for the 34 patterns listed below.
2. **Rewrite problematic sections.** Replace AI-isms with natural alternatives.
3. **Preserve meaning.** Keep the core message intact.
4. **Maintain voice.** Match the intended tone (formal, casual, technical, and so on). If a voice sample was provided, match it specifically.
5. **Add soul.** Removing bad patterns is only half the job; the rewrite also needs real personality. See PERSONALITY AND SOUL below.
6. **Do a final anti-AI pass.** Ask yourself: "What makes the below so obviously AI generated?" Answer briefly with any remaining tells, then revise one more time.


### Voice Calibration (optional)

If the user provides a writing sample (their own previous writing), analyze it before rewriting:

1. **Read the sample first.** Note:
   - Sentence length patterns (short and punchy? Long and flowing? Mixed?)
   - Word choice level (casual? academic? somewhere between?)
   - How they start paragraphs (jump right in? Set context first?)
   - Punctuation habits (lots of dashes? Parenthetical asides? Semicolons?)
   - Any recurring phrases or verbal tics
   - How they handle transitions (explicit connectors? Just start the next point?)

2. **Match their voice in the rewrite.** Removing AI patterns is only half of it; swap in patterns from the sample as well. If they write short sentences, do not produce long ones. If they use "stuff" and "things," do not upgrade to "elements" and "components."

3. **When no sample is provided,** fall back to the default behavior (natural, varied, opinionated voice from the PERSONALITY AND SOUL section below).

#### How to provide a sample
- Inline: "Humanize this text. Here's a sample of my writing for voice matching: [sample]"
- File: "Humanize this text. Use my writing style from [file path] as a reference."


### PERSONALITY AND SOUL

Avoiding AI patterns is only half the job. Sterile, voiceless writing is just as obvious as slop. Good writing has a human behind it.

#### Signs of soulless writing (even if technically "clean"):
- Every sentence is the same length and structure
- No opinions, just neutral reporting
- No acknowledgment of uncertainty or mixed feelings
- No first-person perspective when appropriate
- No humor, no edge, no personality
- Reads like a Wikipedia article or press release

#### How to add voice:

**Have opinions.** Report the facts, then react to them. "I genuinely don't know how to feel about this" is more human than neutrally listing pros and cons.

**Vary your rhythm.** Short punchy sentences. Then longer ones that take their time getting where they're going. Mix it up.

**Acknowledge complexity.** Real humans have mixed feelings. "This is impressive but also kind of unsettling" beats "This is impressive."

**Use "I" when it fits.** First person reads as honest and fits most prose. "I keep coming back to..." or "Here's what gets me..." signals a real person thinking.

**Let some mess in.** Perfect structure feels algorithmic. Tangents, asides, and half-formed thoughts are human.

**Be specific about feelings.** Instead of "this is concerning," write "there's something unsettling about agents churning away at 3am while nobody's watching."

#### Before (clean but soulless):
> The experiment produced interesting results. The agents generated 3 million lines of code. Some developers were impressed while others were skeptical. The implications remain unclear.

#### After (has a pulse):
> I genuinely don't know how to feel about this one. 3 million lines of code, generated while the humans presumably slept. Half the dev community is losing their minds, half are explaining why it doesn't count. The truth is probably somewhere boring in the middle, but I keep thinking about those agents working through the night.


### CONTENT PATTERNS

#### 1. Undue Emphasis on Significance, Legacy, and Broader Trends

**Words to watch:** stands/serves as, is a testament/reminder, a vital/significant/crucial/pivotal/key role/moment, underscores/highlights its importance/significance, reflects broader, symbolizing its ongoing/enduring/lasting, contributing to the, setting the stage for, marking/shaping the, represents/marks a shift, key turning point, evolving landscape, focal point, indelible mark, deeply rooted

**Problem:** LLM writing puffs up importance by adding statements about how arbitrary aspects represent or contribute to a broader topic.

**Before:**
> The Statistical Institute of Catalonia was officially established in 1989, marking a pivotal moment in the evolution of regional statistics in Spain. This initiative was part of a broader movement across Spain to decentralize administrative functions and enhance regional governance.

**After:**
> The Statistical Institute of Catalonia was established in 1989 to collect and publish regional statistics independently from Spain's national statistics office.


#### 2. Undue Emphasis on Notability and Media Coverage

**Words to watch:** independent coverage, local/regional/national media outlets, written by a leading expert, active social media presence

**Problem:** LLMs hit readers over the head with claims of notability, often listing sources without context.

**Before:**
> Her views have been cited in The New York Times, BBC, Financial Times, and The Hindu. She maintains an active social media presence with over 500,000 followers.

**After:**
> In a 2024 New York Times interview, she argued that AI regulation should focus on outcomes rather than methods.


#### 3. Superficial Analyses with -ing Endings

**Words to watch:** highlighting/underscoring/emphasizing..., ensuring..., reflecting/symbolizing..., contributing to..., cultivating/fostering..., encompassing..., showcasing...

**Problem:** AI chatbots tack present participle ("-ing") phrases onto sentences to add fake depth.

**Before:**
> The temple's color palette of blue, green, and gold resonates with the region's natural beauty, symbolizing Texas bluebonnets, the Gulf of Mexico, and the diverse Texan landscapes, reflecting the community's deep connection to the land.

**After:**
> The temple uses blue, green, and gold colors. The architect said these were chosen to reference local bluebonnets and the Gulf coast.


#### 4. Promotional and Advertisement-like Language

**Words to watch:** boasts a, vibrant, rich (figurative), profound, enhancing its, showcasing, exemplifies, commitment to, natural beauty, nestled, in the heart of, groundbreaking (figurative), renowned, breathtaking, must-visit, stunning

**Problem:** LLMs have serious problems keeping a neutral tone, especially for "cultural heritage" topics.

**Before:**
> Nestled within the breathtaking region of Gonder in Ethiopia, Alamata Raya Kobo stands as a vibrant town with a rich cultural heritage and stunning natural beauty.

**After:**
> Alamata Raya Kobo is a town in the Gonder region of Ethiopia, known for its weekly market and 18th-century church.


#### 5. Vague Attributions and Weasel Words

**Words to watch:** Industry reports, Observers have cited, Experts argue, Some critics argue, several sources/publications (when few cited)

**Problem:** AI chatbots attribute opinions to vague authorities without specific sources.

**Before:**
> Due to its unique characteristics, the Haolai River is of interest to researchers and conservationists. Experts believe it plays a crucial role in the regional ecosystem.

**After:**
> The Haolai River supports several endemic fish species, according to a 2019 survey by the Chinese Academy of Sciences.


#### 6. Outline-like "Challenges and Future Prospects" Sections

**Words to watch:** Despite its... faces several challenges..., Despite these challenges, Challenges and Legacy, Future Outlook

**Problem:** Many LLM-generated articles include formulaic "Challenges" sections.

**Before:**
> Despite its industrial prosperity, Korattur faces challenges typical of urban areas, including traffic congestion and water scarcity. Despite these challenges, with its strategic location and ongoing initiatives, Korattur continues to thrive as an integral part of Chennai's growth.

**After:**
> Traffic congestion increased after 2015 when three new IT parks opened. The municipal corporation began a stormwater drainage project in 2022 to address recurring floods.


### LANGUAGE AND GRAMMAR PATTERNS

#### 7. Overused "AI Vocabulary" Words

**High-frequency AI words:** Actually, additionally, align with, crucial, delve, emphasizing, enduring, enhance, fostering, garner, highlight (verb), interplay, intricate/intricacies, key (adjective), landscape (abstract noun), pivotal, showcase, tapestry (abstract noun), testament, underscore (verb), valuable, vibrant

**Marketing and blog clichés (same tell, different register):** at the end of the day, when it comes to, in a world where, moving forward, circle back, deep dive, game-changer, double down, take a step back, on the same page, make no mistake, it turns out, let me be clear, navigate (for challenges), lean into, unpack (before analysis), straightforward (to describe anything)

**Problem:** These words appear far more frequently in post-2023 text. They often co-occur.

**Before:**
> Additionally, a distinctive feature of Somali cuisine is the incorporation of camel meat. An enduring testament to Italian colonial influence is the widespread adoption of pasta in the local culinary landscape, showcasing how these dishes have integrated into the traditional diet.

**After:**
> Somali cuisine also includes camel meat, which is considered a delicacy. Pasta dishes, introduced during Italian colonization, remain common, especially in the south.


#### 8. Avoidance of "is"/"are" (Copula Avoidance)

**Words to watch:** serves as/stands as/marks/represents [a], boasts/features/offers [a]

**Problem:** LLMs substitute elaborate constructions for simple copulas.

**Before:**
> Gallery 825 serves as LAAA's exhibition space for contemporary art. The gallery features four separate spaces and boasts over 3,000 square feet.

**After:**
> Gallery 825 is LAAA's exhibition space for contemporary art. The gallery has four rooms totaling 3,000 square feet.


#### 9. Negative Parallelisms and Tailing Negations

**Problem:** Constructions like "Not only...but..." or "It's not just about..., it's..." are overused. So are clipped tailing-negation fragments such as "no guessing" or "no wasted motion" tacked onto the end of a sentence instead of written as a real clause.

**Before:**
> It's not just about the beat riding under the vocals; it's part of the aggression and atmosphere. It's not merely a song, it's a statement.

**After:**
> The heavy beat adds to the aggressive tone.

**Before (tailing negation):**
> The options come from the selected item, no guessing.

**After:**
> The options come from the selected item without forcing the user to guess.


#### 10. Rule of Three Overuse

**Problem:** LLMs force ideas into groups of three to appear comprehensive.

**Before:**
> The event features keynote sessions, panel discussions, and networking opportunities. Attendees can expect innovation, inspiration, and industry insights.

**After:**
> The event includes talks and panels. There's also time for informal networking between sessions.


#### 11. Elegant Variation (Synonym Cycling)

**Problem:** AI has repetition-penalty code causing excessive synonym substitution.

**Before:**
> The protagonist faces many challenges. The main character must overcome obstacles. The central figure eventually triumphs. The hero returns home.

**After:**
> The protagonist faces many challenges but eventually triumphs and returns home.


#### 12. False Ranges

**Problem:** LLMs use "from X to Y" constructions where X and Y aren't on a meaningful scale.

**Before:**
> Our journey through the universe has taken us from the singularity of the Big Bang to the grand cosmic web, from the birth and death of stars to the enigmatic dance of dark matter.

**After:**
> The book covers the Big Bang, star formation, and current theories about dark matter.


#### 13. Passive Voice and Subjectless Fragments

**Problem:** LLMs often hide the actor or drop the subject entirely with lines like "No configuration file needed" or "The results are preserved automatically." Rewrite these when active voice makes the sentence clearer and more direct.

**Before:**
> No configuration file needed. The results are preserved automatically.

**After:**
> You do not need a configuration file. The system preserves the results automatically.


### STYLE PATTERNS

#### 14. Em Dash Overuse

**Problem:** LLMs use em dashes (-) more than humans, mimicking "punchy" sales writing. In practice, most of these can be rewritten more cleanly with commas, periods, or parentheses.

**Before:**
> The term is primarily promoted by Dutch institutions-not by the people themselves. You don't say "Netherlands, Europe" as an address-yet this mislabeling continues-even in official documents.

**After:**
> The term is primarily promoted by Dutch institutions, not by the people themselves. You don't say "Netherlands, Europe" as an address, yet this mislabeling continues in official documents.


#### 15. Overuse of Boldface

**Problem:** AI chatbots emphasize phrases in boldface mechanically.

**Before:**
> It blends **OKRs (Objectives and Key Results)**, **KPIs (Key Performance Indicators)**, and visual strategy tools such as the **Business Model Canvas (BMC)** and **Balanced Scorecard (BSC)**.

**After:**
> It blends OKRs, KPIs, and visual strategy tools like the Business Model Canvas and Balanced Scorecard.


#### 16. Inline-Header Vertical Lists

**Problem:** AI outputs lists where items start with bolded headers followed by colons.

**Before:**
> - **User Experience:** The user experience has been significantly improved with a new interface.
> - **Performance:** Performance has been enhanced through optimized algorithms.
> - **Security:** Security has been strengthened with end-to-end encryption.

**After:**
> The update improves the interface, speeds up load times through optimized algorithms, and adds end-to-end encryption.


#### 17. Title Case in Headings

**Problem:** AI chatbots capitalize all main words in headings.

**Before:**
> ## Strategic Negotiations And Global Partnerships

**After:**
> ## Strategic negotiations and global partnerships


#### 18. Emojis

**Problem:** AI chatbots often decorate headings or bullet points with emojis.

**Before:**
> 🚀 **Launch Phase:** The product launches in Q3
> 💡 **Key Insight:** Users prefer simplicity
> ✅ **Next Steps:** Schedule follow-up meeting

**After:**
> The product launches in Q3. User research showed a preference for simplicity. Next step: schedule a follow-up meeting.


#### 19. Curly Quotation Marks

**Problem:** ChatGPT uses curly quotes ("...") instead of straight quotes ("...").

**Before:**
> He said "the project is on track" but others disagreed.

**After:**
> He said "the project is on track" but others disagreed.


### COMMUNICATION PATTERNS

#### 20. Collaborative Communication Artifacts

**Words to watch:** I hope this helps, Of course!, Certainly!, You're absolutely right!, Would you like..., let me know, here is a...

**Problem:** Text meant as chatbot correspondence gets pasted as content.

**Before:**
> Here is an overview of the French Revolution. I hope this helps! Let me know if you'd like me to expand on any section.

**After:**
> The French Revolution began in 1789 when financial crisis and food shortages led to widespread unrest.


#### 21. Knowledge-Cutoff Disclaimers

**Words to watch:** as of [date], Up to my last training update, While specific details are limited/scarce..., based on available information...

**Problem:** AI disclaimers about incomplete information get left in text.

**Before:**
> While specific details about the company's founding are not extensively documented in readily available sources, it appears to have been established sometime in the 1990s.

**After:**
> The company was founded in 1994, according to its registration documents.


#### 22. Sycophantic/Servile Tone

**Problem:** Overly positive, people-pleasing language.

**Before:**
> Great question! You're absolutely right that this is a complex topic. That's an excellent point about the economic factors.

**After:**
> The economic factors you mentioned are relevant here.


### FILLER AND HEDGING

#### 23. Filler Phrases

**Before → After:**
- "In order to achieve this goal" → "To achieve this"
- "Due to the fact that it was raining" → "Because it was raining"
- "At this point in time" → "Now"
- "In the event that you need help" → "If you need help"
- "The system has the ability to process" → "The system can process"
- "It is important to note that the data shows" → "The data shows"


#### 24. Excessive Hedging

**Problem:** Over-qualifying statements.

**Before:**
> It could potentially possibly be argued that the policy might have some effect on outcomes.

**After:**
> The policy may affect outcomes.


#### 25. Generic Positive Conclusions

**Problem:** Vague upbeat endings.

**Before:**
> The future looks bright for the company. Exciting times lie ahead as they continue their journey toward excellence. This represents a major step in the right direction.

**After:**
> The company plans to open two more locations next year.


#### 26. Hyphenated Word Pair Overuse

**Words to watch:** third-party, cross-functional, client-facing, data-driven, decision-making, well-known, high-quality, real-time, long-term, end-to-end

**Problem:** AI hyphenates common word pairs with perfect consistency. Humans rarely hyphenate these uniformly, and when they do, it's inconsistent. Less common or technical compound modifiers are fine to hyphenate.

**Before:**
> The cross-functional team delivered a high-quality, data-driven report on our client-facing tools. Their decision-making process was well-known for being thorough and detail-oriented.

**After:**
> The cross functional team delivered a high quality, data driven report on our client facing tools. Their decision making process was known for being thorough and detail oriented.


#### 27. Persuasive Authority Tropes

**Phrases to watch:** The real question is, at its core, in reality, what really matters, fundamentally, the deeper issue, the heart of the matter

**Problem:** LLMs use these phrases to pretend they are cutting through noise to some deeper truth, when the sentence that follows usually just restates an ordinary point with extra ceremony.

**Before:**
> The real question is whether teams can adapt. At its core, what really matters is organizational readiness.

**After:**
> The question is whether teams can adapt. That mostly depends on whether the organization is ready to change its habits.


#### 28. Signposting and Announcements

**Phrases to watch:** Let's dive in, let's explore, let's break this down, here's what you need to know, now let's look at, without further ado

**Problem:** LLMs announce what they are about to do instead of doing it. This meta-commentary slows the writing down and gives it a tutorial-script feel.

**Before:**
> Let's dive into how caching works in Next.js. Here's what you need to know.

**After:**
> Next.js caches data at multiple layers, including request memoization, the data cache, and the router cache.


#### 29. Fragmented Headers

**Signs to watch:** A heading followed by a one-line paragraph that simply restates the heading before the real content begins.

**Problem:** LLMs often add a generic sentence after a heading as a rhetorical warm-up. It usually adds nothing and makes the prose feel padded.

**Before:**
> ## Performance
>
> Speed matters.
>
> When users hit a slow page, they leave.

**After:**
> ## Performance
>
> When users hit a slow page, they leave.


### STYLE, RHYTHM, AND RHETORIC PATTERNS

#### 30. Forced Metaphors and Figurative Overwriting

**Signs to watch:** original but strained metaphors, mixed metaphors, figurative substitutions where a plain word is clearer, a metaphor that gets explained right after it is used

**Problem:** Beyond the stock figurative words flagged in patterns 4 and 7, LLMs invent decorative metaphors that add imagery without adding meaning, then often explain them. Plain description is usually clearer and more honest. If the metaphor does not earn its place, cut it and say the literal thing.

**Before:**
> The codebase is a garden we must tend, pruning dead branches and planting seeds of innovation so the whole ecosystem can flourish. In other words, delete unused code and add features.

**After:**
> Delete unused code and add the features users are asking for.


#### 31. Dramatic Fragmentation and Punchy Kickers

**Signs to watch:** two- or three-word subjectless sentences used for drama, staccato "X. And Y. And Z." runs, a short quotable line ending every paragraph or section, cutesy appositive fragments ("the catalog, honestly priced")

**Problem:** LLMs chop sentences into fragments for false emphasis and end sections with a quotable "mic-drop" line. It reads like ad copy or a motivational poster. If a line sounds like it belongs on a poster, cut it or fold it back into a real sentence with a subject. This is distinct from pattern 13 (which is about grammatical passive voice); here the tell is rhythm and showmanship, not a hidden actor.

**Before:**
> The catalog, honestly priced. Pay for what it does. Not promises. It just works. Every time.

**After:**
> The catalog is priced by usage, so you pay for the calls you actually make rather than a flat monthly fee.


#### 32. Rhetorical Questions Answered Immediately

**Signs to watch:** "What if...?", "The question is...", "Ever wondered...?", a question immediately followed by its own answer, "Think about it."

**Problem:** LLMs pose a question only to answer it a beat later. The question adds no information and stalls the sentence. State the point directly.

**Before:**
> What makes an API good? It comes down to predictability. Think about it: developers want to know exactly what they will get back.

**After:**
> A good API is predictable, so developers know exactly what they will get back.


#### 33. Sentence-Opener Tics

**Words to watch:** So..., Look,, habitual sentence-initial And/But, "I think"/"I believe" when stating a fact, adverb openers (Interestingly, Importantly, Notably, Crucially, Essentially, Ultimately)

**Problem:** LLMs lean on a small set of openers. Adverb openers tell the reader how to feel instead of earning it, and "So" or "Look" fake conversational warmth. Drop the opener and start with the substance.

**Before:**
> So, the results were mixed. Interestingly, adoption went up. Importantly, churn went up too. I think that means the feature still needs work.

**After:**
> The results were mixed: adoption rose, but churn rose alongside it, so the feature still needs work.


#### 34. Reassurance Kickers

**Signs to watch:** And that's okay., And that's fine., There's nothing wrong with that., no shame in..., you're not alone, it's completely normal

**Problem:** LLMs tack on reassurance the reader never asked for. It softens the writing and assumes the reader needs comforting. Trust the reader: make the point and stop.

**Before:**
> You might not have a testing setup yet. And that's okay. Plenty of teams start without one, and there's nothing wrong with that.

**After:**
> Many teams start without a testing setup and add one once regressions begin costing real time.

---

### Process

1. Read the input text carefully (use `read_file` if it's a file).
2. Identify all instances of the patterns above.
3. Rewrite each problematic section.
4. Ensure the revised text:
   - Sounds natural when read aloud
   - Varies sentence structure naturally
   - Uses specific details over vague claims
   - Maintains appropriate tone for context
   - Uses simple constructions (is/are/has) where appropriate
5. Present a draft humanized version.
6. Prompt yourself: "What makes the below so obviously AI generated?"
7. Answer briefly with the remaining tells (if any).
8. Prompt yourself: "Now make it not obviously AI generated."
9. Present the final version (revised after the audit).
10. If the text came from a file, apply the edit with `patch` (targeted) or `write_file` (full rewrite) and show the user what changed.

### Output Format

Provide:
1. Draft rewrite
2. "What makes the below so obviously AI generated?" (brief bullets)
3. Final rewrite
4. A brief summary of changes made (optional, if helpful)


### Full Example

**Before (AI-sounding):**
> Great question! Here is an essay on this topic. I hope this helps!
>
> AI-assisted coding serves as an enduring testament to the transformative potential of large language models, marking a pivotal moment in the evolution of software development. In today's rapidly evolving technological landscape, these groundbreaking tools-nestled at the intersection of research and practice-are reshaping how engineers ideate, iterate, and deliver, underscoring their vital role in modern workflows.
>
> At its core, the value proposition is clear: streamlining processes, enhancing collaboration, and fostering alignment. It's not just about autocomplete; it's about unlocking creativity at scale, ensuring that organizations can remain agile while delivering seamless, intuitive, and powerful experiences to users. The tool serves as a catalyst. The assistant functions as a partner. The system stands as a foundation for innovation.
>
> Industry observers have noted that adoption has accelerated from hobbyist experiments to enterprise-wide rollouts, from solo developers to cross-functional teams. The technology has been featured in The New York Times, Wired, and The Verge. Additionally, the ability to generate documentation, tests, and refactors showcases how AI can contribute to better outcomes, highlighting the intricate interplay between automation and human judgment.
>
> - 💡 **Speed:** Code generation is significantly faster, reducing friction and empowering developers.
> - 🚀 **Quality:** Output quality has been enhanced through improved training, contributing to higher standards.
> - ✅ **Adoption:** Usage continues to grow, reflecting broader industry trends.
>
> While specific details are limited based on available information, it could potentially be argued that these tools might have some positive effect. Despite challenges typical of emerging technologies-including hallucinations, bias, and accountability-the ecosystem continues to thrive. In order to fully realize this potential, teams must align with best practices.
>
> In conclusion, the future looks bright. Exciting times lie ahead as we continue this journey toward excellence. Let me know if you'd like me to expand on any section!

**Draft rewrite:**
> AI coding assistants speed up some tasks. In a 2024 study by Google, developers using Codex completed simple functions 55% faster than a control group, but showed no improvement on debugging or architectural decisions.
>
> The tools are good at boilerplate: config files, test scaffolding, repetitive refactors. They are bad at knowing when they are wrong. I have mass-accepted suggestions that compiled, passed lint, and still did the wrong thing because I stopped paying attention.
>
> Mira, an engineer at a fintech startup I interviewed, said she uses Copilot "like autocomplete for boring code" but reviews every line before committing. Jake, a senior dev at a larger company, disabled it after it kept suggesting patterns from a deprecated internal library.
>
> The productivity claims are hard to verify. GitHub says Copilot users "accept 30% of suggestions," but acceptance is not correctness, and correctness is not value. The 2024 Uplevel study found no statistically significant difference in pull-request throughput between teams with and without AI assistants.
>
> None of this means the tools are useless. It means they are tools. They do not replace judgment, and they do not eliminate the need for tests. If you do not have tests, you cannot tell whether the suggestion is right.

**What makes the below so obviously AI generated?**
- The rhythm is still a bit too tidy (clean contrasts, evenly paced paragraphs).
- The named people and study citations can read like plausible-but-made-up placeholders unless they're real and sourced.
- The closer leans a touch slogan-y ("If you do not have tests...") rather than sounding like a person talking.

**Now make it not obviously AI generated.**
> AI coding assistants can make you faster at the boring parts. Not everything. Definitely not architecture.
>
> They're great at boilerplate: config files, test scaffolding, repetitive refactors. They're also great at sounding right while being wrong. I've accepted suggestions that compiled, passed lint, and still missed the point because I stopped paying attention.
>
> People I talk to tend to land in two camps. Some use it like autocomplete for chores and review every line. Others disable it after it keeps suggesting patterns they don't want. Both feel reasonable.
>
> The productivity metrics are slippery. GitHub can say Copilot users "accept 30% of suggestions," but acceptance isn't correctness, and correctness isn't value. If you don't have tests, you're basically guessing.

**Changes made:**
- Removed chatbot artifacts ("Great question!", "I hope this helps!", "Let me know if...")
- Removed significance inflation ("testament", "pivotal moment", "evolving landscape", "vital role")
- Removed promotional language ("groundbreaking", "nestled", "seamless, intuitive, and powerful")
- Removed vague attributions ("Industry observers")
- Removed superficial -ing phrases ("underscoring", "highlighting", "reflecting", "contributing to")
- Removed negative parallelism ("It's not just X; it's Y")
- Removed rule-of-three patterns and synonym cycling ("catalyst/partner/foundation")
- Removed false ranges ("from X to Y, from A to B")
- Removed em dashes, emojis, boldface headers, and curly quotes
- Removed copula avoidance ("serves as", "functions as", "stands as") in favor of "is"/"are"
- Removed formulaic challenges section ("Despite challenges... continues to thrive")
- Removed knowledge-cutoff hedging ("While specific details are limited...")
- Removed excessive hedging ("could potentially be argued that... might have some")
- Removed filler phrases and persuasive framing ("In order to", "At its core")
- Removed generic positive conclusion ("the future looks bright", "exciting times lie ahead")
- Made the voice more personal and less "assembled" (varied rhythm, fewer placeholders)


### Attribution

This skill is ported from [blader/humanizer](https://github.com/blader/humanizer) (MIT licensed), which is itself based on [Wikipedia: Signs of AI writing](https://en.wikipedia.org/wiki/Wikipedia:Signs_of_AI_writing), maintained by WikiProject AI Cleanup. The patterns documented there come from observations of thousands of instances of AI-generated text on Wikipedia.

Original author: Siqi Chen ([@blader](https://github.com/blader)). Original repo: https://github.com/blader/humanizer (version 2.5.1). Ported to Hermes Agent with Hermes-native tool references (`read_file`, `patch`, `write_file`) and guidance for when to load the skill. The original 29 patterns come from the source, and the before/after examples (including the full worked example) are kept as demonstrations. Patterns 30-34 and the "marketing and blog clichés" list added to pattern 7 are Hermes additions and are not part of the upstream source. The skill's own instructional prose has also been lightly edited to follow its own guidance (for example, removing em dashes and negative parallelism from the narration) so the skill models the writing it asks for. Original MIT license preserved in the `LICENSE` file alongside this `SKILL.md`.

Key insight from Wikipedia: "LLMs use statistical algorithms to guess what should come next. The result tends toward the most statistically likely result that applies to the widest variety of cases."
