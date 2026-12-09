# Composer row layout, model tiles, and stacked folding

## User intent

In Advanced mode, the composer row displays the model's short name without its
family prefix, places model, Fast, access, hairline divider, and Send from left
to right with no project picker and nothing below the composer card, draws
square provider tiles inside the all-models picker, and folds unfocused empty
composers into a clickable wake circle when three panes are stacked in a short
window while keeping drafted and focused panes unfolded.

Sources, each quoted where a rule below rests on it:

- [Personalize the home header and composer](../../../docs/state/services/desktop/workspace/personalize-the-home-header-and-composer.md):
  composer controls follow a fixed left-to-right order in Advanced mode and
  compact unfocused empty panes when vertical space is tight.
- Tracking issue `#1974` (`#2045`, replacing the `composer` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent and Advanced mode enabled so the full composer row is
  visible.

## Requirements

- **COMPOSER-001**: The composer row names the model short, orders model, Fast, access, hairline, and Send left to right with nothing below the card, renders square provider tiles inside the model picker, and folds unfocused empty stacked panes into a circle that focuses and unfolds its pane on click while keeping drafted panes unfolded.
  Required scenarios: composer-row-order-model-tiles-and-stacked-fold

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/composer-row.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `composer`.

## Verification

- `verification/eval/desktop/stories/composer-row.ts`
