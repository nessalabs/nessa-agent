# Add a chat's work from the window

## User intent

A chat that works in a worktree of its own leaves the project's folder alone. When it is
done, the person sees what it changed, merges it into the branch with one button, and can
take it back. Nobody needs to know Git for it.

Sources, each quoted where a rule below rests on it:

- [Issue 3324](https://github.com/nessalabs/nessa-agent/issues/3324): "when we click on
  that change files, maybe we can show that view so users can see exactly what changed".
- [Add a chat's work to its project](../gateway/chat-work.md): what the gateway adds,
  takes back and refuses, and where it says the work stands.
- [Issue 3546](https://github.com/nessalabs/nessa-agent/issues/3546): "i dont understand
  add to project thing what is project there?". The button names the branch since then.
- [See what each turn changed](turn-card.md): the count that stands on this card.
- [Add a chat's work from the window](../../../docs/state/services/desktop/workspace/chat-work-card.md):
  the states of the card and the three rules its model checks.

## Observations and assumptions

- The gateway reads from Git where the work stands each time it is asked, and says
  nothing for a chat without a worktree of its own.
- Work and an undo can both be possible: the last add is still the last thing on the
  target, and the chat went on after it.
- An answer to a change can get lost on the way. The change may still land.

## Requirements

- **WORKCARD-001**: A chat with a worktree of its own shows a card after its last message while there is work to add or an add to undo, in every app mode. While the chat works, when there is nothing to add or undo, and without such a worktree, there is no card, unless it shows [what the latest turn changed](turn-card.md).
  Required scenarios: after-the-last-message, nothing-to-do, hidden-while-working

- **WORKCARD-002**: The card shows only what the gateway read last. It asks when the chat is shown, when a turn ends, when the gateway is connected again, when the person comes back to the window, and after every change. "Merged" is shown when the gateway says that there is an add to undo and nothing more to add, never because it was asked for. Its menu has "Undo merge". While a change is on its way the buttons are shut, and a second press sends nothing.
  Required scenarios: newest-read-counts, asks-again-after-a-change, asks-when-a-turn-ends, asks-when-the-gateway-is-back, asks-when-the-person-is-back, one-change-at-a-time, both-shut-on-the-way, sends-one-request, added-in-the-window

- **WORKCARD-003**: What is in the way stands under the buttons in one sentence, with the first files, and nothing in the project changed. It stays until the next change, the end of the next turn, the next time the chat is shown, or the gateway is back. A change without an answer says that it isn't known, until a read shows that it was made. A change that was refused for another reason says that nothing changed. When the newest read fails, the card says that it couldn't check, until a read is answered.
  Required scenarios: what-is-in-the-way, names-the-files, goes-with-the-next-look, no-answer, refused-for-another-reason, a-read-fails, neither-is-possible, every-outcome-is-named, in-the-way-in-the-window

- **WORKCARD-004**: When no turn is counted, the card counts the files of the whole chat, and the count opens the changes view on their diff. They are counted again each time the work is read. Without a count the card says where the work isn't yet, or that there is nothing to add.
  Required scenarios: opens-the-changes, counted-again, no-count

- **WORKCARD-005**: The card can be used without seeing it. That the work was added is announced, and after a change the focus goes back to the button that was pressed, or to the one that is left.
  Required scenarios: added-is-announced, focus-stays-on-the-card

- **WORKCARD-006**: While the chat's agent combines both versions, the card says so and both buttons are shut. It asks the gateway again a second after each answer until that is over, and not while it is hidden. When files still hold both versions afterwards, the card names the first ones, and its button combines them again. What happens then is [the gateway's](../gateway/chat-work-combine.md).
  Required scenarios: says-that-it-combines, looks-until-it-is-over, nothing-is-asked-meanwhile, names-what-is-open

## Plan

- [x] `model` TLA+ model `docs/state/tla/services/desktop/workspace/ChatWorkCard.tla`
  with controls in `scripts/state-docs/probes/chat-work-card.mjs`.
- [x] `unit` `src/desktop/workspace/model/chat-work.test.ts` for the states and
  `src/desktop/workspace/adapters/gateway/work-gateway.test.ts` for the gateway's answers.
- [x] `component` `src/desktop/workspace/ui/transcript/work-card.test.tsx`, and
  `transcript.test.tsx` beside it for where the card stands.
- [x] `eval` Stories `chat-work-card.ts` and `chat-work-in-the-way.ts` in `verification/eval/desktop/stories` on a local
  world with the Chromium window and a mock agent.

## Verification

- `src/desktop/workspace/model/chat-work.test.ts`
- `src/desktop/workspace/adapters/gateway/work-gateway.test.ts`
- `src/desktop/workspace/ui/transcript/work-card.test.tsx`
- `src/desktop/workspace/ui/transcript/transcript.test.tsx`
- `verification/eval/desktop/stories/chat-work-card.ts`
- `verification/eval/desktop/stories/chat-work-in-the-way.ts`
