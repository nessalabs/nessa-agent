# Chat details card and Decisions focus view

## User intent

Opening a chat's details card from its header button or keyboard shortcut places
it under the pane header and at least 12px above the composer; Escape closes it
and restores focus; its Decisions row reports a waiting agent ask and opens the
Decisions focus view (closing the card and suppressing the card shortcut), where
Show/Hide chat toggles the conversation beside Decisions and answering the
decision clears both the list ask and the host review notice.

Sources, each quoted where a rule below rests on it:

- [Chat details card and focus view](../../../docs/state/services/desktop/workspace/chat-details-card-and-focus-view.md):
  card placement, keyboard shortcut, focus return, Decisions focus view, and
  Show/Hide chat toggle.
- [Enable review notices](../../../docs/state/services/desktop/workspace/enable-review-notices.md):
  host review notice posted on `owner-ask` and withdrawn when answered.
- Saurav, 2026-12-28, on the card open beside a long chat: "when we open that
  sidebar, like we shouldn't see the scroll bar up there like that. It looks off.
  Can you remove that?"
- Tracking issue `#1974` (`#2045`, replacing the `chatDetails` stress step).

## Observations and assumptions

- The window runs in Chromium with the desktop host bridge (`world.window.host`)
  and a mock Codex agent calling `nessa-agents` `ask_owner`.

## Requirements

- **CHATDET-001**: The chat details card sits below the pane header and at least 12px above the composer, returns focus on Escape, opens with `data-instant` via `ControlOrMeta+Alt+KeyI`, opens Decisions in focus view while suppressing the card shortcut, toggles the side chat via Show/Hide chat, and answering the decision clears the list ask and withdraws the host review notice.
  Required scenarios: chat-details-card-and-decisions-focus-view
- **CHATDET-002**: While the chat details card is open its chat shows no scroll bar, keeps its messages in line with the composer and still scrolls; closing the card brings the scroll bar back.
  Required scenarios: chat-scroll-bar-leaves-with-the-card, chat-scroll-bar-leaves-with-the-card-in-webkit

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/chat-details-decisions.ts` on
  a local world with the Chromium desktop-host window and mock Codex. It replaces
  the stress step `chatDetails`.
- [x] `eval` Story `verification/eval/desktop/stories/chat-details-scroll-bar.ts`
  and `chat-details-scroll-bar-webkit.ts` on a local world with the desktop-host
  window of each engine and mock Codex.

## Verification

- `verification/eval/desktop/stories/chat-details-decisions.ts`
- `verification/eval/desktop/stories/chat-details-scroll-bar.ts`
- `verification/eval/desktop/stories/chat-details-scroll-bar-webkit.ts`
