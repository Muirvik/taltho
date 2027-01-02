---
name: art-directed-ui-design-systems
description: "Run a structured art direction process for websites, pages, dashboards, and design systems, with explicit tokens, relevant interaction references, accessibility checks, and visual critique. Use for new interfaces and redesigns."
---

# Art-Directed UI & Design Systems

Combines structured token specification (`DESIGN.md` style), world-grounded art direction, platform-native discipline, and bespoke visual asset production so multi-theme or richly atmospheric designs feel cohesive rather than like a generic template with a dark coat of paint.

## 1. Pre-pixel brief and two-pass planning

### Pre-flight: Detect and calibrate before designing
1. **Detect existing systems first:** Check the repo for `DESIGN.md`, tokens, Tailwind configs, component libraries, or adjacent screens. If a design system or brand already exists, adopt it. Never introduce a second visual language unless asked for a redesign.
2. **Saved preferences are priors, not silent mandates:** Surface durable user aesthetic preferences explicitly at brief time so the user can redirect if the current project needs a different tone.
3. **Lock four calibration axes** (decide and state defaults when the user leaves them open):
   - **Market and language:** Match the audience's primary language, script, currency, and trust conventions.
   - **One memorable takeaway:** The single impression or action a first-time viewer should remember in 5 seconds.
   - **Expression register (R1 to R4) and interaction depth (I1 to I4):** Name how loud the visuals should be (`R1 Utility`, `R2 Composed`, `R3 Expressive`, `R4 Experimental`) and how active the surface is (`I1 Static` to `I4 Interactive tool`). For Persuade pages, include one purposeful signature interaction (estimator, live preview, configurator) reachable early, not decorative scroll tricks.
   - **Visual anchor type:** Explicitly pick one anchor (`photograph`, `real product capture`, `type as image`, `color field`, `diagram`, `illustration`, or `video`). Zero photographs is a valid, strong decision when chosen intentionally; never add stock photos just to fill space.

### Pass 1: Visual world & physical references
Before writing HTML or CSS, define:
1. **Primary job of the surface:** What the user actually does in the first 5 seconds.
2. **Physical and print/hardware references:** Draw from real tangible artifacts in the brief's cultural world (bookbinding, letterpress, etched brass plates, painted manuscripts, weathered leather, military/aerospace instrument panels, architectural inlay, matte anodized hardware) instead of other AI SaaS templates.
3. **Token specification:**
   - **Palette (5 to 7 named hex values):** Ground, elevated matte surface, crisp hairline border, primary ink, tinted secondary ink, primary accent, functional status colors (ok, warn, error). Keep `action.primary` on the brand scale (or within roughly 40 degrees of brand hue); never import default blue/indigo/violet buttons into a non-blue brand.
   - **Typography (2 deliberate families + optional data mono):** Choose real, loaded/self-hosted webfonts with distinct roles (e.g., high-craft editorial serif or engraved display + readable humanist sans + crisp technical mono strictly for telemetry/timestamps).
   - **Signature geometry & texture:** Commit to one consistent material grammar (e.g., tactile grain + forged brass hairlines + subtle chamfered hardware corners on an instrument deck, or archival vellum/obsidian book plates on a journal).
   - **Bespoke visual assets:** Decide where real generated/authored illustrations, emblems, or textured plates belong so the page has genuine visual craft instead of crude CSS/SVG doodles.

### Pass 2: Anti-default self-critique
Review the Pass 1 plan skeptically:
- Ask of every decision: **was this chosen from the brief, or did it just happen?**
- Could this layout belong to any generic template if the logo changed? If yes, change the layout structure (e.g., editorial split masthead, asymmetric index, tactile instrument rail, full-bleed illustrated header with matte framing).
- Are multiple themes fighting each other? Unify them through shared material rules (consistent lighting, warm matte ground, one metal accent, disciplined signal colors) rather than slapping neon colors next to medieval motifs.

## 2. Integrating generated artwork cleanly

When generating custom illustrations or emblems for web interfaces:
- Prompt explicitly for a background color matching the page ground (`#12100e`, `#141210`, etc.), zero text/letters in the image, cohesive medium (e.g., oil painting, copperplate engraving, concept-art diorama, matte brass relief), and generous breathing room around the focal subject.
- Blend artwork into the page using clean framing (hairline brass/ink border, subtle vignette, or seamless edge fade into the exact background hex), never ugly rounded-box drop-shadows or mismatched rectangular stickers.
- Optimize image dimensions and weight (WebP/PNG appropriately sized) and provide clean `alt` text.

## 3. Native mobile and iOS platform conventions

When designing for iOS (SwiftUI, UIKit, React Native) or mobile apps, a native interface must feel **predictable before it feels distinctive**:
- Use a navigation stack for hierarchy, a tab bar for a small set of top-level destinations, and sheets for self-contained tasks.
- Preserve edge-swipe back navigation, system safe-area insets, and native controls/pickers/alerts unless the app already has a coherent custom system.
- Account explicitly for keyboard avoidance, Dynamic Type scaling, dark mode, reduced motion, comfortable touch targets, and complete states (loading, empty, error, success, permission denied, offline, disabled, recovery).

## 4. Verification checklist

- Verify every webfont actually loads (check computed `fontFamily` or self-host local WOFF2 files so privacy blockers or CSP cannot fall back to system fonts).
- Verify all live APIs, routes, filters, interactive controls, and mobile responsiveness work with zero console or network errors.
- Review rendered screenshots at desktop and mobile widths and run `UI Stress-Test & Slop Audit` before handing off.

## 5. Reference shelf

Choose references by the question being solved. A visual identity, interaction model, accessibility review, and component implementation need different sources. Use the existing project's design system and stack first.

### Interaction behavior

Use [21ar/open-ui](https://github.com/21ar/open-ui) when a page or app needs a concrete interaction pattern. Start with its [AI guide](https://github.com/21ar/open-ui/blob/main/AI.md), then use `guides/index.json` or `browse/tags.md` to find one close example and, when useful, another example with a different constraint. Read the guide and inspect the actual recording or frames before coding.

Record the trigger, resting and intermediate states, what stays anchored, commit and cancel conditions, focus destination, and motion. Translate that behavior into the target project's components and tokens. Treat it as interaction evidence, not a complete visual identity or a mandate to copy a screen.

### Visual direction and design tokens

- Use [Anthropic's frontend-design skill](https://github.com/anthropics/skills/tree/main/skills/frontend-design) as a prompt to make specific choices from the brief and critique generic defaults. Keep the client's brief and existing brand above any reference skill.
- Use [Google's DESIGN.md format](https://github.com/google-labs-code/design.md) when a project benefits from persistent design guidance. Pair concrete tokens with plain-language rationale. Only include sections that fit the project, and lint the document if the project already uses the format.
- Browse [VoltAgent's awesome-design-md](https://github.com/VoltAgent/awesome-design-md) for brand-specific token and visual-language examples, and [awesome-design-systems](https://github.com/alexpate/awesome-design-systems) for links to established systems. Verify any detail against the original product or its official documentation because collections can be incomplete or stale.
- Reference [agshinrajabov/no-slop-design](https://github.com/agshinrajabov/no-slop-design) (MIT) for register/anchor calibration and DTCG token flows, [Nutlope/hallmark](https://github.com/Nutlope/hallmark) (MIT) for brand-page floor checks, and [LeoStehlik/no-slop-ui](https://github.com/LeoStehlik/no-slop-ui) (MIT) for operational dashboards.
- For native Apple HIG references, prefer upstream MIT [ehmo/platform-design-skills](https://github.com/ehmo/platform-design-skills) and [emilkowalski/skills](https://github.com/emilkowalski/skills) (`apple-design`) over unverified third-party hosted bundles.

These are references, not instructions that override the brief. Do not lift a brand's logo, exact page, code, or image into another project without checking rights and the user's request.

### Implementation and review

- Check the existing stack before selecting a component library. [shadcn/ui](https://github.com/shadcn-ui/ui) provides customizable component source, [Radix Primitives](https://github.com/radix-ui/primitives) provides low-level accessible behaviors, and [Tailwind CSS](https://github.com/tailwindlabs/tailwindcss) provides utility classes. Use only what fits the project; do not add a dependency just because a reference uses it.
- Use [Lucide](https://github.com/lucide-icons/lucide) when a coherent open icon family fits the product. Avoid mixing icon styles within one interface.
- Use [Vercel's web-design-guidelines skill](https://github.com/vercel-labs/agent-skills/tree/main/skills/web-design-guidelines) for a focused UI and accessibility audit after implementation. It is a review checklist, not a substitute for art direction.
- Verify keyboard use and visible focus, narrow and wide layouts, contrast, reduced motion, and relevant loading, empty, error, cancel, and success states. For touch interactions, also check short drags, quick repeats, and interrupted gestures.

Keep a short source note in the handoff: which examples informed the design, what was observed, and what was an implementation choice. Recheck upstream sources when a future task depends on current versions or current features.

## 6. References, honest content and design log (added 2026-12-24, from no-slop-design and ui-taste)

- References: at least 5 annotated, at least 30 percent from outside UI, at least 2 from the audience's market, none from Dribbble or Behance concepts. Each with a "Taken:" line. Moodboard first for Deep work only (new brand at R3 to R4); standard work gets one recommended direction inside `DESIGN.md` plus a five-line alternative one register away.
- Honest content: never fabricate metrics, testimonials, logos or urgency. Use bracketed placeholders and list what must be supplied. Unstated service or delivery options are proposals, marked as proposed, never written as fact.
- Design log across runs: surface polarity, hue family, typeface class, first-viewport composition and UI dialect. Two unrelated industries alike on two or more axes means a house style. Differ on at least 2 axes, but never on an axis the market fingerprint fixes. Measure the pixels when a screenshot exists; never record only a declared surface label.
- Android follows Material 3 (iOS section 3 covers HIG). Native screens: `Native Mobile UI Taste`.
- no-slop-design scripts (`build_tokens.py`, `contrast.py`, `slop_lint.py`, `shoot.py`, `design_log.py`) are local Python. Read before running; compile only the formats the target consumes (web: `css,tailwind`).
