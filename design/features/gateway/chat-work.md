# Feature: Add a chat's work to its project

## User intent

Saurav, 2026-12-30, on worktrees: "we should be the ones managing and doing all the
stuff as needed properly." A chat that works in its own copy leaves its work on a branch
of its own. A person wants it in the project without using Git, without losing what they
have open, and wants to be able to take it back.

Sources: [issue 3312](https://github.com/nessalabs/nessa-agent/issues/3312),
[a chat that starts from a branch](chat-base.md), and
[the state page](../../../docs/state/services/gateway/chat-work.md).

## Observations and assumptions

- Git says whether a commit is in a branch's history. Nothing else is asked for that.
- The target is the branch the chat's copy was made from. It can be the one the
  project's folder is on, or one that no folder has.
- A person or a program can write in the project's folder and in the chat's copy at any
  moment. Git compares the files it is about to change right before it changes them.
- Combining two trees without a folder needs Git 2.40 or later.
- A person who puts the project's folder on another branch in the instant between the
  look and the move can have that branch moved instead, and only when the chat's work
  already builds on it.
- Nessa looks for an unfinished step of Git and for other folders on the target before
  the move. What starts between that look and the move is read from what Git says, in
  English.
- When another program holds the lock on the target's name, Git can write the files
  before it finds out. The branch stays, and trying again finishes the add.
- A step's audit event can be written twice when Nessa stops, or can not save its record,
  right after writing it. It is missing only when Nessa stops between the move and the
  note and somebody then takes the commit out of the branch's history.
- While work is added, the chats of the family can not be read or written to, and an
  agent that messages one of them can be told to try again. Nessa waits at most 5
  seconds for the family and 10 for other adds in the repository. Git's own work on the
  files has no limit.
- Threads that share a chat's copy are the ones Nessa knows. A program an agent left
  running can still write there while the work is added. What it writes later is new work.

## Requirements

- **CHATWORK-001**: Adding saves the chat's open changes as a commit on its own branch, then brings all of its work that is not there yet onto the target as one commit with both histories. Files Git ignores stay behind, repositories among them. A person's settings for how Git merges do not change the result; a repository's own attributes do. When the target is the branch the project's folder is on, the folder shows the work.
  Required scenarios: adds-to-the-folder, adds-to-a-branch-no-folder-has, open-changes-are-saved, merge-settings-do-not-change-it, added-through-the-gateway
- **CHATWORK-002**: Nothing a person has open is overwritten. When a file the work changes has an open edit, or an untracked or ignored file is in the way, adding and undoing change nothing and name the files.
  Required scenarios: an-open-edit-in-the-way, an-untracked-file-in-the-way, an-open-edit-elsewhere-stays
  Model rules: gateway-chat-work#EditsStay
- **CHATWORK-003**: Work that can not be combined changes nothing on the target, and the answer names the files. The chat's own commits stay. What follows then is in [Let a chat's agent combine its work](chat-work-combine.md).
  Required scenarios: a-conflict-changes-nothing
- **CHATWORK-004**: Undo takes back the last add and nothing else. Commits made since stay. When they changed the same lines, undo changes nothing and names the files. Adding again brings all of the work back, with what is new.
  Required scenarios: undo-keeps-later-commits, undo-that-can-not-be-done, add-again-after-an-undo
  Model rules: gateway-chat-work#UndoTakesOnlyTheAdd, gateway-chat-work#AddBringsAll
- **CHATWORK-005**: The target moves only from the commit the result was made for, and one chat at a time adds in a repository. Two chats that add at once both end up on the target, or one is refused and has changed nothing.
  Required scenarios: two-chats-add-at-once, somebody-commits-meanwhile
  Model rules: gateway-chat-work#CommitsStay
- **CHATWORK-006**: Whether work was added is read from Git each time. After Nessa stopped halfway, the answer is what Git has. A step that never landed pushes no step out that did.
  Required scenarios: stopped-before-it-landed, stopped-after-it-landed, the-target-was-reset, steps-that-never-landed-push-nothing-out, a-locked-branch-can-be-tried-again
  Model rules: gateway-chat-work#KnowsWhatLanded
- **CHATWORK-007**: Adding and undoing are refused, with nothing changed, while a turn runs in the chat, in a thread that shares its copy, or in the folder of the chat that started it, for a chat without its own copy on this machine, when the target is gone, when another folder than the project's is on the target, and when Git has not finished something in the project's folder: a merge, rebase, cherry-pick, revert, patch or bisect. No turn starts in those chats until it is done, and none of them is deleted or moved to another machine: who asks, whether the chat still stands and where it works are read again once they are all held. Adding is also refused for a copy whose folder is gone or on another branch than its own, that holds an untracked repository Git does not ignore, or in which Git has not finished something or files still conflict.
  Required scenarios: while-a-turn-runs, a-chat-that-stays-busy, undo-is-refused-too, a-conflict-in-the-copy, a-turn-that-starts-meanwhile-waits, a-chat-that-is-deleted-meanwhile, a-chat-that-moves-away-meanwhile, no-copy-of-its-own, work-that-is-not-on-this-machine, a-copy-that-is-not-whole, a-copy-on-another-branch, the-copys-folder-is-gone, a-repository-git-ignores-stays-behind, the-target-is-gone, another-folder-has-the-target, git-has-not-finished-in-the-projects-folder
  Model rules: gateway-chat-work#NoTurnMeanwhile
- **CHATWORK-008**: Saving, adding and undoing each write one audit event with the branch that moved, its commit before and after, the cause, who asked, and the failure if there was one. When the event can not be written the answer is a failure that says it may have happened, no other step is taken, and the event is written as soon as it can be. When a chat is deleted, its copy stays until Git has said of every step whether it landed. A refusal because a turn runs, or because the chat has no copy, changes nothing of the copy and has no event.
  Required scenarios: each-step-is-audited, a-step-that-was-not-audited-is-audited-later, a-step-is-audited-after-its-commit-is-gone, a-copy-stays-until-its-steps-are-known, a-refusal-that-can-not-be-audited-changes-nothing
  Model rules: gateway-chat-work#OneAtMostIsUnnoted
- **CHATWORK-009**: `sessions.getWork`, `sessions.addWork` and `sessions.undoWork` answer only the chat's owner. What became of the work is an outcome with at most the first 100 files, and says when there are more. A refusal says whether it may have happened.
  Required scenarios: only-the-owner-asks, where-the-work-stands-is-told, each-outcome-is-told, a-refusal-says-whether-it-may-have-happened, a-shut-door-changes-nothing
- **CHATWORK-010**: The changed files of a chat with its own copy are those that are not on the target yet, also when the target is ahead of what the remote has. When all of its work is there, they are the files the last add brought. New edits after an add are listed alone, and after an undo the files that adding again would bring back are listed, as long as the copy still holds them. A listing shows what is in the copy, so when the chat took the undo into its own branch, nothing is listed although the work can still be added again. Files other people committed to the target are not among them. When the target is gone, they are counted from the project's main branch.
  Required scenarios: counts-from-the-target, counts-the-last-add, counts-again-after-an-undo, the-copy-took-the-undo-in, counts-what-landed, the-target-is-gone, a-chats-changes-name-its-start, lists-against-the-start-it-is-told

## Plan

The chats' service checks who asks and that no turn runs, and asks its `WorkingCopies`
port. `OwnCopies` in `nessa-away` owns the copy and its record, so it also keeps the
steps. Git is reached only through `Worktrees`.

`ChatWorkArea` in the gateway turns each answer into the wire's.

Before it asks, the service holds every chat of the family, so that no turn can start in
one of them until the step is done.

Each step costs one merge of the changed files and one walk of the target's history to
the step's commit.

## Verification

- `docs/state/tla/services/gateway/ChatWork.tla`
- `scripts/state-docs/probes/chat-work.mjs`
- `crates/nessa-away/tests/away/chat_work.rs`
- `crates/nessa-conversation/tests/conversation/parent_stop/placement.rs`
- `crates/nessa-gateway-chat-work/tests/chat_work.rs`
- `verification/eval/turns/stories/chatwork-added-and-taken-back.ts`
