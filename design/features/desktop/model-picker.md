# Model and thinking-level picker

## User intent

A person presses the model's name in the composer and gets a short list of the
models they starred, with the one in use. "All models" opens every model, with
search and a tab for each provider. With nothing starred, every model shows at
once. Thinking is a slider in the same popover, with Fast beside it. Starring a
model never moves the list or changes which list is open.

Sources, each quoted where a rule below rests on it:

- [Personalize the home header and composer](../../../docs/state/services/desktop/workspace/personalize-the-home-header-and-composer.md):
  starring, thinking-level staging, Fast availability, and model switching
  coordinate between the composer chip, picker dialog, and gateway turn
  runtime.
- Tracking issue `#1974` (`#2045`, replacing the `picker` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent.
- Which list opens is decided when the picker opens, and held until it closes.

## Requirements

- **PICKER-001**: The picker opens on the starred models with the one in use, or on every model when nothing is starred. Starring moves nothing and an unstarred model stays until the picker is opened again. Moving the thinking slider keeps the picker open, choosing a model closes it and keeps the level, Fast is offered only for a model that has it, and the next turn runs on that model with supported access.
  Required scenarios: star-short-list-level-and-switch-model

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/model-picker.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `picker`.

## Verification

- `verification/eval/desktop/stories/model-picker.ts`
