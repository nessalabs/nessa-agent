# Feature: What each turn changed

## User intent

Saurav, 2027-01-01: "we don't keep track of what that turn changed in terms of files or
things in the workspace", "we should be able to edit or revert those specific changes for
that turn, and that should only be allowed for the latest turn", and "we should be
allowed to go back to a state of the x turn in a chat".

Sources: [issue 3546](https://github.com/nessalabs/nessa-agent/issues/3546),
[keeping a turn](../../../docs/state/services/gateway/turn-snapshots.md), and
[the plan for undo and going back](../../../docs/state/services/gateway/turn-undo.md).

This file holds what is built: keeping and showing a turn's changes. Undo, parts of a
file and going back each add their rules here when they are built.

## Observations and assumptions

- A turn is the message a person or an app sent, with everything steered into it and
  every time it was resumed.
- Git lists the files of a folder, without those it ignores, and keeps a copy of them
  that no branch shows. `git log`, `git status` and a push leave it out. `git log --all`
  and a push of everything (`--mirror`) include it.
- A repository inside the chat's repository has its own history. What changes in it is not
  part of the turn.
- An edit somebody makes, during the turn, in a file the agent also changed can't be told
  from the agent's.
- The files are kept byte for byte. Git's filters are not run: they are programs, and a
  repository's own settings name them.
- An agent reports the files it edits with its own tools. What a command it ran changed
  is not reported.
- In a folder only one turn worked in, and that is the chat's own copy, all that changed
  is the turn's. In any other folder a person or another chat can have changed it.
- A person's edit in the instant between the end of a turn and the look at the files
  counts as the turn's.
- A file whose name is not UTF-8, or has a `\` in it, can't be told. A turn in which one
  changed says that not everything was kept.
- A turn is written down in Git as soon as its folder is known, before its files are looked
  at. When finding the folder takes longer than the two seconds the agent waits, and Nessa
  stops right then, nothing tells another chat in the same copy that it had company.
- When the folder can be read neither at the start nor at the end of a turn, the turn can't
  be told as not kept either.
- What runs on after the turn has ended, such as a program it left running, is not the
  turn's.

## Requirements

- **TURNKEEP-001**: The files of the chat's repository are kept right before a turn starts and right after it ends, and the turn's changes are the difference. A message steered into the turn, and a turn resumed after Nessa stopped, belong to the same turn. Files Git ignores are not kept.
  Required scenarios: before-and-after, a-resumed-turn-is-one-turn, a-turn-that-changed-nothing, ignored-files-stay-out, a-storm-of-edits-is-told-exactly, a-new-file-beside-ignored-ones-is-told, a-tracked-file-leaves-an-ignored-folder, a-file-that-becomes-a-folder-has-new-files, a-tracked-file-ignored-by-the-computer-is-told, kept-through-the-gateway, a-turn-goes-on-after-a-kill, a-late-end-does-not-close-the-turn-that-went-on, a-stopped-turn-keeps-what-it-wrote, many-turns-in-a-row
  Model rules: gateway-turn-snapshots#StartHasNothingOfTheTurn, gateway-turn-snapshots#EndHasAllOfTheTurn, gateway-turn-snapshots#EndHasNothingLater
- **TURNKEEP-002**: The agent waits at most two seconds for the files to be kept, and stopping the turn does not wait. A turn that was not kept is told as not kept, never as one that changed nothing. A turn that is still being kept is told as that. In a folder that is in no repository nothing is kept and nothing is told.
  Required scenarios: a-slow-folder-does-not-hold-the-turn, a-late-start-is-dropped, a-start-without-an-end, no-repository-no-turns, stop-does-not-wait, a-folder-found-late-is-told-as-not-kept, a-resumed-turn-that-did-not-end-is-not-kept, a-turn-whose-going-on-was-not-written-is-not-kept, a-folder-that-could-not-be-read-is-told-as-not-kept, a-neighbour-whose-folder-can-not-be-read-holds-nobody-up
  Model rules: gateway-turn-snapshots#MissingIsNotEmpty
- **TURNKEEP-003**: Keeping changes nothing a person or the agent can see: not the files, not what is staged, not a branch, not the stash. Files over 20 MiB are left out, and a turn in which one changed says that not everything was kept. A file that was there before the turn, and was ignored or left out then, is never told as new. A file that is still there is never told as gone. Nothing the repository has set up is run or obeyed: no hook, no filter, no attribute.
  Required scenarios: nothing-else-moves, bytes-stay-as-they-are, a-large-file-is-left-out, a-large-file-nobody-touched-hides-nothing, a-file-that-was-there-before-is-never-told-as-new, a-storm-of-ignoring-tells-nothing-untrue, the-agent-uses-git-itself, the-repositorys-programs-do-not-run, line-endings-are-told-whatever-the-repository-says, a-file-that-is-still-there-is-never-told-as-gone, a-repository-inside-that-stops-being-one-is-not-new, a-look-does-not-depend-on-the-looks-before, a-shared-repository-stays-shared, what-a-killed-look-left-is-cleared, two-gateways-look-at-one-repository, an-absorbed-repository-is-not-new
- **TURNKEEP-004**: In a folder others can work in, the turn's changes are only the files its agent reported. The other files that changed meanwhile are told apart, with the chat whose turn changed them when the asker may see that chat, and otherwise without a name.
  Required scenarios: unreported-files-are-apart, the-other-chat-is-named, two-turns-at-once-in-one-copy, a-name-only-its-owner-sees, a-turn-in-an-unknown-place-may-share-the-copy, a-turn-resumed-after-a-stop-remembers-who-was-beside-it, a-storm-of-two-chats-keeps-them-apart, a-folder-reported-as-gone-covers-its-files, a-turn-that-never-ended-may-still-have-been-there, a-slow-start-is-written-before-the-agent-runs, a-turn-whose-folder-was-never-read-may-share-the-copy, two-chats-at-once-through-the-gateway
  Model rules: gateway-turn-sharing#NothingOfOthers, gateway-turn-sharing#AloneIsAlone
- **TURNKEEP-005**: A chat's turns are listed with their counts, and one turn's changes and both sides of its files can be read later, whatever became of the files since. Only the chat's owner reads them.
  Required scenarios: turns-are-listed, a-list-says-that-a-turn-is-still-being-kept, a-turn-reads-the-same-later, only-the-owner-reads
- **TURNKEEP-006**: The 200 latest turns of a chat are kept, and the ones told as not kept count too. Deleting the chat removes them. When Git refuses that, it is logged and the chat is still deleted.
  Required scenarios: old-turns-go, turns-that-were-not-kept-go-too, turns-the-next-one-overtook-go-too, a-chat-deleted-while-its-folder-is-looked-for-leaves-nothing, deleting-removes-them, deleting-through-the-gateway

## Plan

`InvocationHook` gains a step the engine waits for before it hands the turn to the agent.
`nessa-conversation` uses it, and the hook that follows a turn, to tell `TurnChanges` in
`nessa-changes` where a turn starts and ends. `TurnChanges` owns the order of looks in one
folder and the two seconds. Git is reached only through the `TurnKeeper` port, which
`nessa-changes-git` carries out.

Git is the only record. Each turn is one ref, `refs/nessa/turns/<chat>/<turn>`: first a
mark that says the turn is not kept, written before the look, then a commit of the files before, then a commit of the turn's files whose parent is that one.
When others changed files too, a second parent has the folder as it was at the end.

`changes.listTurns` lists the turns. `changes.list` takes a turn, and answers it as it
answers the whole change, so the window shows it with the view it has.

A look tells only what is in the folder. Nessa's own index file makes it fast, and a look
without it tells the same.

Each look reads the state of every file in the repository once, `O(files)`, and the
content only of files that changed since the last look. The first look in a folder reads
them all.

### In this pull request, and later

| Now | Later |
| --- | --- |
| Keep and show what a turn changed | Undo and redo the latest turn |
| Both models | Undo or edit one file or part |
| The card's count and the turn picker | Go back, bring back, open later turns as a chat |
| | Folders without Git, artifacts, databases |

## Verification

- `docs/state/tla/services/gateway/TurnSnapshots.tla`, `TurnSharing.tla`, `TurnUndo.tla`
- `scripts/state-docs/probes/turn-changes.mjs`
- `crates/nessa-changes/tests/application/turns.rs`
- `crates/nessa-changes-git/tests/turns.rs`
- `crates/nessa-conversation/tests/conversation/kept_turns.rs`
- `crates/nessa-gateway-sessions/tests/changes.rs`
- `crates/nessa-agent-engine/tests/application/agent_execution/hooks.rs`
- `crates/nessa-changes-git/tests/turns/storm.rs`: random edits, Git commands, ignore rules
  and two chats at once, held against the real files
- `crates/nessa-changes-git/tests/turns/hostile.rs`: repositories with hooks, filters,
  attributes and nested repositories, and folders that change shape
- `verification/eval/turns/stories/turn-changes-*.ts`
