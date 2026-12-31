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
- **AWAY-003** [model]: Nessa deletes a thread's machine only when the thread is done and its files are home. When a person deletes the machine, also one of their own, the thread's files are as they last were here, and it holds on to nothing there. A record that can't be read hides no other thread's machine, and counts as a machine until a person looks at it.
  Model rules: gateway-away-thread#WorkIsNeverDeleted, gateway-away-thread#DoneMachineGoes
  Required scenarios: a-closed-thread-leaves-no-machine-and-a-new-message-takes-a-new-one, a-forgotten-machine-goes, a-machine-a-person-deleted-leaves-the-files-as-they-were-here, a-persons-own-machine-they-deleted-holds-no-files, an-unreadable-record-hides-no-other-and-counts-as-a-machine, a-thread-elsewhere-can-be-closed-and-opened-again
- **AWAY-004** [model]: The agent there works only on the newest files, and a turn that says that its files are home says the truth.
  Model rules: gateway-away-thread#WorksOnTheLatest, gateway-away-thread#HomeIsTrue
- **AWAY-005** [model]: A machine isn't stopped while a turn runs on it. While its files can't come home, it rests between the tries: after three that fail, the next one waits as long as an idle machine gets, then twice as long each time, up to six hours. An idle machine that was never ready can't be stopped, so it is deleted.
  Model rules: gateway-away-thread#NeverStoppedAtWork
  Required scenarios: an-idle-machine-is-stopped-once-and-the-next-turn-wakes-it, a-machine-rests-between-tries-that-fail, an-idle-machine-that-was-never-ready-is-deleted
- **AWAY-006** [provable]: From every state, the next step is one the rules above allow: files leave only during a turn, come home whenever no turn runs, and only then may the machine go. It rests when it is idle or waits for the next try. A machine that wasn't made for the thread is never stopped or deleted by it. A machine made for a thread is no person's: it is never handed out as the account's own box, and no project lives on it.
  Required scenarios: a-machine-a-person-made-is-never-stopped-or-deleted
  Proof: `proof_away_006`
- **AWAY-007**: `create_thread` takes `where`: `here`, `new`, or a machine's id. Left out is `here`. A name Nessa doesn't know is refused, and the refusal lists the machines there are. So is a project that isn't a git repository (one around its folder counts only as far up as `GIT_CEILING_DIRECTORIES` lets git look), and `new` without a connected cloud. Nothing was made then. A place that was only half made is made again. A folder or a branch that has the thread's name already is refused and left alone.
  Required scenarios: an-unknown-place-names-the-known-ones, a-folder-without-git-is-refused, a-project-around-the-folder-is-not-looked-for-past-the-ceiling, no-cloud-is-refused, past-the-maximum-is-refused, a-place-left-half-made-is-made-again, a-branch-of-that-name-is-left-alone
- **AWAY-008**: Whether a thread may start elsewhere is Cedar's decision. It needs `auto` or `full` access, since nobody sits at the other machine to answer, and never more than the calling chat has. An installed app's chat may not.
  Required scenarios: only-a-chat-that-may-act-alone-starts-a-thread-elsewhere
- **AWAY-009**: The thread starts from the project as it is: the commit checked out, what isn't committed and new files that git doesn't ignore. The project's own folder, branch and staged changes stay as they are. Files that hold secrets by their name, such as `.env`, travel too, also where git ignores them: the other machine is the person's own, and the project can't be built without them. Which ones is the SDK's list (`moving::ignored_secrets` for the new folder, `Secrets::Travel` for the trip). `.workspaceignore` keeps one here. One that git ignores in the project but wouldn't in the new folder, such as by a rule in this computer's own git settings, stays too, because the agent could commit it. A file attached to a message is put into the thread's folder first, so it travels with the rest. Pictures are refused.
  Required scenarios: a-turn-works-on-the-project-as-it-is-and-brings-its-work-home, attached-files-are-named-as-the-other-machine-sees-them
- **AWAY-010**: A turn's text, thoughts, steps and outcome arrive in the thread here, each once and in order. What Nessa adds after them is text, so the reply stays the last thing that the turn says. Stop stops the turn there. The model and the access that the chat has now are the ones used there: the access is set before the message is sent, and one whose change was cut off is set again. A session there that was refused or is gone is made anew, and the agent is told that it starts over. The gateway there owns trying a turn again. A turn it will send again, after a failure or a restart there, hasn't ended: Nessa follows the next try as the same turn, says so, and takes the files home and tells the outcome only after the last one. Stop, and a restart here, end whichever try runs or waits there. A turn that failed there for good isn't sent again from here.
  Required scenarios: a-turn-arrives-once, stop-reaches-the-other-machine, a-failure-there-is-told, a-turn-that-is-sent-again-there-is-still-the-same-turn, stop-ends-the-try-that-runs-there, only-the-gateway-there-sends-its-failed-turn-again, a-changed-mode-or-model-is-passed-on, wider-access-there-never-outlives-a-refused-change, a-session-that-was-refused-or-is-gone-is-made-anew
- **AWAY-011**: A review or a question that still comes up there is declined there, and the thread says what was declined.
  Required scenarios: a-review-is-declined-and-said
- **AWAY-012**: When the files can't come home at the end of a turn, the turn keeps its own outcome and says so, and Nessa tries again until they are. After Stop nothing more is written into the turn, so the next message says it. When the machine goes before the files are home, that turn or else the next one says that the work there is lost. Everything that a turn has to say about its files waits in the thread's record until a turn says it, also what happened while no turn ran. A secret that was made or changed there comes into the thread's folder like every other file, never into the project's own. A file that is gone from the folder here after a turn, such as one that git ignores and whose folder was renamed there, is kept beside the folder in `<thread>-kept`, and the turn says so. What a move that was given up had put aside here is kept there too, and never deleted. When something there can't travel, the next message goes on where the files are, so the agent there can put it right; such a message takes no attached files. When the folder there has something in the way of the files, the turn takes a new folder there. What somebody changed in the thread's folder here meanwhile is never written over: the turn names the file, and the work comes home once it is moved away. When the thread is deleted, its folder goes only if everything in it that git doesn't ignore is committed and on a branch or tag.
  Required scenarios: files-that-stay-are-told-and-come-later, a-change-made-here-meanwhile-is-never-written-over, a-secret-made-there-comes-home-but-not-into-the-project, an-ended-turn-keeps-its-end-when-the-cloud-is-silent, a-file-left-in-the-folder-there-later-stops-no-turn, files-that-cannot-travel-are-worked-on-where-they-are, a-file-of-this-machine-outlives-its-folder, what-a-given-up-move-kept-is-never-deleted, a-folder-there-that-is-in-the-way-is-left-for-a-new-one, a-turn-whose-machine-goes-before-its-files-are-home-says-so, every-notice-waits-until-a-turn-says-it, work-that-came-home-before-its-machine-went-is-not-called-lost, what-waits-to-be-said-stays-short-and-is-said-once, many-files-left-there-are-told-in-short, commits-on-no-branch-keep-their-folder
- **AWAY-013**: After a restart Nessa goes on from the saved record: a turn that still runs there is stopped, its files come home, and the machine gets its rest.
  Required scenarios: a-restart-brings-the-files-home, a-restart-stops-the-try-that-runs-there, only-the-gateways-own-answer-says-that-a-session-is-gone
- **AWAY-014**: Every change of a thread's machine or files is recorded with what it was, what it is, why, and who began it, also when it fails.
  Required scenarios: each-step-is-recorded, a-failed-step-is-recorded
- **AWAY-015**: A main agent starts a thread on a new machine, gets its report, finds its work on the thread's branch, and closing the thread leaves no machine behind.
  Required scenarios: a-thread-on-a-new-machine
- **AWAY-016** [model]: A place is made before its thread. When the thread is refused right after, the place is taken back at once. One that no thread came to is taken back after two minutes. The record says that it goes before anything is deleted, and it stops counting against the maximum then. What is left of it is cleared later if it can't be now. A thread that still comes to a place that is gone is refused and never runs on this computer.
  Model rules: gateway-away-place#NeverHere, gateway-away-place#OnlyWholePlaces, gateway-away-place#UnusedPlaceGoes
  Required scenarios: a-thread-that-is-refused-gives-its-place-back, one-too-many-gets-no-place, a-place-whose-thread-was-refused-is-taken-back, a-place-that-no-thread-came-to-is-taken-back-and-refuses-one-that-comes-late, a-place-that-cannot-be-cleared-leaves-room-for-others
  Proof: `proof_away_016`
- **AWAY-017**: On a machine made for a thread, Nessa offers the agent nothing that goes on after its turn: no commands in the background and no threads of its own. The files go home when the turn ends and the machine rests, so nobody would hear the result. The agent runs the command in its turn instead. Following the session until all of that is done was the other way. It would hold the thread's turn open for up to an hour, and Stop has no way to end a command there.
  Required scenarios: a-threads-own-machine-offers-nothing-that-goes-on-after-a-turn

## How long a machine stays

| When | What happens |
|---|---|
| A turn starts | The machine is made or woken |
| No turn for 5 minutes, files home | It is stopped. Its disk stays, so the next turn goes on in the same session |
| The files can't come home, three tries long | It is stopped between tries. Its disk keeps the files |
| The thread is closed or deleted, files home | It is deleted |
| No turn for a day, files home | It is deleted, as agents forget to close threads |
| A new message after that | A new machine is made. The files are the thread's own; the agent starts a new session |

`subagents.maxMachines` is 4 unless the person sets another number. 0 lets no
agent make a machine. `subagents.machineIdleSeconds` is 300 unless they set
another number.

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
| Whether its place is being made, ready, going or gone | the same record |
| What a turn still has to say about the files | the same record |
| What happens next | `nessa-away-core` |
| Which of the two folders may be worked in | the folder move's own ledger |
| Whether a machine exists and runs | `CloudBoxes` |
| The turn there, its session and its history | the gateway on that machine |
| The thread, its messages and its reports | this gateway's conversation, as ever |
| Whether a thread is closed | the conversation's metadata |

## Plan

- [x] `model` The thread, its files and its machine as states, checked with controls.
- [x] `core` The next step from every state, in `nessa-away-core`, proven with Kani.
- [x] `files` The worktree, the move there and back, and `nessa serve-folder`.
- [x] `machines` A box made for a thread: the maximum, the rest, the end.
- [x] `turns` The turn on the other gateway, as a provider of the agent port.
- [x] `place` `where` in `create_thread`, Cedar, the setting and the words.
- [x] `story` The evaluation story with the stand-in cloud.

One step for one thread is O(1), and a look at all of them is O(threads with a
place elsewhere). A turn is read every second; a read costs O(what is new).

## Left out

- Making a machine from a template or a copy of another one. A place is a word
  in one enum, so it can be added there.
- Answering a review of the other machine from here.
- Pictures in a message for a thread elsewhere, and changing its effort while its
  session is open there.
- A gateway that serves an organization: it offers no other machines.
- On a machine that a person made, Nessa's own tools stay as they are. What an agent
  there starts in the background, or hands to a thread there, isn't followed after
  its turn, and its result stays there.
- The folders `nessa-threads/<thread>` on a machine that a person made stay there
  when the thread ends, and so does `<thread>-kept` here.
- A file on the other machine that never travels is gone from there when its folder
  is deleted here.
- How the agent on a new machine signs in: [the sign-in of a thread's own
  machine](thread-keys.md).
- A run on a real cloud: `node verification/eval/desktop/real-cloud-thread.ts --spend-money`. It costs money and is Saurav's decision. The same script with `--pretend` rehearses it for free.

## Verification

- `spec_away_<number>_<scenario>` in `nessa-away`, `nessa-conversation-stores` and `nessa-server`, and the proof in `nessa-away-core`.
- Evaluation story `away-thread` with the stand-in cloud.
- States and models: [a thread on another machine](../../../docs/state/services/gateway/away-thread.md)
  and [its place](../../../docs/state/services/gateway/away-place.md), with controls in
  `scripts/state-docs/probes/away-thread.mjs` and `away-place.mjs`.
