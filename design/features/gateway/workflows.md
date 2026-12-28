# Feature: Workflows

## User intent

Saurav, 2026-12-24: "we want to have like workflows system within Nessa? [...] it
will mostly be like scripts, but I also want users to be able to like visualize how
things are going to run". Then: agents write the script, "a deterministic system"
runs it, and it shows as nodes on one thread; a condition is "a custom script that
returns true or false"; a "no" that leads nowhere is told to the person; and "you can
use keel-rt as a workflow machine and implement the workflow provider it can also be
a plugin".

Saurav, 2026-12-25: "Keel can just schedule things now. So why do we need that
separate? I'm trying to keep things to minimal here." And: "make sure that agents can
basically schedule a certain task that invokes or injects a certain message to a
particular chat. Agents can then use that to be able to check in on themselves every
10 minutes or something. And also should be able to edit or delete a particular
scheduled task themselves."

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
| Starts | When a workflow starts by itself: one time, or a cron in a time zone | `nessa-workflows-core` |
| Schedule | The next due time, whether it was switched off and why, and how often it failed in a row | decided in `nessa-workflows-core`, kept beside the workflow |
| Alarm | What waits for the next due time, behind the port `Times` | `When` and `Alarms` of keel-rt-schedule, in `nessa-workflows-keel` |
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
- **A schedule is a part of a workflow, not a thing beside it.** It says when the start
  happens, is saved with the steps under the same revision, and has no calls of its
  own: saving sets and changes it, saving without it takes it away, deleting the
  workflow deletes it. "Send this at nine" is a workflow of one step.
- **Nessa keeps the due time, keel waits for it.** The alarms are in memory. Nessa
  reads the due times at its start and sets them again, and a time that is past is
  due at once, and once, however many were missed.
- **A due time is taken in the write that saves its run.** One write checks that the
  time is still the one due, saves the run and moves on to the next time. So a crash
  has either both or neither, and one due time never starts two runs.
- **An agent's step may name a chat that is already there.** Then what it asks is the
  next message in that chat, and the step ends when that turn has ended. So a check-in
  that is still being worked on is still going, and the next one is passed over
  instead of piling up behind it. The step doesn't archive that chat, and stopping the
  run stops that turn only.
- **A schedule starts what its maker may start at that moment.** The maker is whoever
  saved it last. In a plugin's chat that is the plugin, whoever wrote the message; in a
  chat that a workflow opened it is that workflow's maker, so what a plugin's workflow
  schedules ends with the plugin's right too. A person must still be a member, and a plugin must still hold
  `workflows.change.everywhere`; its stored rights are asked, since its credential is
  there only while its page is open. Cedar decides (`workflows.start_due`).
- **What is said in a chat comes only from who may write there.** Whoever saves a
  workflow with other steps or links, or starts it with something to start with, is
  asked for as if they sent the message to each chat in it themselves. So a plugin
  can't have a workflow write in a chat that it may not write in, also not by changing
  what a workflow of its person says. An agent that a workflow opens a chat for works for
  the person, with their tools, as before: that is what `workflows.change.everywhere`
  gives. A workflow's name and time aren't said in the chat, so the
  page can change them for any workflow, also when a chat in it was deleted.
- **A schedule can't run on unnoticed.** Five minutes apart at the least, 500 starts a
  day for one person counted from the record (so deleting and making again changes
  nothing), and off after three failed runs in a row. A schedule that is off says why
  and stays off until somebody saves the workflow again.
- **A turn a workflow starts says so.** Its surface is `workflow:` and the workflow, so
  whoever asks where a turn came from is told `workflow`, not that the person typed it,
  and the message names the workflow. It still counts as started by the person, since
  only a turn the person started can make a schedule: so an agent that wakes up can
  change or delete what woke it.
- **What an agent schedules goes away when it is done.** A workflow made with
  `schedule_message` is deleted once nothing is ahead of it and no run is going, except
  when its last run failed. Deleting one while its own run is going, which is what an
  agent does that ends its own check-in, takes the schedule away at once and the
  workflow when that run has ended. A person who saves it on the page keeps it.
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
- **An agent's step is an ordinary chat** of the person's, under the
  approvals setting Auto. It is in the project of whoever began the run: a plugin's in
  the project made for that plugin, so everything of Workflows is found inside
  Workflows and what the agent makes is kept there, and a person's in no project, as
  when that project is gone. It works in that project's folder, on Nessa's usual agent
  and model, since nobody chose the ones the project was made with. Which
  project that is, the plugin's install record says. The chat is then like every other
  chat in that project (PLUGIN-016): the plugin may open it (APPTAB-001), it counts
  toward what the plugin may keep and have at work, though no limit holds a step back,
  and its agent acts with the plugin's rights: it reaches the plugin's records, machines
  and workflows as far as the plugin does, and a workflow it saves is the plugin's.
  Whatever stops the plugin's work, an update or a removal, stops the step, which then
  fails; so does a step that starts while that work is being ended. It is archived when the step is done or stopped, so a list isn't filled
  with them, and stays listed when the step failed, so a person can see why. What the
  agent may do is decided where it always is. Its id is made from run, step and try,
  which is how it is found again after a crash.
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
- **An agent writes, tries and schedules; it presses no button for the person.** Its
  tools list, read, save, try a script, and set, list and delete a schedule. None
  starts a run now, stops one or answers a question: what a person was asked is theirs
  to answer. What an agent schedules has the limits above, and the person sees it in
  their list of workflows and can delete it there.
- **Scheduling a message has a tool of its own.** `schedule_message` makes a workflow of
  one step underneath, so the simple case needs no steps and links.
- **Trying a script is a call of its own**, `workflows.runScript`. It runs one script on
  given values exactly as a step would, and keeps nothing. An agent finds out that a
  script works before it saves it, and a page or a plugin can do the same. That a
  script fails is the answer, not a refusal.
- **Asking an agent for a workflow has no call of its own.** It is a chat like any
  other: `sessions.create` with what the person said. The page starts it in the
  plugin's own project, where the plugin may also open it, so it asks for the rights
  `sessions.change` and `window.change` beside its own. Without them everything else
  on the page works.

Not in this version: starting when a message comes in, loops, waiting for a while, and
one workflow inside another.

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

## The life of a schedule

```mermaid
stateDiagram-v2
    [*] --> Armed: saved with a time that is ahead
    [*] --> Idle: saved with a time that is past, or without one
    Armed --> Armed: due, and a run is started or passed over
    Armed --> Idle: the one time was due
    Armed --> Off: due, and refused, unfinished, or past the daily limit
    Armed --> Off: three runs in a row failed
    Off --> Armed: saved again
    Armed --> Idle: saved without a time
```

```mermaid
sequenceDiagram
    participant A as Agent
    participant W as Workflows
    participant D as Database
    participant K as keel's alarms
    participant C as Chat
    A->>W: schedule_message, every 10 minutes, to this chat
    W->>D: a workflow of one step, due 10:10
    W->>K: 10:10
    K-->>W: due
    W->>W: may its maker still start it?
    W->>D: is 10:10 still what is due? then a run, and due 10:20
    W->>C: the message, as the next turn
    C-->>W: that turn ended
    W->>D: run is Done
    Note over W,K: the process dies, and starts again at 11:03
    W->>D: what is due?
    W->>K: 10:20
    K-->>W: due at once
    W->>D: one run, and due 11:10
```

| Order | Result |
| --- | --- |
| The process dies before the due time is taken | It is still due, and starts at the next start of the process |
| The process dies after it is taken | The run is there and goes on; the due time is the next one |
| The workflow is changed or deleted as it comes due | What is due is asked in the same write, so the old time starts nothing |
| Steps are changed, and the time isn't | The due time stays as it was |
| It is due while its last run is going | It is passed over, and the record says so. A time with none after it waits for that run to end |
| The computer slept through it | It starts within half a minute of waking, once |
| The clocks go forward over it | It starts at the first minute there is; an interval goes on |
| The clocks go back over it | It starts once, the first time; an interval goes on through both hours |
| The agent deletes the schedule in the turn it started | No more starts; the workflow goes when that turn has ended |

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
- **WORKFLOW-023**: An agent sees its person's workflows with what is missing and how their last runs went, and saves one through the same check and over the revision it read. It is told in one answer what is wrong and where. No tool starts a run now, stops one or answers a question.
  Required scenarios: an-agent-writes-one, over-a-newer-one, told-what-is-wrong, no-tool-runs-one
- **WORKFLOW-024**: These tools work in a person's own chat, in a turn that person started; in a plugin's chat only as far as the plugin's own right reaches. In a chat of a group, in a turn that somebody else started, and in a deleted chat they don't. Every use is on record with the chat.
  Required scenarios: who-may, a-plugins-chat
- **WORKFLOW-025**: `workflows.runScript` answers what the script gives for the given values, or why it failed, in the words a run would use, and keeps nothing.
  Required scenarios: gives-and-fails, a-condition, nothing-kept
- **WORKFLOW-026**: In the page a person says what they want and an agent writes it into the open workflow, whose steps appear as they are saved. What was open is saved first. A workflow has one chat, named by the workflow and the project, so one agent at a time writes it, whatever window asks, and a deleted chat is followed by a new one. The page says that it writes and offers its chat, and a refusal keeps the person's words.
  Required scenarios: asked-and-shown, saved-first, one-at-a-time, found-again, refused-keeps-the-words, ends, written-in-the-window
- **WORKFLOW-027**: Whoever may read workflows can follow the list of them, the runs of one, and one run. It is told whole, as the matching read answers, when it opens and again whenever that differs, so each step of a run too. It is told only of its person's. What is gone ends with the code the read gives, and a gateway without workflows says so for good.
  Required scenarios: workflows-keep-what-every-source-promises, told-whole-and-again-when-it-differs, ends-with-the-reason-or-comes-back, a-gateway-without-workflows-says-so-for-good, a-plugin-follows-its-persons-workflows, as-the-reads-answer-and-only-to-its-person, each-step-wakes-whoever-follows, in-every-client
- **WORKFLOW-028**: For every order of saving, coming due, ending, switching off and dying in between, a due time starts at most one run, a schedule that is off or idle starts none, one that is armed is due after the time it was last due, and three failed runs in a row switch it off. `[provable]`
  Required scenarios: every-order
- **WORKFLOW-029**: A workflow saved with a time starts by itself then, and says when it is due next. Saving other parts keeps the due time, saving another time moves it, and saving none takes it away. A time that is no time, or more often than every five minutes, is refused with nothing changed.
  Required scenarios: at-a-time, every-so-often, kept-moved-and-taken-away, no-time, too-often
- **WORKFLOW-030**: After the process was away, what was missed starts once, and nothing that had started starts again.
  Required scenarios: missed-while-away, died-around-the-start, killed-and-started-again
- **WORKFLOW-031**: A due time is passed over while the last run is going, unless it is the last there is, which waits for that run to end. A schedule is switched off, and says why, when its maker may no longer start it, when the workflow is unfinished, past 500 starts of one person in a day, and after three failed runs in a row, where trying one again adds none. When that can't be found out it is asked again.
  Required scenarios: still-going, maker-lost-the-right, unfinished, daily-limit, failing, asked-again, on-again
- **WORKFLOW-032**: An agent's step that names a chat asks in that chat, after what is already waiting there, and ends with that turn. Stopping the run stops that turn and nothing else. The turn's origin is the workflow. A chat that is gone fails the step. What is said in a chat comes only from who may write there: saving a workflow with other steps or links asks that of every chat in it, and so does starting it with something to start with. Its name and its time can always be changed.
  Required scenarios: the-next-turn, only-its-turn-stops, says-where-it-came-from, the-chat-is-gone, only-where-its-maker-may-write
- **WORKFLOW-033**: An agent schedules a message to its own chat or another that its person may write in, for one time or on a cron, and lists, changes and deletes schedules, also in a turn that a schedule started, where it acts for its person in their own chat, and for the workflow's maker in a chat that the workflow opened. One deleted while its run is going can be saved again with a time. What it makes goes away when it is done.
  Required scenarios: checks-in-on-itself, changes-and-deletes-it, once-and-gone, stays-when-it-failed, taken-over-by-the-person
- **WORKFLOW-034**: The page shows when a workflow starts and when it is due next, in the list too, and why one is off. A person sets, changes, takes away and switches on again, by pressing the start.
  Required scenarios: reads-as-words, set-in-the-window, off-and-on
- **WORKFLOW-035**: The page names the workflow it shows and says when that starts next. Pressing the name lists every workflow with when it starts next, or why it no longer does, and offers a new one. With none yet the page asks what should run by itself, and offers to build one by hand and three examples, which fill the box and send nothing.
  Required scenarios: names-and-switches, nothing-yet, an-example-fills-the-box
- **WORKFLOW-036**: A chat that a run opens is in the project made for the plugin that began the run, also when the run began by itself, and in no project when a person began it or that project is gone. It counts as the plugin's work like that project's other chats (PLUGIN-016). It starts on Nessa's usual agent and model, whatever that project was made with. The page opens that chat beside itself.
  Required scenarios: in-the-plugins-project, a-persons-in-none, in-none-when-that-project-is-gone, counts-as-its-work, fails-while-the-plugins-work-is-being-ended, opened-from-the-page

## Limits

64 steps and 192 links in a workflow, 40 KiB as it is sent; 80 characters in a name;
16 KiB in what one step gives and in a start's input; 10 seconds and 64 MiB for a
script; 8 KiB in what an agent is told; 20 runs of one person that haven't ended; 200 workflows of one person; a schedule at
least five minutes apart; 500 scheduled starts of one person in 24 hours.

Checking a workflow is O(steps + links). Deciding one step is O(its links). A look at
a run is O(steps).

## Verification

- WORKFLOW-028: `proof_workflow_028_*` in `crates/nessa-workflows-core/src/schedule_proofs.rs`,
  and every order of up to twelve events in `crates/nessa-workflows-core/tests/schedule.rs`.
- WORKFLOW-029 to 031: `crates/nessa-workflows-keel/tests/workflows/schedules.rs` over the real
  database, engine and alarms with a clock that is set; who may, in
  `crates/nessa-conversation-stores/tests/conversation/access_policy.rs`.
- WORKFLOW-030, 032 and 033: `crates/nessa-gateway-work/tests/workflows.rs`, and over a
  running gateway that is killed the eval story `workflow-schedule.ts`. For a plugin, its
  right taken away and a chat it may not write in: `workflow-plugin-schedule.ts`.
- WORKFLOW-034: `app/desk.test.ts` and `app/model/when.test.ts` beside the page, and
  `workflows-page.ts` in the window.
- WORKFLOW-035: `app/model/starters.test.ts` and `app/model/when.test.ts` beside the
  page, and `workflows-page.ts` in the window.
- WORKFLOW-036: `crates/nessa-gateway-work/tests/workflows.rs` over the real database and
  engine, `crates/nessa-conversation/tests/conversation/channels/app_work.rs` for what counts as
  the plugin's work, and `workflows-page.ts` in the window.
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
