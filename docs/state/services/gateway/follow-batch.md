---
id: gateway-follow-batch
title: Read, ask and send one change
kind: statechart
status: proposed
parent: gateway
summary: The gateway watches before it reads, clears a notice before the read it
  is for, and asks who may read before and after.
sources:
  - design/features/gateway/following.md
  - crates/nessa-gateway/src/product/subscription/target.rs
  - crates/nessa-gateway/src/product/subscription/events.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/FollowBatch.tla
  config: tla/services/gateway/FollowBatch.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T08:31:59.932Z
  config: tla/services/gateway/FollowBatch.cfg
  modelDigest: f08857493774ea45804bdee68ca1075bc98e04efa57c3497cadcbe67f838c2c7
  states: 523
  held:
    - NothingMissed
    - NothingReadAfterRevoke
    - NeverStuck
    - Arrives
  broke: []
  unchecked: []
---
# Read, ask and send one change

The gateway does the same steps for each change of every followed thing. This page
follows those steps for one follow. The steps exist today, written out once per kind
of thing. The design keeps them and writes them once.

```mermaid
stateDiagram-v2
    [*] --> Asking: watch the source
    Asking --> Reading: may read
    Asking --> Ended: may not
    Reading --> Checking: read what changed
    Checking --> Sending: may still read
    Checking --> Ended: may not / the read is dropped
    Sending --> Idle: written
    Sending --> LetGo: not written in time, or no room / again
    Idle --> Asking: the source changed / clear the notice
    Idle --> Asking: a minute passed
    LetGo --> [*]
    Ended --> [*]
```

A source only says that something changed. The follow then reads for itself. A
notice during a read stays, so the next wait returns at once. One change is on its
way at a time, so many notices become one read.

A change counts as told only when it was written. When it was not, the gateway lets the
follow go, and the client opens it again after the last change it took. Going on would
lose that change without a sign, and when it was the newest, nothing later shows it.

No one owner announces that access ended. So a quiet follow asks again each minute, and
a caller who may no longer read learns it then at the latest.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NothingMissed` | A follow that waits with no notice has sent the newest change. |
| `NothingReadAfterRevoke` | Nothing that changed after access was taken away is sent. |
| `NeverStuck` | With nothing left to do, the newest change was written, or the follow ended. |
| `Arrives` | The same comes true once changes stop. |

Checked with four changes. Access can still be taken away between the last question
and the send; what goes out then was read while it was allowed. Waiting for a free
request slot comes before the first question, and is held by the gateway's own tests.

The controls are in
[follow.mjs](../../../../scripts/state-docs/probes/follow.mjs).
