# See what each turn changed in the window

## User intent

After a turn the person sees how much it changed, and can open exactly that. Saurav,
2027-01-01: "we don't keep track of what that turn changed". On the first picture of it:
"i dont like this showing changed 2 files so far", so nothing is counted while a turn
runs. On files an agent may not have changed: "how are we showing that to users".

Sources: [issue 3546](https://github.com/nessalabs/nessa-agent/issues/3546),
[what each turn changed](../gateway/turn-changes.md), which holds what the gateway keeps
and tells, and [the card that merges a chat's work](chat-work-card.md), which this count
stands on.

## Observations and assumptions

- The gateway lists the turns that ended. It says for each what it changed, how many
  other files changed meanwhile, or that it was not kept.
- Two reads can be answered in the other order than they were asked.

## Requirements

- **TURNCARD-001**: Once a turn has ended, the card after the last message counts the files of the latest turn that changed any, with its lines. When a later turn changed nothing, the card says that the count is an earlier turn's. Files that others changed meanwhile are counted apart. In a folder the chat shares, the card shows the count without a button to merge. While the chat works there is no card. When the latest turn was not kept, or is not listed yet, no older turn is counted in its place.
  Required scenarios: counts-the-latest-turn, a-question-only-turn, others-are-counted-apart, shared-folder, hidden-while-working, not-tracked, not-listed-yet
- **TURNCARD-002**: Each earlier turn that changed files has a small count: beside its tools in the detailed view, and under the message when it is pointed at or focused in the compact view. The turn the card counts is not counted a second time.
  Required scenarios: beside-the-tools, under-in-compact, not-twice
- **TURNCARD-003**: A count opens the changes view on the diff of that turn. There another turn, or all of the chat, can be picked. A turn that was not kept says that it was not tracked, never that it changed nothing.
  Required scenarios: opens-that-turn, picks-a-turn, not-tracked, nothing-changed, shown-in-the-window
- **TURNCARD-004**: Files that others changed during the turn are listed under its own, each with the chat whose turn changed it, or "Not sure who". The chat is named as this window knows it on that gateway.
  Required scenarios: others-are-listed-apart, named-on-its-gateway
- **TURNCARD-005**: Only the newest read of a chat's turns counts, in whatever order the answers come.
  Required scenarios: newest-read-counts

## Plan

The turns are read when the chat's work is read, by the same rule for when to look
([`fresh-reads`](../../../src/desktop/workspace/ui/chrome/fresh-reads.ts)).
`stepTurns` in `model/changed-turns.ts` holds the order of reads. Its test walks every
order of three reads and their answers, which is the whole of its state.

The changes view has one reader for a chat's change and a turn's change. The turn is part
of what it reads, so an answer for one turn never shows under another.

## Verification

- `src/desktop/workspace/model/changed-turns.test.ts`
- `src/desktop/workspace/adapters/gateway/changes-gateway.test.ts`
- `src/desktop/workspace/ui/transcript/work-card.test.tsx`
- `src/desktop/workspace/ui/transcript/turn-count.test.tsx`
- `src/desktop/workspace/ui/chat-views/changes-view.test.tsx`
- `verification/eval/desktop/stories/turn-changes-in-the-window.ts`
