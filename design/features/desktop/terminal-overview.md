# Terminal agent badges, Agents overview peek, narrow PTY keys, and pane open

## User intent

Terminals reporting OSC 7501 `programStatus` for Claude Code (blocked) and Codex
(working) display their agent badges in the sidebar, group into Needs you and
Working in the Agents overview with a live `TerminalPeek`, keep ArrowDown/ArrowUp
keys isolated to `terminals.write` inside the narrow inline `TerminalPeek`, and
open the terminal pane with its agent badge and blocked state on Enter.

Sources, each quoted where a rule below rests on it:

- [Share a terminal between views](../../../docs/state/services/desktop/workspace/share-a-terminal-between-views.md):
  terminal agent badges, overview grouping, inline PTY peek, and opening the
  terminal pane.
- [Review agents, answer requests, and reply from the overview](../../../docs/state/services/desktop/workspace/review-agents-answer-requests-and-reply-from-the-overview.md):
  Needs you vs Working grouping and keyboard navigation in the Agents overview.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/terminal-overview.mjs`).

## Observations and assumptions

- The window loads `/desktop.html` over a scripted Playwright WebSocket gateway
  serving blocked Claude and working Codex terminals with live `terminals.outputAdded`.

## Requirements

- **TERMOVW-001**: Blocked Claude and working Codex terminals render sidebar badges, group under `needsYou` and `working` in Agents overview with `TerminalPeek`, route ArrowDown/ArrowUp to `terminals.write` in narrow inline peek without stealing focus, and open the terminal pane with header badge on Enter.
  Required scenarios: terminal-agent-badges-overview-peek-narrow-pty-keys-and-pane-open

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/terminal-overview.ts` on a
  local world with Chromium. It replaces
  `verification/desktop/scripts/terminal-overview.mjs`.

## Verification

- `verification/eval/desktop/stories/terminal-overview.ts`
