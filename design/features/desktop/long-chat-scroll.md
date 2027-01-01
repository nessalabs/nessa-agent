# Long chat virtualized scroll, Jump to latest, and end-following

## User intent

Opening a long multi-turn conversation lands on its newest turn with no unread
stand-ins and no heading shown at the bottom. Wheeling up reaches the first
turn, sweeping down displays every turn once in order while keeping the number
of mounted DOM messages bounded by virtualization, clicking Jump to latest lands
and holds at the end (and a subsequent wheel moves away), and transient turn or
viewport height changes at the end keep the transcript following the bottom.

Sources, each quoted where a rule below rests on it:

- [Transcript follow](../../../docs/state/services/desktop/workspace/transcript-follow.md):
  end-following invariants across turn height changes and viewport resizing.
- [Transcript scroll](../../../docs/state/services/desktop/workspace/transcript-scroll.md):
  Jump to latest and fresh wheel detachment.
- [Transcript paging](../../../docs/state/services/desktop/workspace/transcript-paging.md):
  virtualized DOM bounds and ordered sweep through long histories.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/stress-steps/longChat.mjs`).

## Observations and assumptions

- Seeds a 36-turn conversation sequentially through `people.owner.app()` and
  mock Codex, then exercises scrolling, Jump to latest, and end-following in the
  Chromium desktop-host window.

## Requirements

- **LONGCHAT-001**: A long conversation opens on its newest turn, virtualizes mounted messages while sweeping top-to-bottom in exact turn order, lands at the end on Jump to latest, detaches on a fresh wheel, and preserves end-following across height changes.
  Required scenarios: long-chat-virtualized-scroll-jump-to-latest-and-end-following

- **LONGCHAT-002**: Jump to latest rests 12 px clear above the composer when a person scrolls up, can be pressed there, and hides once pressed, in Chromium and WebKit.
  Required scenarios: jump-rests-above-composer-webkit

It rises from the composer as it shows and sinks back as it leaves; with reduced
motion it only fades. In a chat whose plan is in view it stands at the
composer's right edge and takes no room from the chat as it comes and goes. The
markdown-tables story measures the gap in Chromium.

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/long-chat-scroll.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/stress-steps/longChat.mjs`.

## Verification

- `verification/eval/desktop/stories/long-chat-scroll.ts`
- `verification/eval/desktop/stories/jump-above-composer-webkit.ts`
