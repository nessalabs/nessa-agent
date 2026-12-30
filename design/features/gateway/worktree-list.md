# Feature: The list of worktrees

## User intent

Saurav, 2026-12-30, on the worktree plan: "please complete e2e no need to ask me". The plan's
next part is "The Worktrees list, with sizes and restore". People who use worktrees elsewhere
complain most about old copies that pile up, or that go with work inside.

A worktree here is a chat's [own copy](chat-base.md). One whose chat was deleted while it had
work stays on the disk. This feature shows those, lets a person remove one without losing its
work, and brings it back.

## Requirements

- **WTLIST-001**: The list names each worktree Nessa made for a chat: used by a chat, kept because it has work and no chat, or removed. For one, Nessa says how much disk space comes free without it. A file that is also linked from elsewhere doesn't count. Space that files share with the project on some disks can count, so this is the most that comes free.
  Required scenarios: what-comes-free
- **WTLIST-002**: Removing a kept worktree first saves each change in it, also files Git doesn't know yet, and its last commit. Bringing it back gives the same files, with their changes still open, on the same commit. It is on its branch again, unless that branch went on or is in use elsewhere: then it is on no branch. Files Git ignores are not saved, like when a chat is deleted.
  Model rules: gateway-removed-copies#NothingLost
  Required scenarios: what-was-there-comes-back, work-no-branch-has, a-branch-that-went-on
- **WTLIST-003**: A worktree stays when it can't be saved whole: another repository is inside, Git hasn't finished something in it, Git was told to skip a change in it, or part of it can't be read. It also stays when something in it changed while it was saved. The person is told which. One that a chat uses is never removed here.
  Model rules: gateway-removed-copies#OnlyWhatCanBeSavedGoes, gateway-removed-copies#NothingLost
  Required scenarios: what-can-not-be-saved-whole-stays, a-chats-own-and-one-that-is-gone
- **WTLIST-004**: When Nessa stops halfway, the worktree is afterwards either whole in its folder or whole among the removed ones, and never in neither. Removing and bringing back are written down with who asked before they take effect. What can't be written down isn't done. One whose project is gone can't come back, and stays in the list.
  Model rules: gateway-removed-copies#NothingLost, gateway-removed-copies#NeverForgotten, gateway-removed-copies#NothingIsLeftBehind, gateway-removed-copies#NeverStuck
  Required scenarios: nessa-stopped-before-the-folder-went, nessa-stopped-while-the-folder-went-or-came, both-are-known-and-the-folder-is-gone, what-can-not-be-written-down-is-not-done, a-project-that-is-gone, a-chat-that-has-the-folder
- **WTLIST-005**: Settings, Chat has the list in Advanced mode, for each environment. Those in use are one line with their number and size. A kept one says why it stays and how big it is, with Remove when it can go. A removed one can be brought back; the ten removed last are shown. Only a person in Nessa's window removes one or brings it back.
  Required scenarios: over-the-gateway, no-agent-removes, the-newest-removed, sizes-as-they-come, why-it-stays, remove-and-bring-back, what-can-not-go, each-environment, in-the-window

## Plan

`OwnCopies` keeps owning which worktrees there are. Beside the records of chats and of kept
copies it gets one for each removed copy: where it was, its last commit, and one more commit
with everything that was open. A Git ref, `refs/nessa/removed/<chat>`, keeps those commits from
being cleaned up. It is no branch, so no branch list shows it.

A folder is only cleared once its kept record is gone, and that goes only after what was saved
was compared with the folder again. So one question tells Nessa what to do after a stop: a copy
with a kept record is in its folder, and one without is what was saved.

The comparison and the clearing are two steps. Something written in the folder in the moment
between them is lost. No chat works there, so only a person or a program they started could.

Removed copies stay until they are brought back. They cost only what changed. Nothing is
removed by itself.

Listing reads one record for each copy, O(copies). Measuring one reads its whole folder,
O(files), and is asked for one at a time.

## Verification

- WTLIST-001 to 005: `crates/nessa-away/tests/away/removed_copies.rs`, with real Git.
- WTLIST-005 for agents: `crates/nessa-gateway-host/tests/cli/surface.rs`.
- WTLIST-005 in the window: `src/desktop/settings/model/worktree-list.test.ts` and
  `src/desktop/settings/ui/worktree-list-rows.test.tsx`.
- WTLIST-005 through the whole app: `verification/eval/desktop/stories/worktree-list.ts`.
- The model: `docs/state/tla/services/gateway/RemovedCopies.tla`.
