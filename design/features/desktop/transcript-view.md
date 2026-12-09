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

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent that runs three tool calls with a mid-turn pause so
  the live Working row is observed before completion.

## Requirements

- **TRANSCRIPT-001**: Choosing Compact from the pane menu hides tool traces during and after a multi-tool turn while showing a single unnamed Working live row and preserving all tool calls on the gateway, persists Compact across reload, and switching back to Detailed renders the folded tool trace line.
  Required scenarios: compact-and-detailed-transcript-view

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/transcript-view.ts` on a
  local world with the Chromium window and mock Codex. It replaces the stress
  step `transcriptView`.

## Verification

- `verification/eval/desktop/stories/transcript-view.ts`
