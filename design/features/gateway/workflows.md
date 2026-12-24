# Feature: Workflows

## User intent

Saurav, 2026-12-24: "we want to have like workflows system within Nessa? [...] it
will mostly be like scripts, but I also want users to be able to like visualize how
things are going to run". Then: agents write the script, "a deterministic system"
runs it, and it shows as nodes on one thread; a condition is "a custom script that
returns true or false"; a "no" that leads nowhere is told to the person; and "you can
use keel-rt as a workflow machine and implement the workflow provider it can also be
a plugin".

## The primitives

| Piece | What it is | Who owns it |
| --- | --- | --- |
| Step | One thing that happens: the start, a script, an agent's work, an If, a question for the person, a deliberate end | `nessa-workflows-core` |
| Link | "This happens after that". From an If or a question it is the yes or the no | `nessa-workflows-core` |
| Workflow | Steps and links under a name, with a revision | `nessa-workflows` |
| Gap | What a workflow still misses before it can run | `nessa-workflows-core` |
| Run | One go through a workflow as it was when the run began | `nessa-workflows` |
| Engine | What puts the steps of a run in order and remembers where it is, behind the port `WorkflowEngine` | keel-rt, in `infrastructure/keel` |
| Step work | What a script or an agent does, behind the ports `Scripts` and `Agents` | the host |

A screen, an agent's tool and a plugin are made of these. Nothing here knows what
a workflow is for.

[keel-rt](https://github.com/nessalabs/keel-rt) has steps, order, side by side,
waiting for an answer, cancelling, and going on after the process died. It follows
every link, always. What Nessa adds is the choice of a way, the work of a step, the
check for gaps, and the saved workflow.

## Decisions

- **The saved workflow is the steps and links.** A script a person reads and the
  map are both made from it. There is no second stored form.
- **A step that is not on the taken way is passed by, not left out.** keel-rt runs
  every step once everything before it has ended. A step whose links were all not
  taken ends at once as passed by, and says so to the next. So a step where two ways
  meet waits for both and runs if either was taken. keel-rt needs no change.
- **Scripts only compute.** A script gets the start and what earlier steps gave, and
  gives a JSON value. It has no network, no files, no clock but the time the run
  began, and no random numbers, so it gives the same every time and may be repeated.
  Anything that touches the world is an agent's step, with the agent's own tools and
  rules.
- **An If with words and no script is a gap.** Words are what a person sees; the
  script decides. Nothing guesses at the words during a run.
- **A run keeps the workflow it began with.** Editing or saving a workflow changes
  later runs only.
- **The engine is the one record of where a run is.** Nessa keeps beside it only who
  asked for what: that the run should go on, stop, or has ended, and how often it was
  tried.
- **An agent's work is named by run, step and try.** The engine may ask for a step
  again after a crash. The same name finds the same session, so no second agent
  starts. "Try again" makes a new name.
- **Kept in Nessa's own database, not in `keel-rt-sqlite`.** That crate opens its file
  itself, in write-ahead mode, and has no way to delete a run; Nessa's files are
  created private and leave no readable page behind. The engine's state sits beside
  the run it belongs to, so deleting one deletes both.
- **What happened is written with the change itself**, in the same transaction, so
  no change is without its record.

Not in this version: starting at a time or when a message comes in, loops, waiting
for a while, and one workflow inside another.

## The life of a run

```mermaid
stateDiagram-v2
    [*] --> Open: start
    Open --> Stopping: stop
    Open --> Done: every step ended
    Open --> Failed: a step failed
    Stopping --> Stopped: the engine cancelled it
    Stopping --> Done: the last step had already ended
    Stopping --> Failed: a step had already failed
    Failed --> Open: try again
    Done --> [*]
    Stopped --> [*]
```

`Open` and `Stopping` are looked after: from the start of the process, and again
after a restart, one task per run drives the engine to an end. Only then does the run
leave these states.

```mermaid
sequenceDiagram
    participant P as Person
    participant W as Workflows
    participant D as Database
    participant K as keel-rt
    participant A as Agents
    P->>W: start
    W->>D: run is Open, with its workflow
    W-->>P: run id
    W->>K: go on with this run
    K->>D: its state, before the first step
    K->>A: work, named run, step, try
    Note over W,K: the process dies
    W->>D: which runs are Open or Stopping?
    W->>K: go on with this run
    K->>A: the same name again
    A-->>K: the reply of the same session
    K->>D: ended
    W->>A: stop what was cut off
    W->>D: run is Done
```

| Order | Result |
| --- | --- |
| The process dies after a run is saved and before the engine has it | The run is Open, so the engine is given it at the next start |
| The process dies during a script | The script runs again and gives the same |
| The process dies during an agent's work | The same session is found; its reply is waited for |
| Two answers to one question, the same | Both succeed |
| Two answers to one question, different | The second is refused, and says it was answered |
| Stop and the last step's end cross | The run says what really happened |
| Stop while the engine can't be reached | The run stays Stopping, and stopping is tried again |
| A step fails while others run side by side | The others are cut off, and their agents are stopped before the run ends |
| Try again after a failure | Steps that ended keep what they gave; the failed one and those after it run |

## Requirements

- **WORKFLOW-001**: A step runs exactly when a taken link leads to it, and is passed by when everything before it has ended and no link to it was taken. `[provable]`
- **WORKFLOW-002**: A run leaves Open and Stopping only when the engine has ended, says what the engine says, and only a failed run opens again, as a new try. `[provable]`
- **WORKFLOW-003**: In every workflow of up to four steps and with every choice, each step ends, and those that ran are exactly those a path of taken links reaches from the start.
  Required scenarios: every-small-workflow
- **WORKFLOW-004**: A workflow that can't be drawn (two steps of one name, a link to nowhere, a circle, not one start, a yes from a step that doesn't choose, something past a limit) is refused, and says which.
  Required scenarios: each-refusal, at-and-past-each-limit
- **WORKFLOW-005**: A workflow with gaps is saved but doesn't run. Each gap names its step and what is missing.
  Required scenarios: each-gap, nothing-missing, a-run-is-refused
- **WORKFLOW-006**: Saving names the revision it changes. A save over a newer one is refused with nothing changed.
  Required scenarios: a-second-writer, a-new-one-that-is-there
- **WORKFLOW-007**: A run goes on after the process died at any write, without a second agent for the same step and try, and ends as it would have.
  Required scenarios: died-at-every-write, a-question-waits-over-a-restart
- **WORKFLOW-008**: A question waits until it is answered, and takes the way it was answered. The same answer again succeeds; another is refused.
  Required scenarios: yes-and-no, answered-twice, not-a-question, not-asked-yet
- **WORKFLOW-009**: Stopping cuts off what runs, stops its agents, and is finished after a restart. A run that ended first keeps its end.
  Required scenarios: stop-during-an-agent, stop-while-asking, stopped-over-a-restart, stop-an-ended-run
- **WORKFLOW-010**: A step that fails ends the run with the reason. Trying again runs it and what follows, and nothing that had ended.
  Required scenarios: a-failure-says-why, tried-again, only-a-failed-run
- **WORKFLOW-011**: A script sees only the start and what steps before it gave, always gives the same, and is ended when it takes too long or too much memory. What is not JSON, too large, or from an If not true or false, fails the step.
  Required scenarios: the-same-every-time, nothing-outside, each-limit, not-yes-or-no
- **WORKFLOW-012**: Every save, delete, start, answer, stop, try and end is on record with who asked, in the same write as the change. If it can't be recorded, it doesn't happen.
  Required scenarios: each-change, no-record-no-change
- **WORKFLOW-013**: A workflow with a run that hasn't ended isn't deleted. Deleting one deletes its runs, the engine's state of them included.
  Required scenarios: a-run-is-going, nothing-left
- **WORKFLOW-014**: A workflow and its runs belong to the person who made it. For anybody else they are not there, and two people may use the same id.
  Required scenarios: another-person

## Limits

64 steps and 192 links in a workflow, 48 KiB as it is sent; 80 characters in a name;
16 KiB in what one step gives and in a start's input; 10 seconds and 64 MiB for a
script; 20 runs of one person that haven't ended.

Checking a workflow is O(steps + links). Deciding one step is O(its links). A look at
a run is O(steps).

## Verification

- WORKFLOW-001, 002: `proof_workflow_*` in `crates/nessa-workflows-core/src/*_proofs.rs`.
- WORKFLOW-003 to 005: `crates/nessa-workflows-core/tests/`.
- WORKFLOW-005 to 014: `crates/nessa-workflows/tests/`, over the real database, the
  real engine and, for WORKFLOW-011, the real script process.
