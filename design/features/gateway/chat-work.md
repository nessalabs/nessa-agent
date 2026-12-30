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
- Nessa reads why Git refused from what it says, in English.

## Requirements

- **CHATWORK-001**: Adding saves the chat's open changes as a commit on its own branch, then brings all of its work that is not there yet onto the target as one commit with both histories. Files Git ignores stay behind. When the target is the branch the project's folder is on, the folder shows the work.
  Required scenarios: adds-to-the-folder, adds-to-a-branch-no-folder-has, open-changes-are-saved, added-through-the-gateway
- **CHATWORK-002**: Nothing a person has open is overwritten. When a file the work changes has an open edit, or an untracked or ignored file is in the way, adding and undoing change nothing and name the files.
  Required scenarios: an-open-edit-in-the-way, an-untracked-file-in-the-way, an-open-edit-elsewhere-stays
  Model rules: gateway-chat-work#EditsStay
- **CHATWORK-003**: Work that can not be combined changes nothing on the target, and the answer names the files. The chat's own commits stay.
  Required scenarios: a-conflict-changes-nothing
- **CHATWORK-004**: Undo takes back the last add and nothing else. Commits made since stay. When they changed the same lines, undo changes nothing and names the files. Adding again brings all of the work back, with what is new.
  Required scenarios: undo-keeps-later-commits, undo-that-can-not-be-done, add-again-after-an-undo
  Model rules: gateway-chat-work#UndoTakesOnlyTheAdd, gateway-chat-work#AddBringsAll
- **CHATWORK-005**: The target moves only from the commit the result was made for, and one chat at a time adds in a repository. Two chats that add at once both end up on the target, or one is refused and has changed nothing.
  Required scenarios: two-chats-add-at-once, somebody-commits-meanwhile
  Model rules: gateway-chat-work#CommitsStay
- **CHATWORK-006**: Whether work was added is read from Git each time. After Nessa stopped halfway, the answer is what Git has.
  Required scenarios: stopped-before-it-landed, stopped-after-it-landed, the-target-was-reset
  Model rules: gateway-chat-work#KnowsWhatLanded
- **CHATWORK-007**: Adding and undoing are refused, with nothing changed, while a turn runs in the chat or in a thread that shares its copy, for a chat without its own copy on this machine, when the target is gone, when another folder than the project's is on the target, and when Git has not finished something in the project's folder. Adding is also refused for a copy with another repository in it, or with something Git has not finished.
  Required scenarios: while-a-turn-runs, no-copy-of-its-own, work-that-is-not-on-this-machine, a-copy-that-is-not-whole, the-target-is-gone, another-folder-has-the-target, the-projects-folder-is-in-the-middle-of-a-merge
- **CHATWORK-008**: Saving, adding and undoing each write one audit event with the target's commit before and after, the cause, who asked, and the failure if there was one.
  Required scenarios: each-step-is-audited
- **CHATWORK-009**: `sessions.getWork`, `sessions.addWork` and `sessions.undoWork` answer only the chat's owner. What became of the work is an outcome with at most the first 100 files. A refusal says whether it may have happened.
  Required scenarios: only-the-owner-asks, where-the-work-stands-is-told, each-outcome-is-told, a-refusal-says-whether-it-may-have-happened, a-shut-door-changes-nothing

## Plan

The chats' service checks who asks and that no turn runs, and asks its `WorkingCopies`
port. `OwnCopies` in `nessa-away` owns the copy and its record, so it also keeps the
steps. Git is reached only through `Worktrees`.

`ChatWorkArea` in the gateway turns each answer into the wire's.

Each step costs one merge of the changed files and one walk of the target's history to
the step's commit.

## Verification

- `docs/state/tla/services/gateway/ChatWork.tla`
- `scripts/state-docs/probes/chat-work.mjs`
- `crates/nessa-away/tests/away/chat_work.rs`
- `crates/nessa-conversation/tests/conversation/parent_stop/placement.rs`
- `crates/nessa-gateway-sessions/tests/chat_work.rs`
- `verification/eval/turns/stories/chatwork-added-and-taken-back.ts`
