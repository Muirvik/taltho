---
name: motion-and-interaction-polish
description: "Decide and build web and mobile motion with Emil Kowalski's frequency-first method: should it animate at all, what purpose, cheapest tool, correct easing and duration, interruption and exit handling. Use when adding, reviewing, removing or auditing animation, transitions, gestures, popovers, drag, hover or press states, or when a component feels sluggish or over-animated."
---

# Motion and Interaction Polish

Distilled from emilkowalski/skills (MIT, checked 2026-12-24): `emil-design-eng`, `animate`, `review-animations`, `improve-animations`, `find-animation-opportunities`, `remove-animations`, `animation-performance`, `choreograph`, `gestures`, `pick-ui-library`, and `mobile-native`. The files are plain Markdown with no scripts or dependencies; the only suggested installs are `npx expo install` for React Native and `npx playwright-core` for a layout-shift harness. Pair with `Interface Polish and Interaction Specs` for numeric specs and `Open UI and Interaction Design Reference` for real-app examples. The project's brief and existing motion tokens win over every default here.

## 1. Run the sequence in order

Never pick a curve before the first two gates.

### 1. Should it animate at all?

| Frequency | Decision |
| --- | --- |
| 100+ times per day (keyboard shortcuts, command palette, hover on dense lists) | No animation. Ever. |
| Tens of times per day (hover, list navigation) | Near-imperceptible only: fast and subtle, or nothing |
| Occasional (modals, drawers, toasts, navigation) | Standard animation |
| Rare or first time (onboarding, success, celebration) | Delight budget lives here |

Keyboard-initiated actions are a disqualifier, not a judgement call. Raycast has no open or close animation and that is correct for hundreds of uses a day. If the gate says no, say so plainly, write no animation, and offer the instant state change instead. Zero lines of code can be the success.

### 2. What is the purpose?

Name one, in these words: feedback, spatial consistency, state indication, preventing a jarring change, explanation (marketing or onboarding only), or delight (rare tier only). "It looks cool" on a frequently seen element is a reason to stop. Also check function: data the user reads or acts on should not move for style. A decorative mouse-tracking effect belongs on a marketing page, not on a graph in a banking app.

### 3. Cheapest tool that works

Walk down and stop at the first fit:

| Need | Tool |
| --- | --- |
| Hover, press, colour, state toggled by class or attribute | CSS transition |
| Entry on mount, no JS state | CSS `@starting-style` |
| Predetermined motion that must stay smooth while the page loads | CSS animation (transform and opacity run on the compositor) |
| Programmatic control with CSS performance, no library | WAAPI (`element.animate()`) |
| Springs, layout animation, exit animation, gesture-driven values | Motion (`motion.dev`) |

CSS animations beat JS under load: compositor properties do not drop frames while scripts or paint compete, while `requestAnimationFrame` animation does. Use CSS for predetermined motion, JS for dynamic and interruptible motion. Do not install a motion library for a fade.

### 4. Properties, curve and duration

- Animate only `transform` and `opacity` by default. Never animate width, height, top or left, and never use `transition: all`. Specify exact properties.
- Entering or exiting means ease-out: fast start, instant feedback. Moving or morphing on screen uses a custom curve from the existing tokens or easing.dev or easings.co. Never hand-roll `cubic-bezier(0.4, 0, 0.2, 1)` because it looks familiar, and never invent a duration. Extend the codebase tokens, do not fork them.
- Nothing appears from nothing: start at `scale(0.95)` with opacity, not `scale(0)`. Press states use `transform: scale(0.97)` on `:active`. Popovers scale from their trigger with `transform-origin` set to the trigger; modals stay centred.
- Durations stay short for UI feedback: 100 to 200 ms for operational transitions, 200 to 300 ms for standard entrances, longer only for rare delight with a reason. Fix the delay before adding a spring.
- Reduced motion and hover gating ship with the animation, not as a follow-up. Gate hover effects behind `@media (hover: hover)`. Keep a button and keyboard alternative for every gesture.

### 5. Interruption, exit and choreography

- Every animation is interruptible: reversing mid-gesture must not jump, and a re-trigger must restart from the current value, not from zero.
- Exits go back the way they entered when spatial consistency matters (toast in from bottom, out to bottom).
- Choreograph one orchestrated moment per surface (one page-load sequence or one reveal), not fade-up on every section. Stagger only to explain order, and keep the stagger tight.
- Drag and bottom sheets: momentum, overlay opacity matched to drag progress, velocity-aware dismissal, focus trapping, Escape to close. Default to a proven primitive (Base UI Drawer, Vaul) instead of hand-rolling a gesture that takes weeks of edge cases.

## 2. Review format

Review UI code as one Markdown table, one row per issue:

| Before | After | Why |
| --- | --- | --- |
| `transition: all 300ms` | `transition: transform 200ms var(--ease-out)` | Specify exact properties; avoid `all` |
| `transform: scale(0)` | `transform: scale(0.95); opacity: 0` | Nothing in the real world appears from nothing |
| `ease-in` on a dropdown | `ease-out` with a custom curve | Ease-in feels sluggish; ease-out gives instant feedback |
| No `:active` state on a button | `transform: scale(0.97)` on `:active` | Buttons must feel responsive to press |
| `transform-origin: center` on a popover | `transform-origin` set to the trigger | Popovers scale from their trigger, not from the centre |

State the frequency verdict first: if the surface is used 100+ times a day, the correct review is removal, not tuning.

## 3. Library picks, only when a need is proven

- Unstyled accessible primitives: Base UI. Command menus: cmdk. Toasts: Sonner. Drawers: Base UI Drawer. OTP inputs: input-otp. General animation: Motion. Number animation: NumberFlow. Syntax highlighting: shiki. Charts: Recharts for static and interactive dashboards.
- Pick by the interaction, not by familiarity. Check the existing stack first and do not add a dependency because a reference uses it.

## 4. Verify

Test in a real browser: hover, focus, press, release, cancel, disabled, loading, empty, error and success states; interrupted drags, rapid repeats, keyboard-only use, and `prefers-reduced-motion: reduce`. A gesture that only works with a mouse is unfinished.
