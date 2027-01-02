# Tool-trace waterfall live and settled disclosure

## User intent

When an agent executes multiple tool calls (including a failing call) separated
by pauses, the gateway records each call's status and timestamps, the live
running trace shows "Working" with each tool named once and no duplicate live
row underneath, and once settled the trace folds to a single "Ran N tools" line
that expands and collapses without scroll jump, positioning each call's bar on
the shared time axis without letting names collide with bars or changing failed
call label color.

Sources, each quoted where a rule below rests on it:

- [Read a conversation and watch the response](../../../docs/state/services/desktop/chat/read-a-conversation-and-watch-the-response.md):
  tool traces stream live while running and fold into an expandable waterfall
  once the turn settles.
- Tracking issue `#1974` (`#2045`, replacing the `trace` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent running three tool calls (one failed) separated by
  400 ms pauses and a mid-turn hold so the live running trace is observed.

## Requirements

- **TRACE-001**: A multi-tool turn (including a failed call) records timestamps and statuses on the gateway, renders a single live Working trace without a duplicate live row, folds to a single line on settlement, and expands/collapses without scroll jump while placing bars accurately on the shared time axis with non-overlapping names.
  Required scenarios: tool-trace-waterfall-live-and-settled

- **TRACE-002**: A running trace measures its calls against the same window clock their start times were moved onto, so time the computer spent asleep is never shown as work.
  Required scenarios: time-asleep-is-not-work

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/tool-trace.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `trace`.
- [x] `component` `src/desktop/workspace/ui/transcript/tool-steps.test.tsx` for
  the clock a running trace reads.

## Verification

- `verification/eval/desktop/stories/tool-trace.ts`
- `src/desktop/workspace/ui/transcript/tool-steps.test.tsx`
