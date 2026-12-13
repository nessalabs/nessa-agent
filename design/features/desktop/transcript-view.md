# Compact and Detailed transcript views

## User intent

A person switches a conversation's transcript to Compact from the pane's `⋯`
menu: while tool calls run, the transcript renders no tool trace blocks and
only a single live "Working" row that names no tools; after completion, only
the reply shows while the gateway retains every tool call; the Compact choice
persists across a page reload; and switching back to Detailed renders the
folded tool trace summary for that turn.

Sources, each quoted where a rule below rests on it:

- [Read a conversation and watch the response](../../../docs/state/services/desktop/chat/read-a-conversation-and-watch-the-response.md):
  transcript view mode controls live tool-trace visibility locally without
  dropping tool records on the gateway, and persists across reloads.
- Tracking issue `#1974` (`#2045`, replacing the `transcriptView` stress step).
- Saurav, 2026-12-13, testing the dev build: "Maximum update depth exceeded"
  from the transcript while a published doc was open beside its chat; the
  earlier unreproduced blank transcript is `#2184`. TRANSCRIPT-002 rests on it.

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent that runs three tool calls with a mid-turn pause so
  the live Working row is observed before completion.

## Requirements

- **TRANSCRIPT-001**: Choosing Compact from the pane menu hides tool traces during and after a multi-tool turn while showing a single unnamed Working live row and preserving all tool calls on the gateway, persists Compact across reload, and switching back to Detailed renders the folded tool trace line.
  Required scenarios: compact-and-detailed-transcript-view
- **TRANSCRIPT-002**: Two transcripts of one chat open at once (the pane's, and the chat beside a document opened from it) each keep their own row sizes at their own width: sending from the chat beside the document shows the answer there, the gateway takes the message, and the window logs no error, in Chromium and WebKit. One mounted list writes a kept size store at a time (`size-holders.ts` in Nessa UI, checked over every order of mounts and unmounts).
  Required scenarios: send-beside-an-open-document

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/transcript-view.ts` on a
  local world with the Chromium window and mock Codex. It replaces the stress
  step `transcriptView`.
- [x] `eval` Story
  `verification/eval/desktop/stories/transcript-two-views-of-one-chat.ts` on a
  local world with Chromium and WebKit windows and mock Codex.
- [x] `model` `packages/react/src/lib/size-holders.test.ts` in Nessa UI.

## Verification

- `verification/eval/desktop/stories/transcript-view.ts`
- `verification/eval/desktop/stories/transcript-two-views-of-one-chat.ts`
