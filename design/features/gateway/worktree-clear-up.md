# Feature: Old worktrees are cleared up

## User intent

Saurav, 2026-12-30: "we should be the ones managing and doing all the stuff as needed
properly." The next day, to an offer to build conflicts, then database copies, then the
clearing up of old worktrees: "Yes let's do the conflicts first". People who use worktrees
elsewhere complain most about old copies that pile up on the disk, or that go with work inside.

A worktree whose chat was deleted while it had work [stays](worktree-list.md), and a person can
remove it. This feature removes it by itself after a while. It can be brought back the same way.
Issue: [#3440](https://github.com/nessalabs/nessa-agent/issues/3440).

## Requirements

- **WTCLEAR-001**: Nessa removes a kept worktree by itself when it was kept, and changed last, at least a week ago. A change is one to any file in its folder, also one Git ignores, but not to the `.git` file that Git itself writes. It is removed like a person removes one: what Git would take is saved first and can come back, files Git ignores and copies of databases are not. One that a chat uses never goes this way. Neither does one with a folder in it that another chat or project was given. This and the last change are looked at once more after the save, right before it goes, and the folder goes back when something is new.
  Model rules: gateway-old-worktrees#NothingLost, gateway-old-worktrees#OnlyWhatIsOld, gateway-old-worktrees#NotUnderAChat, gateway-old-worktrees#NotWhileItChanges
  Required scenarios: a-week-without-a-change, a-change-starts-the-week-again, one-a-chat-uses-stays, one-another-chat-was-given-stays, a-change-while-it-is-saved, a-folder-is-lent-until-it-is-taken-back
- **WTCLEAR-002**: The week starts when Nessa first sees the worktree as kept, also for one from before this feature, and again when a person brings one back or the clock was set back.
  Model rules: gateway-old-worktrees#OnlyWhatIsOld, gateway-old-worktrees#NeverStuck
  Required scenarios: one-that-came-back-has-a-new-week, a-clock-that-went-back
- **WTCLEAR-003**: One that can't be saved whole stays and is tried again a week later. Each try is written down with why it failed. So is each removal, with Nessa as who did it.
  Model rules: gateway-old-worktrees#OnlyWhatCanBeSavedGoes, gateway-old-worktrees#TriedOnceAWeek
  Required scenarios: what-can-not-be-saved-is-tried-again-later
- **WTCLEAR-004**: It is on until someone who manages the gateway's machines turns it off. The choice is the gateway's and is kept when it starts again. Each change is written down with who made it before it is made. While the choice can't be read, nothing is removed.
  Model rules: gateway-old-worktrees#OnlyWhenOn
  Required scenarios: on-until-turned-off, a-choice-that-can-not-be-read, both-choices-over-the-gateway
- **WTCLEAR-005**: Settings, Chat has the choice as a switch for each environment, in Advanced mode only. The list of worktrees says after which day a kept one goes, unless it can't be saved or this is turned off.
  Required scenarios: the-switch, the-day-it-goes, in-the-window

## Plan

`OwnCopies` looks at each kept worktree already, every 30 seconds. The kept record gets one time,
since when the week counts. When a week is over, `own_copies/clear_up.rs` asks the
choice, asks whether the folder was given to another chat, looks for the newest change in it, and either counts on from that change or removes
the worktree with the code behind Remove. It removes one worktree for each look, so other
chats don't wait behind a long row of them.

`GatewayChoice` owns a choice that is on until someone turns it off. Sharing disk space and this
are two of them.

The states are in [Clearing up worktrees that no chat has](../../../docs/state/services/gateway/old-worktrees.md).

Each look costs O(kept) small records. Once a week it costs O(files + folders given).

## Limits

- Files Git ignores go with the worktree and are not saved, the same as when a chat without work is
  deleted. A change to one keeps the worktree for another week. One written in the moment between the
  second look and the removal is lost.
- A change in a worktree's copy of a Postgres database is not seen, since it isn't in the folder.
  The copy goes with the worktree, and coming back makes a new one from the project's.
- A file dated in the future, or one that changes every week, keeps a worktree for as long as it does.
- A clock that jumps ahead by a week makes quiet worktrees go early, one each look. They can come back.
- Worktrees of chats that still exist stay, however old the chat is.
- Nobody can make a project from a kept worktree, since Nessa refuses its own folders for that. An
  agent that has its folder open for a week without changing or being given it isn't seen.
- What was saved stays in the project's repository until it is brought back. It costs what changed.
- A commit made by hand without a change to a file doesn't start the week again. It is saved.

## Verification

- WTCLEAR-001 to 004: `crates/nessa-away/tests/away/clear_up.rs`, with real Git.
- WTCLEAR-005: `src/desktop/settings/model/worktree-list.test.ts` and
  `src/desktop/settings/ui/worktree-settings-rows.test.tsx`.
- WTCLEAR-005 through the whole app: `verification/eval/desktop/stories/old-worktree-goes.ts`.
- The model: `docs/state/tla/services/gateway/OldWorktrees.tla`.
