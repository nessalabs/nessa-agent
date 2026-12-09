# Paired agent catalogue in gateway and model picker

## User intent

The local gateway exposes its paired agent catalogue via `agents.list` with
configured models and approval modes, and the desktop composer model picker
renders those catalogue rows so selecting a model and sending a turn completes
cleanly.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Gateway state](../../../docs/state/services/gateway/README.md)

## Requirements

- **PAIRCAT-001**: The gateway's `agents.list` catalogue exposes available agents and models, the desktop model picker displays those catalogue rows, and sending a turn after selecting from the picker completes cleanly.
  Required scenarios: paired-catalogue-agents-and-model-picker

## Plan

- [x] `spec-test` Eval story verifying `client.agents.list()` catalogue entries, desktop model picker rows, and a completed turn with zero errors.

## Verification

- `verification/eval/desktop/stories/paired-catalogue-agents.ts`
