# A thread on another machine

## User intent

Saurav, 2026-12-24: "Let an agent choose where a subagent runs: here or on a new
machine", "Give each machine a lifetime: stop when idle, delete when done, and a
maximum number", "Move the project's files there and back", and "a main agent
should be able to launch threads in another machine, basically that's the
primitive we are chasing".

A thread has a place. The agent that makes it names the place, and nothing else
about the thread changes: it gets messages, reports back, is stopped and is
closed as any other thread.

## The pieces

| Piece | What it does alone |
|---|---|
| A place | Says which machine a thread's turns run on: here, a machine of its own, or a machine Nessa already has |
| Files that travel with a turn | A copy of the project goes to the machine before a turn and comes back after it, on a branch of its own |
| A machine's lifetime | A machine made for a thread is stopped when idle, deleted when the thread is done, and counted against a maximum |
| A turn on another gateway | The turn is sent to the machine's own gateway, followed, and written into the thread here |

The last one keeps to [ADR 1417](../../../docs/adr/todo/1417-gateways-everywhere.md):
a gateway runs only its own agents. This gateway never starts an agent on the
other machine. It is a client of the gateway there, as the desktop is.

## Requirements

- **AWAY-001** [model]: Nessa never has more machines made for threads than `subagents.maxMachines` says. A stopped machine counts, since it costs money too. `create_thread` is refused before anything is made.
  Model rules: gateway-away-thread#NeverMoreThanAllowed
- **AWAY-002** [model]: A machine is in the thread's saved record before the cloud is asked for it, and until the cloud no longer has it.
  Model rules: gateway-away-thread#NothingRunsUnseen
- **AWAY-003** [model]: Nessa deletes a thread's machine only when the thread is done and its files are home. When a person deletes the machine, the thread goes on with the files as they last were here.
  Model rules: gateway-away-thread#WorkIsNeverDeleted, gateway-away-thread#DoneMachineGoes
- **AWAY-004** [model]: The agent there works only on the newest files, and a turn that says that its files are home says the truth.
  Model rules: gateway-away-thread#WorksOnTheLatest, gateway-away-thread#HomeIsTrue
- **AWAY-005** [model]: A machine isn't stopped while a turn runs on it or while its files aren't home.
  Model rules: gateway-away-thread#NeverStoppedAtWork
- **AWAY-006** [provable]: From every state, the next step is one the rules above allow: files leave only during a turn, come home whenever no turn runs, and only then may the machine rest or go. A machine that wasn't made for the thread is never stopped or deleted by it.
  Proof: `proof_away_006`
- **AWAY-007**: `create_thread` takes `where`: `here`, `new`, or a machine's id. Left out is `here`. A name Nessa doesn't know is refused, and the refusal lists the machines there are. So is a project that isn't a git repository, and `new` without a connected cloud. Nothing was made then.
  Required scenarios: an-unknown-place-names-the-known-ones, a-folder-without-git-is-refused, no-cloud-is-refused, past-the-maximum-is-refused
- **AWAY-008**: Whether a thread may start elsewhere is Cedar's decision. It needs `auto` or `full` access, since nobody sits at the other machine to answer, and never more than the calling chat has. An installed app's chat may not.
  Required scenarios: ask-access-stays-here, an-app-stays-here
- **AWAY-009**: The thread starts from the project as it is: the commit checked out, what isn't committed and new files that git doesn't ignore. The project's own folder, branch and staged changes stay as they are. Files named like secrets stay here.
  Required scenarios: starts-from-the-project-as-it-is, the-project-is-not-touched, secrets-stay
- **AWAY-010**: A turn's text, thoughts, steps and outcome arrive in the thread here, each once and in order. Stop stops the turn there.
  Required scenarios: a-turn-arrives-once, stop-reaches-the-other-machine, a-failure-there-is-told
- **AWAY-011**: A review or a question that still comes up there is declined there, and the thread says what was declined.
  Required scenarios: a-review-is-declined-and-said
- **AWAY-012**: When the files can't come home at the end of a turn, the turn says so and Nessa tries again until they are.
  Required scenarios: files-that-stay-are-told-and-come-later
- **AWAY-013**: After a restart Nessa goes on from the saved record: a turn that still runs there is stopped, its files come home, and the machine gets its rest.
  Required scenarios: a-restart-brings-the-files-home
- **AWAY-014**: Every change of a thread's machine or files is recorded with what it was, what it is, why, and who began it, also when it fails.
  Required scenarios: each-step-is-recorded, a-failed-step-is-recorded
- **AWAY-015**: A main agent starts a thread on a new machine, gets its report, finds its work on the thread's branch, and closing the thread leaves no machine behind.
  Required scenarios: a-thread-on-a-new-machine

## How long a machine stays

| When | What happens |
|---|---|
| A turn starts | The machine is made or woken |
| No turn for 5 minutes, files home | It is stopped. Its disk stays, so the next turn goes on in the same session |
| The thread is closed or deleted, files home | It is deleted |
| No turn for a day, files home | It is deleted, as agents forget to close threads |
| A new message after that | A new machine is made. The files are the thread's own; the agent starts a new session |

`subagents.maxMachines` is 4 unless the person sets another number. 0 lets no
agent make a machine.

A machine that a person made is used as it is. Its own idle rule puts it to
sleep, and only the person deletes it.

## Where the files are

Each thread has a git worktree of the project, in Nessa's own folder, on the
branch `nessa/<the thread's first eight characters>`. `create_thread` answers the
branch and the folder. The branch is in the project's repository, so the main
agent merges it as any other branch. The SDK's folder move carries the worktree
there and back, sends only what changed, and leaves build output on each machine.
What it promises is in
[its own page](https://github.com/nessalabs/workspace-sdk/blob/main/docs/state/folder-move.md).

Files come home after every turn, not when somebody asks. So a report never
speaks of work that isn't here, and a machine at rest holds nothing.

## Who owns what

| Fact | Owner |
|---|---|
| Where a thread runs, where its files are, and whether its machine is held | the thread's away record, one file per thread |
| What happens next | `nessa-away-core` |
| Which of the two folders may be worked in | the folder move's own ledger |
| Whether a machine exists and runs | `CloudBoxes` |
| The turn there, its session and its history | the gateway on that machine |
| The thread, its messages and its reports | this gateway's conversation, as ever |
| Whether a thread is closed | the conversation's metadata |

## Plan

- [x] `model` The thread, its files and its machine as states, checked with controls.
- [x] `core` The next step from every state, in `nessa-away-core`, proven with Kani.
- [ ] `files` The worktree, the move there and back, and `nessa --serve-folder`.
- [ ] `machines` A box made for a thread: the maximum, the rest, the end.
- [ ] `turns` The turn on the other gateway, as a provider of the agent port.
- [ ] `place` `where` in `create_thread`, Cedar, the setting and the words.
- [ ] `story` The evaluation story with the stand-in cloud.

One step for one thread is O(1), and a look at all of them is O(threads with a
place elsewhere). A turn is read every second; a read costs O(what is new).

## Left out

- Making a machine from a template or a copy of another one. A place is a word
  in one enum, so it can be added there.
- Answering a review of the other machine from here.
- Images and files attached to a message for a thread elsewhere: they are refused.
- Signing the agent on a new machine in. The turn there fails with the agent's
  own words until someone does. How a sign-in gets to a machine is Saurav's decision.
- A run on a real cloud. It costs money and is Saurav's decision.

## Verification

- `spec_away_<number>_<scenario>` in `nessa-away` and `nessa-conversation-stores`, and the proof in `nessa-away-core`.
- Evaluation story `away-thread` with the stand-in cloud.
- State and model: [a thread on another machine](../../../docs/state/services/gateway/away-thread.md),
  with controls in `scripts/state-docs/probes/away-thread.mjs`.
