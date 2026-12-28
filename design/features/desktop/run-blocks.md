# Inline Run blocks for shell and console fences

## User intent

Shell and console fenced blocks in an agent reply can be executed inline via Run:
output renders under the block with prompt, command, and exit status without
hijacking chat scroll, the output box fits its printed rows and folds/unfolds,
Stop interrupts a running console fence with non-zero exit, Run again starts a
fresh run, and Open Beside moves the run into a terminal pane beside the chat.

Sources, each quoted where a rule below rests on it:

- [Share a terminal between views](../../../docs/state/services/desktop/workspace/share-a-terminal-between-views.md):
  running shell blocks inline and moving a run into a pane beside the chat.
- [Terminal record](../../../docs/state/services/desktop/workspace/terminal-record.md):
  gateway terminal listing, exit status, and cleanup lifecycle for runs.
- Issue `#2639`: a click on Open Beside as a run ends misses, because the button
  moves.
- Issue `#2772`: the box of one block shrinking moves the buttons of the blocks
  under it, and no look check draws a Run block.
- Tracking issue `#1974` (`#2045`, replacing the `run` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  against a local gateway built with `nessa-server/terminals` and a mock Codex
  agent returning both a `bash` fence and a `console` fence.

## Requirements

- **RUNBLK-001**: Shell and console fenced blocks execute inline with prompt, command, output, exit status, non-scroll-hijacking wheel behavior, fitted foldable output, Stop interruption, Run again, and Open Beside into a terminal pane that hides inline output.
  Required scenarios: run-shell-and-console-fences-inline-stop-and-beside
- **RUNBLK-002**: While the pointer is anywhere in a chat, a run ending there moves no button: Open Beside keeps its place, and so do the buttons of every other Run block, so a click still lands. The box stops at its printed rows once the pointer leaves the chat. The peek in the Agents overview is a chat here too. Run again gives the box its full height at once, as the answer to that press.
  Required scenarios: open-beside-stays-under-the-pointer-as-a-run-ends, open-beside-stays-under-the-pointer-as-a-run-ends-webkit

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/run-blocks.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `run`.
- [x] `eval` Story `verification/eval/desktop/stories/run-block-buttons-stay.ts`,
  and `run-block-buttons-stay-webkit.ts` for the engine the app ships in.
- [x] `test` `nextRunBox` in `src/desktop/workspace/model/run-block.ts` decides
  the box's height; every state is checked in `run-block.test.ts`.
- [x] `eval` Coherence screen `run-blocks`: one block that has not run and one
  whose run ended, in both themes.

Run again still grows the box, which moves the blocks below. That stays: it
happens once, in answer to the press, and the output has to be seen.

## Verification

- `verification/eval/desktop/stories/run-blocks.ts`
- `verification/eval/desktop/stories/run-block-buttons-stay.ts`
- `verification/eval/desktop/stories/run-block-buttons-stay-webkit.ts`
- `src/desktop/workspace/model/run-block.test.ts`
- Vitest `[RUNBLK-002|test|box-waits-for-the-pointer-to-leave-the-chat]` in `src/desktop/workspace/ui/transcript/run-block.test.tsx`, in a chat and in the peek
- `verification/eval/desktop/coherence-helpers/coherence-screens.mjs`, screen `run-blocks`
