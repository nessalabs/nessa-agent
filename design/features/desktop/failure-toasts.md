# Failure toasts

## User intent

Saurav (2026-12-12, project thread "Add failure notifications and simplify
phone linking"): "whenever we encounter issues ... I saw the error message
printed like right below that card, which looks like super weird ... every
single failure should pop up as that small [card] ... right corner down. We
might make it configurable for users later on." On the mock: the title,
subtext, copy and close together "feels off"; the approved v2 shows a mark
and words at rest, with copy and a close badge only on hover.

Sources:

- [Failure toasts state page](../../../docs/state/services/desktop/failure-toasts.md)
  owns the chart and the TLA+ model.
- [Devices dashboard](../../../docs/state/services/desktop/workspace/devices-dashboard.md)
  for the SSH host rows whose failures move here.

## Decisions

- Saurav approved mock v2 (2026-12-12 08:23Z): a card at rest is a mark and
  words; on pointer or focus it shows a copy button (right) and a round close
  badge (top-left). The close badge dismisses the notice and is not a row
  action, as the phone notice's close is not (`data-notice-dismiss`, which
  the coherence probe leaves out of its one-action rule). Title weight 500.
- The toast and the phone notice share one notice card
  (`src/desktop/ui/notice-card.css`): same padding, mark on the first line,
  title weight and words. The toast's fill is near opaque, because cards
  stack over one another and the ones behind must not show through.

## Observations and assumptions

- One store per window (`createToasts` in `src/desktop/dependencies.ts`)
  holds every toast; places that fail call `raise` with a key naming the
  failing thing, so a repeat folds instead of stacking.
- Time comes only from the injected `now` and `after`; the model keeps time
  as what is left, and the model tests' property test covers a pause part-way
  through a countdown.
- A card that is news and not a failure, a new device in the account, carries
  the device mark in the quiet text color. The red mark stays for failures.
- The position is bottom-right for now. Making it configurable is later work.
- The bottom-right corner is also where a person writes: a chat's composer and
  its microphone reach into it. So the cards stand above the composer there,
  and in the corner where nothing is in the way. A chat's dock and a decision's
  dock say so themselves, and a box that can be spoken into says so through its
  field, so no box with a microphone can be forgotten.
- A failure inside a dialog that stays open for its answer (a confirm whose
  question is still being asked) is not a failure of the window: only the
  failures that used to be printed under rows, in a notice dialog, or under a
  terminal pill move here.

## Requirements

- **TOAST-001** [model]: In the model of every order of raises, closes, holds, ticks and late timers, one card per failure key and at most the kept number of cards that close by themselves; a card with something to see goes only when it is closed; the failure raised last is in front until closed; no countdown runs while anything holds and all run once nothing holds; no timer closes a card early or while held; the soonest running card always has a timer coming.
  Model rules: desktop-failure-toasts#OneToastPerKey, desktop-failure-toasts#LastRaisedInFront, desktop-failure-toasts#HeldStandsStill, desktop-failure-toasts#NeverEarly, desktop-failure-toasts#SoonestHasTimer, desktop-failure-toasts#StaysUntilClosed
- **TOAST-002**: The store folds a repeat into its card and counts it, closes each card once its eight seconds have run, never early and never for an older version, stands every countdown still while held, keeps one timer for the soonest, and closes the card of a failure that later succeeded. A card with something the person has to see stays until they close it, and whoever raised it is told then.
  Required scenarios: repeat-folds, never-early, held-stands-still, one-timer, resolved-closes, any-order, stays-until-closed, not-pushed-out
- **TOAST-003**: A refused SSH host action raises a toast naming the host and the short reason, with the full reason behind copy, and prints nothing under the host's row. The same action going through later closes that toast.
  Required scenarios: ssh-action-refused, ssh-retry-succeeds, ssh-host-add-refused-raises-a-toast
- **TOAST-004**: A command terminal that does not open, and an Outputs action that fails (open in a window, install, delete), raise a toast instead of a line under the pill or a notice dialog. An Outputs card is keyed by its action, chat and file id; the same action going through later closes its card, as does a terminal that opens on a later press.
  Required scenarios: terminal-does-not-open, terminal-opens-later, output-open-window-fails, output-install-fails, output-delete-fails, output-delete-succeeds
- **TOAST-005**: The window draws nothing until a failure; a card holds every countdown while the pointer or focus is on the stack or the window is hidden, and closes from its badge.
  Required scenarios: shown-held-and-closed, keyboard-close-of-one, hidden-window-holds
- **TOAST-006**: The cards never cover the composer of a chat, a box that can be spoken into, or the answer pill of a decision: they stand right above it, and rise as it grows. An open menu leaves them there. Under Settings or another view that covers those, or when there is no room above, the cards rest in the corner. While the pointer or focus is on them they stay where they are, and come down only when fanned out they would leave the window.
  Required scenarios: stands-above-the-composer, microphone-stays-in-reach
- **TOAST-007**: Pinning, archiving, renaming, forking, deleting, stopping a chat and starting a side chat raise a toast when they fail: the chat's name and the reason, under "Couldn’t …" when it was refused and "… may not …" when no answer came. Asking for the same action again closes it, so an older request that goes through cannot close what a newer one said. An action that says so itself (a side chat in its own pane) or that the person did not start raises none, and neither does a Stop that found nothing running or a delete after which the chat is gone. A Stop asked of the voice raises one too, since what the voice says leaves nothing to read. Refused or unanswered is what the gateway says about having acted, not a guess from the reason. Pin is offered only where chats can be pinned.
  Required scenarios: told-apart, every-action-says-so, two-at-once, said-once, refused-delete-says-so, refused-delete-says-so-webkit

## Plan

- [x] `model` State page, TLA+ model and negative controls before the store.
- [x] `store` Pure reducer and one-timer store in `src/desktop/toasts/`.
- [x] `move` SSH hosts (Settings › Devices), command terminal and Outputs menu raise toasts; `ErrorNote` is gone.
- [x] `chat` The chat actions of a row, a pane and the keyboard report to one place, `ChatActs`.
- [x] `eval` Story `ssh-host-add-failure-toast` through Settings › Devices.

## Verification

- Model: `docs/state/tla/services/desktop/DesktopFailureToasts.tla`, negative controls in `scripts/state-docs/probes/desktop-failure-toasts.mjs`.
- `src/desktop/toasts/model/toasts.test.ts`, `src/desktop/toasts/application/toasts.test.ts`, `src/desktop/toasts/ui/toaster.test.tsx`.
- `src/desktop/workspace/application/ssh-hosts.test.ts`, `src/desktop/workspace/ui/terminals/command-terminal.test.tsx`, `src/desktop/workspace/ui/chat-views/outputs-menu.test.tsx`.
- `src/desktop/toasts/model/lift.test.ts` for where the cards stand.
- `verification/eval/desktop/stories/ssh-host-add-failure-toast.ts`.
- `verification/eval/desktop/stories/failure-toast-above-the-composer.ts`.
- `src/desktop/workspace/model/chat-act.test.ts`, `src/desktop/workspace/adapters/store/chat-acts.test.ts`, and `verification/eval/desktop/stories/refused-delete-says-so.ts` with its `-webkit` twin.
