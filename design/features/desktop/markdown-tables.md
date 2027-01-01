# Streaming Markdown tables, code blocks, Mermaid diagrams, and KaTeX math

## User intent

When an agent streams a narrow and a wide Markdown table followed by fenced
code blocks, a Mermaid diagram, and inline/display KaTeX math, the transcript
renders the reply through `ReplyMarkdown` without redrawing finished table
cells, keeps prose/math in the conversation list preview while omitting tables
and code, fits the narrow table without scroll and scrolls the wide table with
directional edge fades and top-right copy buttons, renders the jump-to-latest
button on the composer's top edge when scrolled up, and keeps code blocks and
Mermaid diagrams dark even when the OS reports light color scheme.

Sources, each quoted where a rule below rests on it:

- [Transcript turn text](../../../docs/state/services/desktop/workspace/transcript-turn-text.md):
  streamed rich blocks preserve finished DOM nodes and keep dark code/diagram
  surfaces across OS color scheme changes.
- [Transcript scroll](../../../docs/state/services/desktop/workspace/transcript-scroll.md):
  scrolling away from the latest message surfaces the jump-to-latest control on
  the composer's top edge.
- Tracking issue `#1974` (`#2045`, replacing the `table` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent that pauses mid-stream between the tables and the
  code/diagram/math blocks.

## Requirements

- **TABLE-001**: Streaming narrow and wide Markdown tables, code blocks, Mermaid diagram, and KaTeX math preserves finished table DOM nodes, omits tables/code from list preview, renders directional scroll fades and copy buttons, rests jump-to-latest clear above the composer, and keeps code and Mermaid diagrams dark under light OS media emulation.
  Required scenarios: streaming-tables-code-math-and-scroll

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/markdown-tables.ts` on a
  local world with the Chromium window and mock Codex. It replaces the stress
  step `table`.

## Verification

- `verification/eval/desktop/stories/markdown-tables.ts`
