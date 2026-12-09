# Desktop workspace smoke

## User intent

The desktop workspace loads cleanly with its ambient grain layer, keeps empty
drafts out of the session list until sent, supports sending text and
attachment-only messages, splits panes beside the current chat, opens and
closes Settings (including Advanced › Experimental and Setup), and opens and
dismisses the Agents overview without console or page errors.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Desktop verification](../../../docs/state/feature-verification.md)

## Requirements

- **SMOKE-001**: The desktop workspace loads with panes and its ambient grain tile, keeps empty drafts unlisted, sends text and attachment-only turns, splits panes, opens and closes Settings, and opens and dismisses the Agents overview with zero page or console errors.
  Required scenarios: desktop-workspace-smoke

## Plan

- [x] `spec-test` Eval story verifying workspace load, ambient grain, draft-unlisted, send, attachment-only send, split pane, Settings navigation, Agents overview toggle, and clean error log.

## Verification

- `verification/eval/desktop/stories/desktop-smoke.ts`
