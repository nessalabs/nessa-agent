# Desktop interaction performance budget

## User intent

Budgeted desktop interactions (splitting panes, moving panes, closing panes,
toggling the sidebar, typing in the composer, and opening/leaving the Agents
overview) complete their functional effects under 4× Chromium CDP CPU
throttling while keeping frame timing observers calibrated and error-free.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Desktop verification](../../../docs/state/feature-verification.md)

## Requirements

- **PERFBUDGET-001**: Budgeted desktop interactions execute their functional effects under calibrated 4× Chromium CDP CPU throttling with zero page errors, valid frame telemetry and a longest main-thread task `<= 250 ms` for each. The longest frame is reported, not capped: a machine that draws without a GPU takes longer than any useful cap while the window is idle.
  Required scenarios: desktop-interactions-under-throttled-budget
- **PERFBUDGET-002**: Typing a follow-up in the composer while a multi-chunk transcript streams in a split-pane workspace delivers every character without drops, keeps W3C Event Timing `inputP95 <= 2 × FRAME_BUDGET_MS` (100 ms) and longest main-thread task `<= 250 ms` with valid frame telemetry, and settles with zero page errors.
  Required scenarios: composer-typing-stays-responsive-while-transcript-streams

## Plan

- [x] `spec-test` Eval story calibrating 4× CDP CPU throttling and measuring budgeted desktop interactions with functional verification.
- [x] `spec-test` Eval story measuring frame timing and keystroke latency while typing in the composer during multi-chunk transcript streaming in a split-pane workspace.

## Verification

- `verification/eval/desktop/stories/perf-budget.ts`
- `verification/eval/desktop/stories/streaming-composer-stress.ts`
