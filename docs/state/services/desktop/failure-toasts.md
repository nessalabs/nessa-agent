---
id: desktop-failure-toasts
title: Failure toasts in the desktop window
kind: statechart
status: implemented
summary: Every failure the window reports pops up as a small card in the
  bottom-right corner. The same failure again folds into its card; cards close
  themselves after eight seconds unless the pointer or focus is on them or the
  window is hidden. A card with something the person has to see stays.
parent: desktop
sources:
  - src/desktop/toasts/model/toasts.ts
  - src/desktop/toasts/application/toasts.ts
  - src/desktop/toasts/ui/toaster.tsx
  - src/desktop/toasts/ui/toast-stack.tsx
  - src/desktop/toasts/model/lift.ts
  - src/desktop/toasts/ui/use-lift.ts
  - src/desktop/ui/clear-places.ts
  - src/desktop/dependencies.ts
  - src/desktop/workspace/application/ssh-hosts.ts
  - src/desktop/workspace/model/ssh-hosts.ts
  - src/desktop/workspace/model/terminal.ts
  - src/desktop/workspace/ui/terminals/command-terminal.tsx
  - src/desktop/workspace/ui/terminals/use-open-terminal.ts
  - src/desktop/workspace/ui/chat-views/outputs-menu.tsx
  - src/desktop/workspace/model/chat-act.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/DesktopFailureToasts.tla
  config: tla/services/desktop/DesktopFailureToasts.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T01:59:19.037Z
  config: tla/services/desktop/DesktopFailureToasts.cfg
  modelDigest: 82205877c091912faa55da246c25a2abedcc463752b6ed280d31ff5af414bd06
  states: 1120
  held:
    - TypeOK
    - OneToastPerKey
    - LastRaisedInFront
    - HeldStandsStill
    - NeverEarly
    - SoonestHasTimer
    - StaysUntilClosed
    - Witness
  broke: []
  unchecked: []
---
# Failure toasts in the desktop window

A failure used to be said where it happened, as a line under a row. Now
every failure the window reports is raised as a toast: a small card in the
bottom-right corner with a mark, a short title and, when there is one, a
short reason. When the failure has a next step in the person's hands (such as
opening channel settings for a missing folder or showing open terminals at the
terminal limit), the card offers one action button that takes that step and
closes the card. Otherwise, pointing at or focusing a card shows a copy button
(the full details) and a close badge. Up to three cards stack; pointing at or
focusing the stack fans them out.

A failure that comes with `seen` (typing in a document that could not be saved)
has something the person has to see. Its card has no countdown, is not pushed
out by later failures, stays such a card when the failure repeats (the store's tests), and tells
whoever raised it once the person closes it.

Two cards here are not failures: a chat set aside, with Undo, and a reminder that
is due, which stays as a card with `seen` does
([reminders](../../../../design/features/desktop/chat-reminders.md)).

## Who owns what

| Fact | Owner | How others learn it |
| --- | --- | --- |
| Which toasts are shown, in what order, and each one's countdown | the window's one toast store (`createToasts`, `toasts/application/toasts.ts`), made in `dependencies.ts` | `subscribe`; the `Toaster` draws what it says |
| What a failure says | the place that failed: `failureNote` for SSH hosts, `terminalOpenFailureNote` (`model/terminal.ts`) for terminal opens, `chatActNote` (`model/chat-act.ts`) for what is done to a chat, the Outputs menu's | `raise(failure)` with a key that names the failing thing |
| Whether the countdowns stand still | the `Toaster`: `pointer` while the pointer is over the stack, `focus` while focus is inside it (checked again whenever a card leaves), `hidden` while the document is hidden | `hold` / `release`; the stack fans out while `pointer` or `focus` holds |
| How far above the corner the stack stands | `liftOver` (`toasts/model/lift.ts`), measured by `useLift` on every frame while a card is shown, because panes and boxes also move without changing size. A fanned-out stack stands still, and comes down only if it would leave the window | the stack's `--toast-lift` |
| Which places must not be covered | the chat's dock and the decision's (`useKeptClear`), and every box that can be spoken into, through its field (`useFieldKeptClear`, `ui/clear-places.ts`), while it is drawn | `ClearPlaces`; places under a cover (`underCover`) do not count |
| The clock and timers | injected `now` and `after` | the store reads the time only through them |

```mermaid
stateDiagram-v2
    [*] --> Empty
    Empty --> Shown: raised / new card in front
    Shown --> Shown: raised, same key / fold, count again, move to front
    Shown --> Shown: raised, new key / new card in front, oldest that closes by itself past five leaves
    Shown --> Held: pointer or focus on the stack, or window hidden / every countdown stands still
    Held --> Held: raised / card in front, its countdown waits
    Held --> Shown: last hold ends / every countdown runs from where it stood
    Shown --> Shown: timer for the soonest fires [same version, time up] / close it
    Shown --> Shown: timer fires [older version or not yet due] / nothing
    Shown --> Empty: last card closed or timed out
    Held --> Empty: last card closed
```

## Countdowns and the one timer

A card's countdown is `leftMs` from `since`; holding sets `leftMs` to what
is left and `since` to nothing. After every event the store cancels its
timer and asks for one at the soonest running deadline. That timer's expiry
names the card's id and version and the time it fired. The reducer closes
the card only when the version still matches and the deadline has come, so
a timer that lands after a fold, a hold or a close changes nothing even if
the cancel did not happen. The model assumes no cancel at all.

A failure that later succeeds closes its card by key. Keys are unique among
the cards, so that is a close of one card, which the model already allows at
any time.

## Rules (checked by DesktopFailureToasts, all part of TOAST-001)

| Rule | Invariant |
| --- | --- |
| One card per failure key, ids never shared, at most five kept that close by themselves | `OneToastPerKey` |
| The failure raised last is in front until it is closed | `LastRaisedInFront` |
| While the pointer or focus is on the stack or the window is hidden, no countdown runs; once neither holds, all run | `HeldStandsStill` |
| A timer never closes a card before its time or while held, however late it lands | `NeverEarly` |
| Every running card has a timer coming: the soonest has one for its version and deadline | `SoonestHasTimer` |
| A card with something to see goes only when it is closed | `StaysUntilClosed` |

Bounds: three keys, one of them for failures that have to be seen, one kept, a one-tick countdown, three raises, two hold
reasons (the code has three, which the store treats alike); keys and holds
are checked up to symmetry. `NeverEarly` counts each card's run time in its
own ghost, from the holds alone, not from the countdown the code keeps. Time is kept as what is
left on each countdown and each timer, so a pause part-way through a
countdown is left to the model tests' random-order property test. Probes:
`scripts/state-docs/probes/desktop-failure-toasts.mjs` (eight controls, each
breaking its rule, and two witnesses: a timer for an older version lands
after a fold, and a card is held while its timer comes due).

## Evidence

[Model tests](../../../../src/desktop/toasts/model/toasts.test.ts) (with a
random-order property test over the same rules),
[store tests](../../../../src/desktop/toasts/application/toasts.test.ts) and
the eval story
[`ssh-host-add-failure-toast`](../../../../verification/eval/desktop/stories/ssh-host-add-failure-toast.ts).
