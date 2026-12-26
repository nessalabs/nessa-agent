# Simple and Advanced app modes

## User intent

A person switches between Simple and Advanced mode in Settings › Advanced ›
Mode. Simple hides Terminal from Settings and folds the model picker, Fast
toggle, and access control under the composer's `+` menu, where choosing a
model closes the picker, returns focus to `+`, and runs the next message on
that model. Advanced restores Terminal and individual feature toggles, where
"Simplified composer" folds and unfolds the composer row.

Sources, each quoted where a rule below rests on it:

- [Personalize the home header and composer](../../../docs/state/services/desktop/workspace/personalize-the-home-header-and-composer.md):
  local composer appearance and mode preferences persist in browser storage
  (`nessa.desktop.app-mode`) without altering agent configuration or server
  history.
- Tracking issue `#1974` (`#2045`, replacing the `appMode` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent so a model picked under `+` runs the next turn.

## Requirements

- **APPMODE-001**: Switching to Simple hides Terminal and feature switches and folds model, Fast, and access under `+`, where picking a model returns focus to `+` and runs the next turn on that model; switching back to Advanced restores Terminal and feature switches, and Simplified composer folds and unfolds the composer row while persisting `nessa.desktop.app-mode`.
  Required scenarios: simple-and-advanced-composer-modes

- **APPMODE-002**: A preset is a named list of features. Choosing one turns each feature's switch to match it, and Settings names the preset whose features are exactly those shown, or Custom. Nothing is stored for a preset, so a surface asks for a feature and never for a preset.
  Required scenarios: presets

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/app-mode.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `appMode`.

## Verification

- `verification/eval/desktop/stories/app-mode.ts`
