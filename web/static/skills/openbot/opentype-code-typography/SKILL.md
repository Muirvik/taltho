---
name: opentype-code-typography
description: "Design and review code examples, textareas, and developer interfaces that use OpenType or color fonts for syntax cues. Use when a font performs approximate highlighting or adds text feedback without a conventional syntax highlighter."
---

# OpenType Code Typography

Use font-driven highlighting as a visual enhancement. It does not replace a parser, a real syntax highlighter, accessible labels, or code validation.

## Workflow

1. **Name the job.** Decide whether the font is styling a static code example, an editable textarea, or an editor that must preserve precise syntax meaning. Keep the project's existing code style and design system in charge.
2. **Check the font's model and limits.** For Geist Mono Highlight, the font uses OpenType shaping and color palettes to approximate syntax classes. Its site says the classifier can mislabel words and that line breaks can change colors in an editable textarea. Treat it as a display experiment, not evidence that code is correct.
3. **Check rights before adding files.** Read the font's current license and third-party notices. Geist Mono Highlight lists the font under SIL Open Font License 1.1 and gpu-lexer code under MIT. Preserve required notices when redistributing files, and verify any other included assets separately.
4. **Build a fallback.** Follow the font's own CSS instructions. Keep a normal monospace fallback, avoid applying a code font to surrounding prose, and verify font loading and theme support in the browsers the project uses.
5. **Test real states.** Check long lines, wrapped text, mixed-language snippets, empty input, selection, caret visibility, copy and paste, light and dark themes, narrow viewports, keyboard use, and font-load failure. Compare an editable textarea with any read-only preview because they may shape text differently.
6. **Keep meaning available without color.** Maintain readable text and semantics. If token colors carry information, also provide semantic markup, labels, or a conventional highlighter. Check contrast for each palette and do not rely on color as the only distinction.
7. **Separate font demos from powerful launchers.** The Geist Mono Highlight page also links an unofficial Slack launcher that starts Slack with a remote debugging connection. The project warns that this can access the full separate session, including messages. Do not run it with a work account without IT approval, and do not use it as a routine font test.

## Sources

- [Geist Mono Highlight demo and usage notes](https://geist-mono-highlight.vercel.app/)
- [Vercel Labs gpu-lexer source and model card](https://github.com/vercel-labs/gpu-lexer)
- [gpu-lexer model card](https://github.com/vercel-labs/gpu-lexer/blob/main/MODEL_CARD.md)

Recheck the current release, browser behavior, and licenses before shipping a font. Keep observations from a demo separate from implementation choices in the target project.
