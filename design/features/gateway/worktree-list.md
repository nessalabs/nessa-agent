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
- **WTLIST-002**: Removing a kept worktree first saves each change in it, also files Git doesn't know yet, what was staged, and its last commit. Bringing it back gives the same files, byte for byte, with the same changes open and staged, on the same commit. It is on its branch again, unless that branch went on or is in use elsewhere: then it is on no branch. Files Git ignores are not saved, like when a chat is deleted, and neither are empty folders.
  Model rules: gateway-removed-copies#NothingLost
  Required scenarios: what-was-there-comes-back, what-was-staged, the-branch-it-was-on, a-change-git-has-not-noticed, folders-no-one-may-write-in, work-no-branch-has, a-branch-that-went-on
- **WTLIST-003**: A worktree stays when it can't be saved whole: another repository is inside, Git hasn't finished something in it, Git was told to skip a change in it, or a folder made from what was saved is not the same, file by file. That happens when Git changes files as it saves them, or shows only some of them. The person is told which. One that a chat uses is never removed here.
  Model rules: gateway-removed-copies#OnlyWhatCanBeSavedGoes, gateway-removed-copies#NothingLost
  Required scenarios: what-can-not-be-saved-whole-stays, a-chats-own-and-one-that-is-gone
- **WTLIST-004**: Nessa saves, compares, clears and builds a worktree only in a place of its own, never where the worktree was. When it stops halfway, the worktree is afterwards either whole in its folder or whole among the removed ones. When something else took its folder meanwhile, that stays, and the worktree waits. Removing and bringing back are written down with who asked before they take effect, and also when they are refused or fail. What can't be written down isn't done. When a stop or a failure turns one back, that is written down too, later if need be. One whose project is gone can't come back, and stays in the list. A chat can't be made again under the same id while its worktree is among the removed ones.
  Model rules: gateway-removed-copies#NothingLost, gateway-removed-copies#OnlyOneIsWhole, gateway-removed-copies#NeverForgotten, gateway-removed-copies#NothingIsLeftBehind, gateway-removed-copies#NeverStuck
  Required scenarios: nessa-stopped-before-the-folder-went, nessa-stopped-while-the-folder-went-or-came, both-are-known-and-the-folder-is-gone, what-was-made-to-compare-goes-before-it-is-home, someone-elses-folder-in-its-place, another-worktree-is-broken, git-did-not-know-yet-where-it-is, what-can-not-be-written-down-is-not-done, one-that-did-not-come-back-is-written-down, one-that-went-back-is-written-down-later, what-is-cleared-later-is-written-down-once, a-project-that-is-gone, the-chat-is-made-again
- **WTLIST-005**: Settings, Chat has the list in Advanced mode, for each environment. Those in use are one line with their number and size. A kept one says its size, or also why it can't go, with Remove when it can. A removed one can be brought back; the ten removed last are shown first. Only a person in Nessa's window removes one or brings it back.
  Required scenarios: over-the-gateway, no-agent-removes, the-newest-removed, sizes-as-they-come, why-it-stays, remove-and-bring-back, what-can-not-go, each-environment, in-the-window

## Plan

`OwnCopies` keeps owning which worktrees there are. Beside the records of chats and of kept
copies it gets one for each removed copy: where it was, its branch, its last commit, and
one more commit with everything that was open. That commit has what was staged as its second parent. A Git ref,
`refs/nessa/removed/<chat>`, keeps them from being cleaned up. It is no branch, so no branch
list shows it.

To remove one, Nessa first moves the folder to a place of its own, `own-copies/moving/<chat>`.
From then on nothing that uses the old path writes in it. It saves the work there, builds a
second folder from what was saved in `own-copies/trying/<chat>`, and compares the two, each
file Git doesn't ignore, byte for byte. Only when they are the same does the kept record go,
and after that the folder. Otherwise the folder moves back.

Bringing one back builds it in that same place and moves it to its folder at the end. A move
never replaces a folder that has something in it. So what Nessa clears is always its own.
When the disk refuses to delete a folder, such as one that belongs to another user, Nessa puts
it aside there under another name and tries again the next time it clears one.

After a stop two questions tell what to do. A kept record means the worktree is whole, in its
folder or in the moving place, from where it goes home. Without one, what was saved counts and
the moving place is cleared.

A program that still has a file open in the folder can write to it after it moved. No chat
works there, so only a program a person started could.

Removed copies stay until they are brought back. They cost only what changed. A kept one is
also [removed by itself](worktree-clear-up.md) after a week without a change.

Listing reads one record for each copy, O(copies). Removing one needs the space of its files a second
time for a moment. Measuring one reads its whole folder, O(files), and is asked for one at a
time.

## Verification

- WTLIST-001 to 005: `crates/nessa-away/tests/away/removed_copies.rs`, with real Git.
- WTLIST-005 for agents: `crates/nessa-gateway-host/tests/cli/surface.rs`.
- WTLIST-005 in the window: `src/desktop/settings/model/worktree-list.test.ts` and
  `src/desktop/settings/ui/worktree-list-rows.test.tsx`.
- WTLIST-005 through the whole app: `verification/eval/desktop/stories/worktree-list.ts`.
- The model: `docs/state/tla/services/gateway/RemovedCopies.tla`.
