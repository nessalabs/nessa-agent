# One thing that cannot be drawn stays one thing

## User intent

Saurav (2027-01-02), on the threading audit's findings: batch them and fix
them. Finding 38: one message that throws while it is drawn replaced the whole
window, its sidebar, every other chat and the composer, with
"Nessa can’t start", and it came back on every restart because the message is
part of the chat.

[LOADFALL-002](load-fallback.md) owns the outermost screen, when nothing inside
caught the failure. This feature is the nets inside it.

## Scope

| In this feature | Elsewhere |
| --- | --- |
| A message, a card, a chat or a layout that throws while it is drawn | Errors outside drawing, and where crashes are reported: [issue 3523](https://github.com/nessalabs/nessa-agent/issues/3523) |

## Who owns what

| Fact | Owner |
| --- | --- |
| That one message, card or part that loads late could not be drawn, and trying it again | `ShownBoundary` in `src/conversation/ui/shown-boundary.tsx` |
| That one chat or one layout could not be drawn | `SurfaceBoundary` in `src/desktop/lazy/lazy-surface.tsx` |
| That the window could not be drawn | `RootBoundary` in `src/startup/ui/root-boundary.tsx` |

## Requirements

- **SAFETYNET-001**: In the window, in each of its three layouts, a message that cannot be drawn is replaced by one line that says so, with "Try again". The messages around it, the composer and the sidebar stay. It is drawn again when the message changes or the person asks.
  Required scenarios: one-bad-message
- **SAFETYNET-002**: In the window, in each of its three layouts, a chat that cannot be drawn is replaced within its pane. The sidebar stays, so another chat can be opened. A layout that cannot be drawn is replaced alone, and a card that shows a chat under the pointer is left out.
  Required scenarios: one-bad-chat, one-bad-layout
- **SAFETYNET-003**: In the panel, a message, a question or a card that cannot be drawn is replaced by one line that says so. The other messages and the message box stay. So does the box when the chat itself, or what stands in its place, cannot be drawn, and another tab opens as usual.
  Required scenarios: one-bad-message, one-bad-card, one-bad-question, one-bad-chat

## Plan

- [x] `test` Each rule draws the real window or panel and makes one part throw. No eval story: no product path throws during render on purpose, so a story could only inject the throw the tests already do.

## Evidence

- SAFETYNET-001 and 002: `src/desktop/ui/one-bad-message.test.tsx`
- SAFETYNET-003: `src/panel/ui/one-bad-message.test.ts`
