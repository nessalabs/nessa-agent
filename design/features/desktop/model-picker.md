# Model and thinking-level picker

## User intent

A person stars a model in the model picker so reopening lands on Starred,
adjusts its thinking level by sideways wheel swipe or clicking level bars
without closing the picker, closes the picker by clicking the model's name
while keeping the chosen level, sees Fast enabled only when the model offers
it, runs the next turn on that model with access mode updated or preserved as
supported, and unstars the model so it remains visible unstarred until Starred
is reopened.

Sources, each quoted where a rule below rests on it:

- [Personalize the home header and composer](../../../docs/state/services/desktop/workspace/personalize-the-home-header-and-composer.md):
  starring, thinking-level staging, Fast availability, and model switching
  coordinate between the composer chip, picker dialog, and gateway turn
  runtime.
- Tracking issue `#1974` (`#2045`, replacing the `picker` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent and Advanced mode enabled so the composer model chip
  and Fast control are mounted directly in the composer row.

## Requirements

- **PICKER-001**: Starring a model opens the picker on Starred, sideways wheel swipes and bar clicks change the staged thinking level without closing the picker, clicking the model name closes the picker and keeps the level, Fast reflects the chosen model, the next turn runs on that model with supported access mode, and unstarring keeps the row visible until Starred is next opened.
  Required scenarios: star-swipe-level-and-switch-model

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/model-picker.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `picker`.

## Verification

- `verification/eval/desktop/stories/model-picker.ts`
