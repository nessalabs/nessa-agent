# Feature: Let a chat's agent combine its work

## User intent

Saurav, 2026-12-31, on conflicts that are solved without the person: "Yes let's do the
conflicts first". Two chats that work side by side often change the same lines. The person
presses "Merge into main" once. The chat's agent combines both versions, and the project
changes only when that worked.

Sources: [issue 3421](https://github.com/nessalabs/nessa-agent/issues/3421),
[add a chat's work to its project](chat-work.md), and
[the state page](../../../docs/state/services/gateway/chat-work-combine.md).

## Observations and assumptions

Tried with Git 2.43:

- `git merge-tree` writes a tree also when it can't combine two sides. A text file that both
  changed holds both versions, with marks that carry the names it was given. Nessa gives it
  the full ids of the two commits, so a mark can't be mistaken for the project's own text.
- Four kinds get no marks: a file that one side deleted, one that isn't text, one that is a
  link or another repository, and one whose place a folder took. Git keeps one version, and
  nothing in the file says that there was another.
- A commit with that tree and both sides as parents makes the next merge a clean one.

Some agents may not write to Git's own files, so nothing here asks an agent to use Git.
A turn that ended well says that the agent was done, not that it was right.

## Requirements

- **COMBINE-001**: When adding finds that the chat and its target changed the same thing, Nessa brings the target into the chat's own branch as one commit, and the chat's folder holds both versions. The target and the project's folder stay as they were. A file Git ignores that is in the way in the chat's folder stops it, with nothing changed.
  Required scenarios: both-versions-are-in-the-folder, the-target-stays, an-ignored-file-in-the-way, each-step-is-written-down
- **COMBINE-002**: The chat the person pressed in gets one message for each press that needs one. It names the files with marks, and apart from them those without, with the two commits to compare. When the message can't be sent, the answer is that it conflicts, and the next press asks again.
  Required scenarios: one-message-for-a-press, names-files-without-marks, not-sent-then-asked-again
  Model rules: gateway-chat-work-combine#OneAskForAPress
- **COMBINE-003**: Work isn't added while a mark is left anywhere in it, or before a turn that was asked to combine it has ended well. That also holds when the agent writes the commit again, and whatever the person's Git settings are. When the agent threw the combination away and left no mark, the next press starts over. Adding it then asks again, and brings nothing new in.
  Required scenarios: marks-never-land, a-turn-that-failed-is-asked-again, a-mark-in-a-renamed-file, a-commit-that-was-written-again, a-combination-that-was-thrown-away, settings-of-the-person
  Model rules: gateway-chat-work-combine#MarksStayOut, gateway-chat-work-combine#AlwaysAWayOn
- **COMBINE-004**: Nessa adds the work by itself, for the person who pressed, when the turn it asked for ended well, no person wrote since the press to a chat that shares the folder, no mark or line between two versions is left, each of the files had marks, and the target has no new clash. It tries once. In every other case the person presses. That Nessa was closed meanwhile changes nothing: it looks when the chat's work is read.
  Required scenarios: added-by-itself, a-later-message-waits-for-the-person, a-later-message-that-waited-for-the-press, an-event-is-no-message-from-a-person, a-file-without-marks-waits-for-the-person, a-new-clash-waits-for-the-person, looked-at-when-read, tried-once, a-divider-that-was-left, marks-of-another-width
  Model rules: gateway-chat-work-combine#OpenFilesAreRead, gateway-chat-work-combine#OnlyTheAskedTurnAdds, gateway-chat-work-combine#NothingIsLeftOut, gateway-chat-work-combine#NoWaitForNothing
- **COMBINE-005**: Combined work is added and undone like other work: an add brings all of it, and an undo takes that add back and nothing else, also when an earlier add was undone before the two were combined.
  Required scenarios: undo-takes-the-combined-work-back, combined-after-an-undo
- **COMBINE-006**: `sessions.getWork` says while the asked turn isn't over that the work is being combined, and names the files that are still open afterwards. `sessions.addWork` answers `combining` when it asked the agent.
  Required scenarios: says-that-it-combines, names-what-is-open
- **COMBINE-007** [eval]: In the window, one press on work that changes the same lines as the project ends with the combined work in the project, and Undo takes it back.
  Required scenarios: one-press-in-the-window, still-open-then-again

## Decisions

- **A commit, not an unfinished merge.** An unfinished merge needs the agent to use Git to
  end it, and every other part of Nessa that looks at the folder would have to know it. A
  commit is what a save already is: a moment of the chat's branch.
- **The gateway asks and adds, not the window.** The person can go to another chat or close
  the window meanwhile.
- **Any message from the person counts, also one that is taken into the turn that runs.** What
  it says may be "don't add it yet". Answering a question the asked turn has in its own card
  doesn't count: the answer is part of that turn. Neither does what Nessa sends by itself, such
  as going on after a usage limit.
- **A `=======` line may be the project's own text.** When there are more of them, as wide as
  the marks are, than both sides had, Nessa doesn't add the work by itself. A press still adds it.
- **One turn, not "whenever it is quiet".** After a later message nobody knows whether the
  person still wants it added.
- **When bringing undone work back clashes with what others did since, it stays as it was:**
  adding names the files. Both the undone work and the clash would need marks in the same
  places.

## Who owns what

| Fact | Owner |
|---|---|
| Which commit brought the target in, which files, and which turn was asked | The copy's record in `nessa-away` |
| Whether marks are left | Git, read each time |
| How the turn ended, and whether it is the last one | The chat's own history |
| Whether the person has to press | The copy's record in `nessa-away` |
| Whether to add by itself | `crates/nessa-conversation/src/application/service/creating/combining.rs` |

## Verification

- `docs/state/tla/services/gateway/ChatWorkCombine.tla`
- `scripts/state-docs/probes/chat-work-combine.mjs`
- `crates/nessa-away/tests/away/chat_work_combine.rs`
- `crates/nessa-conversation/tests/conversation/parent_stop/combining.rs`
- `verification/eval/desktop/stories/chat-work-combined.ts`
- `verification/eval/desktop/stories/chat-work-still-open.ts`
