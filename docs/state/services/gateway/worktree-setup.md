---
id: gateway-worktree-setup
title: Get a chat's worktree ready
kind: statechart
status: implemented
parent: gateway
summary: Once a person allowed it, a new worktree gets what the project needs
  while its chat already works, and never outlives its folder.
sources:
  - design/features/gateway/worktree-setup.md
  - crates/nessa-away/src/application/own_copies.rs
  - crates/nessa-away/src/application/setups.rs
  - crates/nessa-away/src/domain/setup.rs
  - crates/nessa-away/src/infrastructure/setup_runner.rs
  - crates/nessa-conversation/src/application/service/creating/chat_setup.rs
sourceRevision: "cdaa9eee7788fc0fe8d643f95b2e86722565d86f"
diagramLinks: {}
model:
  spec: tla/services/gateway/WorktreeSetup.tla
  config: tla/services/gateway/WorktreeSetup.cfg
modelCheck:
  sourceRevision: "cdaa9eee7788fc0fe8d643f95b2e86722565d86f"
  checker: tlc-1.7.4
  date: 2026-12-30T22:55:30.341Z
  config: tla/services/gateway/WorktreeSetup.cfg
  modelDigest: 657cd4fe3af627db21fc721cc37f9129c86037134742d699121c16441e9f243e
  states: 352
  held:
    - TypeOK
    - RunsOnlyWhatIsAllowed
    - ANoHolds
    - AYesIsAskedOnce
    - OneAtATime
    - NeverStuck
    - NothingInAFolderThatWent
  broke: []
  unchecked: []
---
# Get a chat's worktree ready

A new worktree has the project's files and none of its packages. Nessa reads from the lock
files which commands install them, asks the person once for each folder it finds them in, and runs them in
each new worktree while the chat's agent already works. [The copy's own page](own-copies.md)
says how the worktree is made and goes.

```mermaid
stateDiagram-v2
    [*] --> Nothing: the project needs nothing, or a person said no
    [*] --> Asks: nobody answered, or the commands are not the ones allowed
    [*] --> Runs: these commands are allowed
    Asks --> Nothing: answered, for the chats made after it
    Runs --> Done: the last command ended well
    Runs --> Failed: a command failed, took too long, or Nessa stopped
    Failed --> Runs: tried again, while the commands are still allowed
    Failed --> Closed: the person closed it, the agent can still read it
    Runs --> Ending: the chat was deleted
    Ending --> [*]: its programs are gone, then the folder goes
    Failed --> [*]: the chat was deleted
    Done --> [*]: the chat was deleted
```

A setup starts in one place only, and only when the kept answer names exactly the commands
that are about to run. One task owns a chat's setup from its start to its end, so a second
one can't start beside it. The agent and the window only read where it stands.

An answer from the chat is taken only while the question still stands. A card that was drawn
before somebody answered in Settings or in another chat changes nothing.

Two branches of one project may need different commands. A yes adds to what was allowed before,
and each worktree runs only what it needs itself.

What runs is kept before it starts. A record that still says it runs when Nessa starts again
becomes a failure that says so. Its programs may have outlived the last Nessa, so a command
waits until Nessa has kept its process group, with when the group and the computer started.
Before the next try, the close or the removal, Nessa ends that group and looks until it is gone. While it can't
tell, nothing else starts there and the folder stays.

## Rules

| Rule | Meaning |
| --- | --- |
| `RunsOnlyWhatIsAllowed` | Nothing runs that the person's answer doesn't name. |
| `ANoHolds` | A card in a chat never turns a no into a yes. |
| `AYesIsAskedOnce` | Commands that were allowed are not asked about again. |
| `OneAtATime` | A worktree never has two setups at work in it. |
| `NeverStuck` | What is shown as running has a program that runs. |
| `NothingInAFolderThatWent` | A folder goes only after all its setup started is gone. |

## Scenario

One chat and one project that needs one of two sets of commands, going back and forth between them. A person answers on a card that
may be old, and changes the answer in Settings at any time. Setup goes well or fails, is tried
again or closed, and Nessa stops at any moment. After a failure or a stop, programs may still
run. The chat is deleted at any time.

## Negative controls

| Control | Breaks |
| --- | --- |
| Take a yes for whatever the project needs | `RunsOnlyWhatIsAllowed` |
| Try again after the person turned it off | `RunsOnlyWhatIsAllowed` |
| Take the answer of an old card | `ANoHolds` |
| Forget what was allowed before when another yes comes | `AYesIsAskedOnce` |
| Try again beside what a stop left running | `OneAtATime` |
| Say it still runs after Nessa stopped | `NeverStuck` |
| Remove the folder while setup runs | `NothingInAFolderThatWent` |
| Remove the folder without knowing that all is gone | `NothingInAFolderThatWent` |

Every rule is broken by its control.
