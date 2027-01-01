# Simple and Advanced app modes

## User intent

A person switches between Simple and Advanced mode in Settings › Advanced ›
Mode. Simple hides Terminal from Settings and starts new chats in Auto
approval. Advanced restores Terminal and shows a switch for each feature, where
"Start chats in Auto approval" chooses the access a new chat starts with. The
composer looks the same in both modes.

Sources, each quoted where a rule below rests on it:

- [Personalize the home header and composer](../../../docs/state/services/desktop/workspace/personalize-the-home-header-and-composer.md):
  local composer appearance and mode preferences persist in browser storage
  (`nessa.desktop.app-mode`) without altering agent configuration or server
  history.
- Tracking issue `#1974` (`#2045`, replacing the `appMode` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent.

## Requirements

- **APPMODE-001**: Switching to Simple hides Terminal and the feature switches and starts a new chat in Auto approval; switching back to Advanced restores them and starts a new chat in Ask for approval, unless Start chats in Auto approval is on. Both persist in `nessa.desktop.app-mode`.
  Required scenarios: simple-and-advanced-modes

- **APPMODE-002**: A preset is a named list of features. Choosing one turns each feature's switch to match it, except "Start chats in Auto approval": how a chat starts is the person's own choice, so a preset neither changes it nor looks at it. Settings names the preset whose features are exactly those shown, or Custom. Nothing is stored for a preset, so a surface asks for a feature and never for a preset.
  Required scenarios: presets, presets-keep-the-starting-access

- **APPMODE-003**: The preset Coding shows every feature except sharing outside a team. With it a project's settings list its [worktrees](project-worktrees.md).
  Required scenarios: coding

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/app-mode.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `appMode`.

## Verification

- `verification/eval/desktop/stories/app-mode.ts`
