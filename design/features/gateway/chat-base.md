# Feature: A chat that starts from a branch

## User intent

Saurav, 2026-12-28, on the iPhone app: "i want full support for nessa app". The
phone's New chat screen lets a person choose the branch a chat begins at, and
whether it works in the project's folder or in a copy of its own.

The primitive is a chat's base: the branch it begins at and whose folder it works
in. It is part of what `sessions.create` is asked, for every client, not of the
phone.

## Requirements

- **CHATBASE-001**: A base is refused before anything is made, saying that the folder is not a repository, that the branch is not there or lacks the project's folder, or that the project's folder is on another branch. A copied chat takes no base.
  Required scenarios: nothing-is-made-when-refused, a-refused-base-makes-no-chat, a-copy-and-a-base-do-not-mix
- **CHATBASE-002**: Without a copy of its own, the chat works in the project's folder, which must be on the branch already. Nessa never changes the branch of a folder a person works in.
  Required scenarios: the-projects-folder-on-its-branch
- **CHATBASE-003**: A chat's own copy is a Git worktree on a new branch that begins at the last commit of the one asked for. Work in the project's folder that no commit has stays there. Asking again for the same chat keeps its copy, unless that copy lacks the folder asked for now, which is refused.
  Required scenarios: a-copy-begins-at-the-branch, another-branch-for-a-chat-that-was-not-made, another-folder-of-the-same-repository, two-chats-never-share-a-branch
- **CHATBASE-004**: A copy that could not be made whole, or that no chat came to and that holds no work, leaves no folder, branch or record. A chat that is still being made keeps it. When it can not all go at once the refusal says so, and it is tried again.
  Required scenarios: a-copy-that-could-not-be-made-leaves-nothing, a-copy-no-chat-came-to, a-chat-that-is-still-being-made, a-copy-the-next-try-does-not-want, a-folder-someone-removed, a-branch-that-can-not-go-is-tried-again
- **CHATBASE-005**: A deleted chat's copy goes when nothing in it would be lost. Files Git ignores do not count, such as what a build made, and go with it. Its branch always stays. It never goes before the chat and each of its threads have stopped. What became of it is written down before its record goes, and a folder that can not go is tried again and written down once.
  Required scenarios: a-deleted-chats-copy, a-copy-goes-once-that-is-recorded, a-folder-that-can-not-go-is-recorded-once, a-copy-of-a-copy-goes-after-the-first, a-chat-has-let-go-once-its-threads-have-stopped
- **CHATBASE-006**: The chat's agent, and each thread it starts that has no copy of its own (THREADBRANCH-001), works in the chat's own copy.
  Required scenarios: a-chat-works-in-its-own-copy, a-chats-threads-work-where-it-works, a-copy-left-from-a-chat-that-was-not-made
- **CHATBASE-007**: `sessions.getReceipt` takes the base as it takes the model, and does not match a chat that was asked for with another one.
  Required scenarios: the-receipt-names-the-base
- **CHATBASE-008**: A copy that no chat has any more, and that holds work, stays on disk and stays in the list of kept copies, with the reason written down. Nessa never treats a kept copy as an unused one, also not once its work has a commit, and never uses it for another chat. A person can remove it, see [the list](worktree-list.md), and Nessa does [a week after the last change](worktree-clear-up.md), once its work is saved. It leaves the list once its folder is gone, and stays there while Nessa can not look at the folder. This also holds when Nessa does not know the chat, and then the branch goes only if another branch or tag, not just another name for this one, has each of its commits.
  Model rules: gateway-own-copies#NothingLost, gateway-own-copies#NeverForgotten, gateway-own-copies#KeptStays, gateway-own-copies#UnusedCopyGoes
  Required scenarios: a-kept-copy-stays-known, a-kept-copy-whose-folder-was-removed, a-kept-copy-that-can-not-be-looked-at, work-in-a-copy-whose-chat-is-not-known, nessa-stopped-while-it-kept-a-copy, a-deleted-chats-work-is-still-there
- **CHATBASE-009**: A copy holds work when a change in it has no commit, also one Git was told not to look at; when it is on a commit no branch or tag has; when another repository is inside it, also in a folder Git ignores; when Git has not finished something in it, such as a rebase; or when not all of it can be read or removed. Commits that were replaced or left behind do not count.
  Required scenarios: a-folder-with-another-repository-stays, work-that-status-does-not-show, work-written-while-nessa-looks
- **CHATBASE-010**: A client can leave the place to Nessa. In a project, the chat then gets its own copy from the branch the project's folder is on, when nothing was left out of it as Nessa looked: everything is committed, also what Git was told not to look at, Git is halfway through nothing, and there are no submodules and at most 50,000 files and 1 GiB. Otherwise the chat works in the project's folder. It does so too when the branch moves while Nessa looks, and when looking or copying fails or takes more than 30 seconds. A project's coordinator always works in the folder, because it lives as long as the project, and so do a chat outside a project, and a chat on a gateway that makes no copies. A message is refused for it only when a copy a try left behind can't be cleared, or a record can't be read. A copy an earlier try made is used as it is.
  Model rules: gateway-place-by-itself#NothingLeftOut, gateway-place-by-itself#WorksInItsOnlyPlace, gateway-place-by-itself#StaysWhereItStarted, gateway-place-by-itself#RefusedOnlyForWhatIsLeft, gateway-place-by-itself#AlwaysGoesOn
  Required scenarios: a-clean-project-gives-its-own-copy, anything-left-out-keeps-the-folder, nothing-to-copy-keeps-the-folder, a-later-try-keeps-the-place, a-first-try-in-the-folder, an-earlier-copy-in-the-way, never-refused-for-it, the-receipt-names-it, what-can-not-be-cleaned-up, what-takes-too-long-to-clean-up, a-branch-that-moves-after-the-look, a-projects-coordinator, a-chat-in-no-project, a-gateway-without-copies

## Plan

The chats' service has one port for this, `WorkingCopies`: start a chat from a
base, and name the folder a chat has of its own. It asks after the chat is
admitted and before its record is written, holding nothing that another chat waits
for, and admits the chat again after, and the base is part of the creation
binding, so the same request with another base is a conflict.

`OwnCopies` in `nessa-away` answers it with the worktrees it already makes for
chats that come home from another machine. It keeps one record for each copy,
written before the folder is made, and looks every 30 seconds for copies whose
chat was never made or was deleted. A copy whose chat is
still being made is left alone, however long that takes: the chats' service holds
the chat's creation until it is saved or given up.

The list of kept copies is beside the chats' records, one file for each. A kept copy
is no longer the chat's: the chat has no folder of its own, and `OwnCopies` asks
nobody about it again. It only looks whether the folder is still there. What each
step leaves behind when Nessa stops is in
[the state page](../../../docs/state/services/gateway/own-copies.md).

Tools that fetch what they build on as clones, such as Swift packages, leave
repositories in the copy, so those copies are kept as well. That costs disk space, and
is chosen over running Git in a folder an agent made, which could start a program the
agent named there.

[The list of worktrees](worktree-list.md) shows the kept copies. A thread that came
home from another machine leaves its folder in the same cases, but only its audit
says where.

Making, taking back, keeping and forgetting a copy each write one audit event with the
branch and folder before and after, the cause and who asked. A chat still being
deleted keeps its copy until the deletion has ended. A gateway that keeps
no copies of its own (a hosted one, or on Windows) answers
`environment_not_configured`.

Each look reads one record and one chat for each copy, O(copies).

## Verification

- CHATBASE-001 to 005, 008 and 009: `crates/nessa-away/tests/away/own_copies.rs`.
- CHATBASE-001, 006 and 007: `crates/nessa-conversation/tests/conversation/chat_bases.rs`.
- CHATBASE-010: `crates/nessa-away/tests/away/by_itself.rs` with real Git, and
  `crates/nessa-conversation/tests/conversation/chat_bases.rs` for the receipt, a chat in
  no project and a gateway without copies.
- CHATBASE-006 for threads: `crates/nessa-conversation/tests/conversation/parent_stop/placement.rs`.
- CHATBASE-006 through the whole server, with the refusals:
  `verification/eval/turns/stories/chatbase-a-chat-in-its-own-copy.ts`.
- CHATBASE-008 through the whole server, with a restart:
  `verification/eval/turns/stories/chatbase-a-deleted-chats-work.ts`.
