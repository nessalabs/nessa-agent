---
id: gateway-issue-lead-brief
title: Tell a new lead thread its issue so it starts work
kind: operation
status: implemented
parent: gateway
summary: Every lead assignment is owed one brief, written in the transaction
  that opens it. A relay sends it to the lead's conversation as a turn, under a
  request id named by the assignment, so the thread starts work at most once per
  assignment; ending the assignment drops an unsent brief, and a lead whose
  conversation is gone is ended.
sources:
  - docs/state/tla/services/gateway/IssueLeadBrief.tla
  - crates/nessa-gateway/src/product/issues.rs
  - crates/nessa-issues/src/application/briefs.rs
  - crates/nessa-issues/src/infrastructure/briefs.rs
  - crates/nessa-issues/src/infrastructure/store.rs
  - crates/nessa-server/src/composition/issue_briefs.rs
model:
  spec: tla/services/gateway/IssueLeadBrief.tla
  config: tla/services/gateway/IssueLeadBrief.cfg
  steps:
    HandTo: The person hands the lead to a thread, new or already there; its brief
      is owed in the same transaction and the old lead's unsent one is dropped.
    EndLead: The person takes the lead back or closes the issue; an unsent brief is
      dropped.
    Delete: The lead's conversation is deleted.
    Pick: The relay reads a brief still owed.
    Submit: The relay sends the brief as a turn under the assignment's request id.
    Settle: A taken brief is marked sent; a busy answer leaves it owed for later.
    EndDead: A conversation that is gone ends the lead, which drops the brief.
    Crash: The gateway stops with a brief in the relay's hands.
diagramLinks: {}
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-01T00:20:01.232Z
  config: tla/services/gateway/IssueLeadBrief.cfg
  modelDigest: b1140283654c6723374422d121a3738fca23b993ce01e8cb57a67f4838365387
  states: 1369
  held:
    - TypeOK
    - OneBriefEach
    - SentMeansTaken
    - OwedOnlyToTheLead
    - GoneLeadEnds
  broke: []
  unchecked: []
---
# Tell a new lead thread its issue so it starts work

Handing an issue to a thread used to record the assignment and nothing
else. The thread was never told, so nothing ran, while the issue said
Working (#1593). A person's comment reaches the lead only as a next-turn
note ([issue-agent-delivery](issue-agent-delivery.md)), which starts no
turn. The **brief** is the one message that does: the issue, sent as a turn
the lead thread runs.

## Who owns what

- **The issues store** owns which assignment leads and whether that
  assignment's brief is `owed`, `sent` or `dropped` (`issue_lead_briefs`,
  one row per lead assignment). The row is written in the transaction that
  opens the assignment; the transaction that ends the assignment drops it if
  still owed. Helpers get no brief.
- **The lead's conversation** owns whether the brief's turn was taken. The
  relay sends it through the conversation's durable command store under a
  request id and turn id derived from the assignment, so a second send of
  the same brief, after a crash or a lost answer, is answered from the first
  and queues no second turn.
- **The relay** (`nessa-server` composition, `issue_briefs.rs`) carries the
  row to the conversation and the answer back.

Whether the lead is running or waiting is the conversation's fact. The issue
never copies it; the desktop reads it from the conversation for the cards it
shows ([issue-lifecycle](issue-lifecycle.md)).

## A new thread for the issue

`issue.create` and `issue.handOff` take `startLead {agent?, model?}`. The
gateway starts a new conversation in the issue's project through the same
creation path and checks as `conversation.create` (the conversation.create
route grant, the owner-phone creation check, the project's default access),
names it after the issue, and hands it the lead. The brief then starts it.
A creation the agent refuses is `issue_thread_not_started` and nothing
changes. Handing the lead to a thread already there sends that thread the
brief the same way.

## The flow

```mermaid
sequenceDiagram
    participant P as Person
    participant G as Gateway
    participant S as Issues store
    participant R as Relay
    participant C as Lead conversation
    P->>G: issue.create with startLead
    G->>C: create the thread in the project
    G->>S: open the issue with that lead
    S->>S: assignment a1 and brief owed, one transaction
    R->>S: due briefs
    R->>C: send the brief as a turn, request named by a1
    C-->>R: taken
    R->>S: brief a1 sent
    C->>C: the agent runs
```

## The brief's states

```mermaid
stateDiagram-v2
    [*] --> Owed: lead assignment opens
    Owed --> Sent: conversation took the turn
    Owed --> Owed: busy, tried again later
    Owed --> Dropped: assignment ended before it was sent
    Owed --> Dropped: conversation gone, lead ended
    Sent --> [*]
    Dropped --> [*]
```

| Answer to the send | What the relay does |
| --- | --- |
| Dispatched | marks it sent |
| Conflict, interrupted, unavailable after save | marks it sent: a turn under this request is on record, so it is never sent again |
| Not found, deleted, revoked | ends the lead (`end_dead_lead`), which drops the brief in its transaction |
| Anything else | leaves it owed, tries again after a backoff of 2 s doubling to 5 min |

## What the model checks

- `OneBriefEach`: one assignment, at most one brief turn, however often it
  was tried.
- `SentMeansTaken`: the store says sent only after the conversation took it.
- `OwedOnlyToTheLead`: a brief is owed only to the assignment that leads now.
- `GoneLeadEnds`: a lead whose conversation the relay found gone does not
  stay the lead, so the issue never says Working with nothing that can run.

Four negative controls (`scripts/state-docs/probes/issues-agents.mjs`) break
one guard each and are caught: not dropping the old lead's brief on a hand
off, sending under a new request each try, marking a busy answer sent, and
leaving a gone lead in place.

Not modelled: between the relay's read and its send the assignment can end.
The thread then hears an issue it no longer leads; the issue tools refuse
its writes, since it no longer holds a place on it.
