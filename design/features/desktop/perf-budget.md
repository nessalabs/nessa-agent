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

- **PERFBUDGET-001**: Budgeted desktop interactions execute their functional effects under calibrated 4× Chromium CDP CPU throttling with zero page errors and valid frame telemetry.
  Required scenarios: desktop-interactions-under-throttled-budget

## Plan

- [x] `spec-test` Eval story calibrating 4× CDP CPU throttling and measuring budgeted desktop interactions with functional verification.

## Verification

- `verification/eval/desktop/stories/perf-budget.ts`
