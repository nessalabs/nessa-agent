# Picking file and image attachments from the composer

## User intent

A person uses Attach files in the composer's + menu to pick both a text file and a
PNG image (multiple selection), sees the text file staged by name and the image
by thumbnail, sends them with text so the gateway persists both and forwards
the image and workspace file bytes to the agent while the user bubble renders
both from the stored turn, and also sends a file-only turn from a whitespace
draft that completes with empty `userText` and renders the uploaded file.

Sources, each quoted where a rule below rests on it:

- [Compose and send the first message](../../../docs/state/services/desktop/chat/compose-and-send-the-first-message.md):
  files and images picked through the composer clear on send, persist on the
  gateway turn, and render from source-backed attachments.
- Tracking issue `#1974` (`#2045`, replacing the `attach` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent that reports `${prompt.images}` and `${prompt.files}`.

## Requirements

- **ATTACH-001**: Picking a text file and a PNG image stages both tiles, clears them on Send, persists both on the gateway and delivers them to the agent, renders both on the source-backed user bubble, and allows a file-only turn from a whitespace draft with empty `userText`.
  Required scenarios: pick-files-send-and-attachment-only-turn

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/composer-attach.ts` on a
  local world with the Chromium window and mock Codex. It replaces the stress
  step `attach`.

## Verification

- `verification/eval/desktop/stories/composer-attach.ts`
