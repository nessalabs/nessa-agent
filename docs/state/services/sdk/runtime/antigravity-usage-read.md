---
id: sdk-runtime-antigravity-usage-read
title: "One agy usage read per account, shared by the turns waiting on it"
kind: statechart
status: proposed
parent: sdk-runtime
summary: "A turn that failed with agy's limit text joins the account's usage
  read in flight or starts one. Stopping a waiting turn detaches it, and the
  read is killed only when its last waiter left; an answer or a failure settles
  every turn still waiting, and nothing is kept after it."
sources:
  - docs/state/tla/services/sdk/AntigravityUsageRead.tla
  - docs/state/services/sdk/runtime/antigravity-usage-limits.md
  - design/features/agents/antigravity.md
diagramLinks: {}
model:
  spec: tla/services/sdk/AntigravityUsageRead.tla
  config: tla/services/sdk/AntigravityUsageRead.cfg
  steps:
    Fail: "A turn fails with agy's limit text and waits on the account's read,
      joining the one in flight or starting one."
    Cancel: "The person stops a waiting turn; the read is killed only if no other
      turn waits on it."
    Answer: "The read answers, and every turn on it gets the buckets."
    ReadFails: "The read fails or times out, and every turn on it is an Unknown limit."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-07T12:49:14.059Z
  config: tla/services/sdk/AntigravityUsageRead.cfg
  modelDigest: 38f67c9b020aa07965a32bdb2fcd4dfc109395ceaa602a7c4c04680a730616b1
  states: 221
  held:
    - TypeOK
    - OneReadInFlight
    - ReadsBounded
    - NoCollateral
    - AnsweredWereWaiting
    - Witness
    - WaitersSettle
  broke: []
  unchecked: []
---
# One agy usage read per account

[An Antigravity usage limit](antigravity-usage-limits.md) decides the reset
from one `agy usage --output-format json` read. Each read refreshes the quota
summary at Google, so chats on the same account that hit the limit together
share one read. The account is the agent's launch environment (`HOME`), so the
usage port keys the read in flight by it and keeps nothing once it settles.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Started: a turn fails with agy's limit text and no read is in flight
    Idle --> Joined: a turn fails with agy's limit text while a read is in flight
    Started --> Settled: the read answers or fails
    Joined --> Settled: the read answers or fails
    Started --> Detached: the person stops the turn (the read goes on for the others, or is killed if none)
    Joined --> Detached: the person stops the turn
    Settled --> [*]
    Detached --> [*]
```

## Rules

- **One read in flight per account.** A turn that needs the read while one is
  in flight joins it.
- **Stopping a turn detaches it.** Its answer is dropped; the read is killed
  only when its last waiter left, so stopping one chat never turns another
  chat's limit Unknown.
- **A read settles everyone on it.** An answer hands every waiting turn the
  same buckets; a failure or the 10 s bound makes every waiting turn Unknown.
- **Nothing is kept.** The next limit after a read settled starts a new read.

## Model

`AntigravityUsageRead.tla` runs three turns on one account.

| Rule | Meaning |
| --- | --- |
| `OneReadInFlight` | At most one read in flight for the account |
| `ReadsBounded` | Never more reads than limits |
| `NoCollateral` | Stopping one turn never takes the read from another |
| `AnsweredWereWaiting` | Only a turn still waiting is on the read |
| `WaitersSettle` | Every waiting turn is settled |

Negative controls (`scripts/state-docs/probes/antigravity-limit.mjs`): a
second read started beside one in flight, a stopped turn left on the read, and
a stop that kills the read for everyone each break the rule named above.
