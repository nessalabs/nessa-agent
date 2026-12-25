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
| Engine | What puts the steps of a run in order and remembers where it is, behind the port `WorkflowEngine` | keel-rt, in `nessa-workflows-keel` |
| Step work | What a script or an agent does, behind the ports `Scripts` and `Agents` | scripts in `nessa-workflows-keel`, agents in `nessa-gateway-work` |
| Place | Where a person put a step on the map. Without one the map finds a place | `nessa-workflows-core` |
| Page | Watching, answering and building, as the plugin Workflows | `packages/nessa-client/examples/workflows` |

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
- **Runs are Nessa's, the page is a plugin.** Nothing in a plugin runs while its page
  is closed, so the engine, the saved workflows and the runs live in the gateway,
  behind its `workflows.*` and `workflowRuns.*` calls. The page only shows and changes them, and any
  other plugin can do the same with the same right.
- **One right, everywhere only.** A workflow is started by whoever may start it, asks
  agents on the person's plan, and outlives the plugin. So there is no smaller reach
  that would be true: `workflows.read.everywhere` sees them, and
  `workflows.change.everywhere` also saves and runs them.
- **An agent's step is an ordinary chat** in the person's default project, under the
  approvals setting Auto. It is archived when the step is done or stopped, so a list
  isn't filled with them, and stays listed when the step failed, so a person can see
  why. The page says where the chat is and doesn't open it: a plugin may open only
  chats of its own project (APPTAB-001), and these are the person's. What the agent may do is
  decided where it always is. Its id is made from run, step and try, which is how it
  is found again after a crash.
- **Whoever shows workflows follows them.** `workflows.followList`,
  `workflowRuns.followList` and `workflowRuns.followView` are three more things a caller
  can [follow](following.md), with the right that reading them needs. The page uses them
  as any program would, so nothing asks again on a clock.
- **One signal says that something changed.** Every change to workflows and runs, the
  engine's steps too, is written by one place in the database, and that place says so
  after each write. A follower then reads its own picture and is told only when it
  differs. So no change needs to know who might be looking.
- **A look at a run shows the first 240 characters of what a step gave.** The whole of
  it is a call of its own, so a run of 64 steps fits one message.
- **Gaps are the server's answer to a save.** The page saves by itself and shows what
  came back. It doesn't work gaps out again.

- **An agent writes what a person would build.** It saves the same steps and links
  through the same check, over the revision it read, so a workflow is never written
  in a second form and a person's change is never written over unseen. The page shows
  what it saves as it does any change made elsewhere.
- **An agent writes and tries, the person runs.** An agent's tools list, read, save and
  try a script. They start, stop, answer and delete nothing: a run asks more agents on
  the person's plan, and what a person was asked is theirs to answer.
- **Trying a script is a call of its own**, `workflows.runScript`. It runs one script on
  given values exactly as a step would, and keeps nothing. An agent finds out that a
  script works before it saves it, and a page or a plugin can do the same. That a
  script fails is the answer, not a refusal.
- **Asking an agent for a workflow has no call of its own.** It is a chat like any
  other: `sessions.create` with what the person said. The page starts it in the
  plugin's own project, where the plugin may also open it, so it asks for the rights
  `sessions.change` and `window.change` beside its own. Without them everything else
  on the page works.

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

## An agent writes one

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Asking: the person says what they want
    Asking --> Writing: the open workflow is saved and the chat began
    Asking --> Idle: refused, with the reason and the words kept
    Writing --> Idle: the agent's turn ended
```

```mermaid
sequenceDiagram
    participant P as Person
    participant G as Page
    participant N as Nessa
    participant A as Agent
    P->>G: "When a refund is over $50, ask me first"
    G->>N: save what is open
    G->>N: a chat with these words and the workflow's id
    N->>A: the chat begins
    A->>N: read_workflow
    A->>N: try_script, until it gives what it should
    A->>N: save_workflow over the revision it read
    N-->>A: the new revision, and what is still missing
    N-->>G: the list has a newer revision
    G->>N: read it
    N-->>G: the new steps, on the same map
    P->>G: Run
```

| Order | Result |
| --- | --- |
| The person saves between the agent's read and its save | The agent's save is refused, and it reads again |
| The agent saves while the person has a change not saved yet | The person's save is refused, the agent's is shown, and the page says so |
| The agent leaves something out | It is told what is missing; the page shows the same list |
| The page is closed while the agent writes | The agent goes on; opened again, the page finds its chat and says that it writes |
| Two windows ask at the same time | Both messages go to the workflow's one chat, and the agent answers them one after the other |
| The workflow is deleted while the agent writes | Its save over a revision that is gone is refused |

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
  Required scenarios: died-at-every-write, a-question-waits-over-a-restart, died-during-an-agent, waits-for-the-next-start
- **WORKFLOW-008**: A question waits until it is answered, and takes the way it was answered. The same answer again succeeds; another is refused.
  Required scenarios: yes-and-no, answered-twice, not-a-question, not-asked-yet
- **WORKFLOW-009**: Stopping cuts off what runs, stops its agents, and is finished after a restart. A run that ended first keeps its end.
  Required scenarios: stop-during-an-agent, stop-while-asking, stopped-over-a-restart, stop-an-ended-run, stopped-while-opening, stopped-before-tried-again
- **WORKFLOW-010**: A step that fails ends the run with the reason. Trying again runs it and what follows, and nothing that had ended.
  Required scenarios: a-failure-says-why, tried-again, only-a-failed-run, only-so-many
- **WORKFLOW-011**: A script sees only the start and what steps before it gave, always gives the same, and is ended when it takes too long or too much memory. What is not JSON, too large, or from an If not true or false, fails the step.
  Required scenarios: the-same-every-time, nothing-outside, each-limit, not-yes-or-no, too-deep, ended-from-outside
- **WORKFLOW-012**: Every save, delete, start, answer, stop, try and end is on record with who asked, in the same write as the change. If it can't be recorded, it doesn't happen.
  Required scenarios: each-change, no-record-no-change
- **WORKFLOW-013**: A workflow with a run that hasn't ended isn't deleted. Deleting one deletes its runs, the engine's state of them included. A run id is never used again.
  Required scenarios: a-run-is-going, nothing-left
- **WORKFLOW-014**: A workflow and its runs belong to the person who made it. For anybody else they are not there, and two people may use the same id.
  Required scenarios: another-person
- **WORKFLOW-015**: A person keeps at most 200 workflows. One more is refused, and the others can still be changed.
  Required scenarios: one-more-than-fits
- **WORKFLOW-016**: Through the calls, a run asks an agent, waits for a person, computes a script, and ends. What an agent answered last is what the next step gets. Stopping the run stops the agent, and an agent that failed fails the step with its reason. When all it was given doesn't fit in one message, the longest values are cut and say so. An agent whose session was deleted has failed.
  Required scenarios: a-plugin-runs-one-to-its-end, agent-then-question, stop-reaches-the-agent, told-what-fits, its-chat-is-deleted
- **WORKFLOW-017**: A plugin with a workflows right acts for its person: it sees and changes that person's workflows, and the record names the plugin. A guest, a paired device and a plugin without the right are refused.
  Required scenarios: the-persons-own, nobody-else
- **WORKFLOW-018**: Every refusal has a code of its own that says what to do next, and what is not a workflow is refused before anything is saved.
  Required scenarios: each-code, a-form-that-is-none
- **WORKFLOW-019**: In the page a change saves itself, over the revision it was made on. While something is missing, Run shows what, and starts nothing. When somebody else saved first, theirs is shown and the page says so. A save that failed is kept and tried again with the next change or Run.
  Required scenarios: saves-itself, changed-while-saving, changed-elsewhere, a-save-fails, run-saves-first, delete, deleted-elsewhere, changed-while-opening, not-allowed, built-and-run-in-the-window
- **WORKFLOW-020**: Building adds, moves, joins and removes exactly what the person did. No step or line is added for them, and what would make a circle is refused with the reason. Each change can be undone, a typed text as one.
  Required scenarios: only-what-was-asked, on-a-line, no-circle, taken-out, moved, undo
- **WORKFLOW-021**: The map shows the run as it is: a line fills with colour once the run took it, and no other does. The page follows the run it shows, and shows a question with what led to it.
  Required scenarios: every-step-has-a-place, part-of-a-line, only-taken-lines, your-turn, follows-a-run, answers, one-press-one-run, the-last-press-wins
- **WORKFLOW-022**: Steps, results and refusals read as plain words. A script is shown only in the Script panel, and an If is its words on the map: it has no card, except to say why it failed.
  Required scenarios: reads-as-sentences, an-if-is-its-words, what-a-step-gave, refusals
- **WORKFLOW-023**: An agent sees its person's workflows with what is missing and how their last runs went, and saves one through the same check and over the revision it read. It is told in one answer what is wrong and where. No tool starts, stops, answers or deletes.
  Required scenarios: an-agent-writes-one, over-a-newer-one, told-what-is-wrong, no-tool-runs-one
- **WORKFLOW-024**: These tools work in a person's own chat, in a turn that person started; in a plugin's chat only as far as the plugin's own right reaches. In a chat of a group, in a turn that somebody else started, and in a deleted chat they don't. Every use is on record with the chat.
  Required scenarios: who-may, a-plugins-chat
- **WORKFLOW-025**: `workflows.runScript` answers what the script gives for the given values, or why it failed, in the words a run would use, and keeps nothing.
  Required scenarios: gives-and-fails, a-condition, nothing-kept
- **WORKFLOW-026**: In the page a person says what they want and an agent writes it into the open workflow, whose steps appear as they are saved. What was open is saved first. A workflow has one chat, named by the workflow and the project, so one agent at a time writes it, whatever window asks, and a deleted chat is followed by a new one. The page says that it writes and offers its chat, and a refusal keeps the person's words.
  Required scenarios: asked-and-shown, saved-first, one-at-a-time, found-again, refused-keeps-the-words, ends, written-in-the-window
- **WORKFLOW-027**: Whoever may read workflows can follow the list of them, the runs of one, and one run. It is told whole, as the matching read answers, when it opens and again whenever that differs, so each step of a run too. It is told only of its person's. What is gone ends with the code the read gives, and a gateway without workflows says so for good.
  Required scenarios: workflows-keep-what-every-source-promises, told-whole-and-again-when-it-differs, ends-with-the-reason-or-comes-back, a-gateway-without-workflows-says-so-for-good, a-plugin-follows-its-persons-workflows, as-the-reads-answer-and-only-to-its-person, each-step-wakes-whoever-follows, in-every-client

## Limits

64 steps and 192 links in a workflow, 40 KiB as it is sent; 80 characters in a name;
16 KiB in what one step gives and in a start's input; 10 seconds and 64 MiB for a
script; 8 KiB in what an agent is told; 20 runs of one person that haven't ended; 200 workflows of one person.

Checking a workflow is O(steps + links). Deciding one step is O(its links). A look at
a run is O(steps).

## Verification

- WORKFLOW-001, 002: `proof_workflow_*` in `crates/nessa-workflows-core/src/*_proofs.rs`.
- WORKFLOW-003 to 005: `crates/nessa-workflows-core/tests/`.
- WORKFLOW-005 to 014: `crates/nessa-workflows-keel/tests/`, over the real database, the
  real engine and, for WORKFLOW-011, the real script process.
- WORKFLOW-015 to 018: `crates/nessa-gateway-work/tests/workflows.rs`, over the real
  database, engine, script process and conversation service, with a stand-in agent.
- WORKFLOW-005, 007, 008, 016 and 017 over a running gateway that is restarted in the
  middle of a run: eval stories `workflow-runs.ts` and, killed while
  an agent works, `workflow-agent-restart.ts` in `verification/eval/desktop/stories/`.
- WORKFLOW-023 to 025: `crates/nessa-gateway-work/tests/workflows.rs` over the real
  database, and `crates/nessa-conversation-stores/tests/conversation/access_policy.rs`
  for who may; a scripted agent with the real tools in the eval story
  `workflow-written.ts`.
- WORKFLOW-026: `desk.test.ts` beside the page, and `workflow-written.ts` in the window.
- WORKFLOW-027: `crates/nessa-gateway/tests/product/socket/following/workflows.rs` and
  `installed_apps/following.rs` over a socket, `crates/nessa-gateway-work/tests/workflows.rs`
  over the real database and engine, and `packages/nessa-client/src/presentation/client-follows.test.ts`.
  The page has no other way to hear of a change, so the stories in the window hold it too.
- WORKFLOW-019 to 022: `packages/nessa-client/examples/workflows/app/desk.test.ts` and
  `app/model/model.test.ts`; and the shipped page in the desktop window:
  `verification/eval/desktop/stories/workflows-page.ts`.
