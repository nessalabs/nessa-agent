# Simple and Advanced app modes

## User intent

A person switches between Simple and Advanced mode in Settings › Advanced ›
Mode. Simple hides Terminal from Settings and folds the model picker, Fast
toggle, and access control under the composer's `+` menu, where choosing a
model closes the picker, returns focus to `+`, and runs the next message on
that model. Advanced restores Terminal and individual feature toggles, where
"Simplified composer" folds and unfolds the composer row.

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent so a model picked under `+` runs the next turn.

## Requirements

- **APPMODE-001**: Switching to Simple hides Terminal and feature switches and folds model, Fast, and access under `+`, where picking a model returns focus to `+` and runs the next turn on that model; switching back to Advanced restores Terminal and feature switches, and Simplified composer folds and unfolds the composer row while persisting `nessa.desktop.app-mode`.
  Required scenarios: simple-and-advanced-composer-modes

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/app-mode.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `appMode`.

## Verification

- `verification/eval/desktop/stories/app-mode.ts`
