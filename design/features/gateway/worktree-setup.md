# Feature: Getting a chat's worktree ready

## User intent

Saurav, 2026-12-30, on the plan and the mock: per-project setup scripts, "inferred or by an
agent", and a button that lets an agent look when setup fails. In Simple mode "we should be
the ones managing and doing all the stuff as needed properly". On the question before setup
scripts run for the first time in a repository: yes. Then: "please complete e2e".

A new worktree has the project's files and nothing that was installed. An agent that wants to
build or test has to find that out, install the packages and wait. Nessa can do it while the
agent already reads and thinks.

## Requirements

- **WTSETUP-001**: Nessa knows what a project needs from the lock files next to each other in the project's folder, or in the repository's root when that folder has none. The same files always give the same commands, in the same order. A folder with nothing it knows needs nothing, and nobody is asked. Two lock files of one kind of package manager say nothing certain, so that kind is left out.
  Required scenarios: what-each-lock-file-needs, two-that-disagree, the-folder-before-the-root
- **WTSETUP-002**: A person is asked once for each folder of a repository that has lock files, with the commands in the question. Nothing runs before a yes, and only a person in Nessa's own window can give one. A yes holds for the chats made after it, and for these commands. When a worktree needs others, Nessa asks again before it runs them, and what was allowed before stays allowed, so two branches that differ don't ask in turns. A no holds until it is changed in Settings, and an old card doesn't change it.
  Model rules: gateway-worktree-setup#RunsOnlyWhatIsAllowed, gateway-worktree-setup#ANoHolds
  Required scenarios: nothing-runs-before-a-yes, other-commands-ask-again, a-no-holds, a-late-answer, two-branches-that-differ, each-folder-its-own, no-agent-answers
- **WTSETUP-003**: Setup begins as soon as a chat's worktree is made, one command after the other in the folder where its lock files are. The chat's agent doesn't wait for it to start. It is told what runs and where, and a tool of its own waits for the end. A chat without a worktree of its own has no setup.
  Model rules: gateway-worktree-setup#OneAtATime
  Required scenarios: begins-with-the-worktree, one-after-the-other, the-agent-is-told, the-agent-waits, only-in-its-own-worktree
- **WTSETUP-004**: A command that fails, that can't start or that takes over 20 minutes ends the setup there. Nessa keeps which command it was, the end of what it said and, when it knows it, the cause in plain words. The agent is told, and the person sees it in the chat, can ask the agent to look, can try again and can close it. A new try starts only what is allowed when what the last one left is gone. A closed failure leaves the chat, and its agent can still read what happened. When Nessa stopped during a setup, it says so and doesn't start it again by itself.
  Model rules: gateway-worktree-setup#NeverStuck
  Required scenarios: a-command-that-fails, a-cause-nessa-knows, tried-again, turned-off-while-it-clears, closed, nessa-stopped-meanwhile
- **WTSETUP-005**: A worktree goes only after its setup has ended and all it started is gone, also what a killed Nessa left running. While Nessa can't tell, the folder stays and nothing else starts in it. Work isn't added to the project while setup runs; what setup changed in files Git follows counts as the chat's work.
  Model rules: gateway-worktree-setup#NothingInAFolderThatWent
  Required scenarios: ends-before-the-folder-goes, left-running-by-a-crash, nothing-runs-before-it-is-kept, work-waits-for-it
- **WTSETUP-006**: Each answer, and each start and end of a setup, is written down with who caused it. An answer that can't be written down is not taken, and a setup whose start can't be written down doesn't begin. An end that can't be written down is written down later, and its folder stays until then.
  Required scenarios: on-record, no-record-no-setup, an-end-written-down-later
- **WTSETUP-007**: In the chat a person sees the question when the agent is done with its turn, a quiet line while setup runs, and a card when it failed. A setup that went well leaves nothing.
  Required scenarios: the-question, while-it-runs, when-it-failed, when-it-went-well
- **WTSETUP-008**: Settings, Chat lists the folders that were answered, in Advanced mode. A person can turn each on or off and change its commands. Commands a person wrote are used as they are, also once the folder has no lock file any more, and Nessa doesn't ask about that folder again.
  Required scenarios: on-and-off, own-commands, own-commands-without-a-lock-file, the-list-over-the-gateway
- **WTSETUP-009** [eval]: In a project with a lock file the first chat brings the question, and after a yes the next chat's worktree is ready without the agent doing anything.
  Required scenarios: asked-once-then-ready

## Decisions

- **The agent doesn't wait at the start.** It would hold a first message for minutes, also one
  that only asks a question. Rejected: holding the turn, which also changes how every chat starts.
- **The first chat isn't set up by the yes it brings.** Its agent may be installing by then, and
  two installs in one folder break each other.
- **The person allows commands, not a file.** What a package's own scripts do is not looked at.
  The agent may run the same scripts today.
- **No file in the repository yet.** Nessa reads what is there. A team file can come later.

## Who owns what

| Fact | Owner |
|---|---|
| Which worktree a chat has, and when it goes | `OwnCopies` in `nessa-away` |
| What a project needs | `domain/setup.rs` in `nessa-away`, without I/O |
| The answer for a folder of a repository | `Setups`, over one kept file for each folder |
| Where a chat's setup stands | `Setups`, over one kept file for each chat |
| The programs it starts, and whether they are gone | Shepherd, through the runner of background commands; after a killed Nessa `SetupRunner`, by the group each command wrote down |
| What an agent is told | its chat's notes, as for lent tools |

The states are in [Get a chat's worktree ready](../../../docs/state/services/gateway/worktree-setup.md).
