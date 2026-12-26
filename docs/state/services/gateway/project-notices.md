---
id: gateway-project-notices
title: Tell a lead what the person writes in other chats
kind: operation
status: implemented
sourceRevision: "0eeaca4f2e951fc03a4a9805970b7fa4dd8fd47b"
parent: gateway
summary: What the person writes in a chat of a project is saved for the
  project's lead, and told to it in one turn once it is free. A crash neither
  loses a saved message nor tells it twice.
sources:
  - docs/state/tla/services/gateway/ProjectNotices.tla
  - crates/nessa-conversation/src/application/service/sending/project_notices.rs
  - crates/nessa-conversation-stores/src/infrastructure/project_notices.rs
  - crates/nessa-conversation-stores/src/infrastructure/project_notices.sql
model:
  spec: tla/services/gateway/ProjectNotices.tla
  config: tla/services/gateway/ProjectNotices.cfg
  steps:
    Writes: The person writes in a chat of the project; the message is saved for the
      lead before the chat has it.
    SettleTold: Messages whose turn the lead's history holds are let go.
    LetGo: The lead may no longer read the project; what waits is let go.
    HandOver: The lead is free; what waits is saved with the turn it goes in.
    Submit: The turn is in the lead's history.
    Settle: The messages told are let go.
    LeadStarts: The lead starts a turn for another reason.
    LeadEnds: The lead's turn ends.
    PersonStops: The person stops the lead's work.
    PersonWritesToLead: The person writes to the lead again.
    LeadIsTurnedOff: The project has no lead any more.
    Crash: The gateway restarts; what was saved stays.
diagramLinks: {}
modelCheck:
  sourceRevision: "0eeaca4f2e951fc03a4a9805970b7fa4dd8fd47b"
  checker: tlc-1.7.4
  date: 2026-12-26T20:47:39.075Z
  config: tla/services/gateway/ProjectNotices.cfg
  modelDigest: bd3384323951225bb4862a948a548d2c12445e6c8451978c76f2672c16f078c6
  states: 277
  held:
    - TypeOK
    - ToldOnce
    - NothingIsLost
    - ToldWhenFree
  broke: []
  unchecked: []
---
# Tell a lead what the person writes in other chats

A project's lead follows what the person does in the project. The rules are in
[project notices](../../../../design/features/agents/project-notices.md).

## Who owns what

- **The chat the person wrote in** owns the words. The notice reads them when
  it is told.
- **The notice store** (`project-notices.sqlite3`) owns which messages a lead
  has not been told, and the turn each was last handed over in.
- **The lead's history** owns which turns exist, so also what it was told.
- **The project** owns which chat leads it, and the access policy
  (`owner.read_project`) whether that chat may read the one written in.

## One notice

```mermaid
sequenceDiagram
    actor P as Person
    participant C as A chat of the project
    participant N as Project notices
    participant S as Notice store
    participant L as Lead's chat
    P->>C: writes
    C->>S: save the turn, for the lead
    C->>C: its agent gets the message
    Note over N: a few seconds, then until the lead is free
    N->>S: what is waiting?
    N->>N: may the lead read each chat?
    N->>C: the words
    N->>S: handed over in turn T
    N->>L: turn T, one notice
    N->>S: let go
```

## One message

```mermaid
stateDiagram-v2
    [*] --> Waiting: the person writes
    Waiting --> HandedOver: the lead is free
    HandedOver --> Told: turn T is in the lead's history
    HandedOver --> Waiting: crash before that
    Waiting --> LetGo: the lead may not read it, it was taken back, or its chat never got it
    Told --> [*]
    LetGo --> [*]
```

After a crash the lead's history answers whether turn T was sent. If it is
there, its messages are let go. If not, they are handed over again, with what
came since, in a new turn.

A Stop and a notice take the same lock (`thread_admission`), so a notice never
starts a turn just after the person stopped the lead. A Stop also withdraws a
notice that still waits in the lead's queue. The person's next message
to the lead lets notices go on, as it does for reports.

A message is saved before its agent is asked, and the process remembers it is
being sent until that attempt ends, whichever way. A notice skips it until then.
After that the chat's own history answers whether the chat got it.

The other chats are read before that lock is taken, each for at most ten
seconds, so a chat that hangs holds up no message to the lead.

One task tells each lead. It looks again when the lead's turn ends, and after a
growing wait of at most a minute, so a look that could not be made is made
later.

## What the model checks

[`ProjectNotices.tla`](../../tla/services/gateway/ProjectNotices.tla) follows
two messages, a lead that works on other things, a Stop, turning the lead off,
and a crash at any point.

- `ToldOnce`: no message is in two of the lead's turns.
- `NothingIsLost`: each saved message is told, waits, or was let go since the
  lead may not read it.
- `ToldWhenFree`: no notice comes while the lead works or after a Stop.

Not modelled: a message its chat never got (let go), and the limit on one notice
(the older ones are counted in it). The negative controls are in
`scripts/state-docs/probes/project-notices.mjs`.
