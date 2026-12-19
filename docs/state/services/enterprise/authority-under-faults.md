---
id: enterprise-authority-under-faults
title: "Judge an authority's answers while it is paused, refusing writes or raced"
kind: statechart
status: proposed
parent: enterprise
summary: "The stress harness sends organization calls to a served authority that
  it pauses, whose store it makes refuse writes, and on which several writers
  race one revision. A writer that gives up never learns whether its change
  committed, so the harness counts those answers as unknown and checks the audit
  log against what it saw plus what it could not see."
sources:
  - docs/state/tla/services/enterprise/AuthorityUnderFaults.tla
  - docs/design/enterprise-layer/contracts.md
  - verification/eval/src/enterprise.ts
  - crates/nessa-enterprise/src/infrastructure/served/eval_records.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/AuthorityUnderFaults.tla
  config: tla/services/enterprise/AuthorityUnderFaults.cfg
  steps:
    Init: "The record is new, the authority runs and the store can write."
    Send: "A writer reads a revision the record has had and sends a change that
      expects it; two writers that read the same one race."
    Take: "The running authority takes one queued request and the store decides it:
      commit when the expected revision is current, conflict otherwise, nothing
      while it is unavailable."
    GiveUp: "A writer stops waiting; its request stays queued and is still decided."
    Pause: "The harness pauses the authority; requests wait on its socket."
    Resume: "The harness lets the authority run again."
    StoreDown: "The harness makes the store refuse every write."
    StoreUp: "The store writes again."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T09:06:27.394Z
  config: tla/services/enterprise/AuthorityUnderFaults.cfg
  modelDigest: 26b2f068cac7cc96db13589b0194583a07eafccda71ab79260ebbbc2544f0a50
  states: 292
  held:
    - TypeOK
    - AnswersMatchAudit
    - RefusalsWroteNothing
    - OneWinnerPerRevision
    - RevisionIsCommitCount
    - Witness
  broke: []
  unchecked: []
---
# Judge an authority's answers while it is paused, refusing writes or raced

The enterprise stress harness (ENT-8) runs an authority as a world process and
calls it the way an organization gateway does. Its chaos hooks pause the
process, make the store answer `unavailable`, issue views dated past their
max age and fire several writers at one revision. Afterwards it checks that every answer
the authority gave is true of its audit log.

The hard part is the answer nobody saw. A paused authority keeps a request on
its socket. The writer gives up and reports nothing back, but the authority
takes the request when it runs again, and the change can commit. So "no
answer" is not "nothing changed".

## Who owns what

- **The store** owns the revision and the audit log, and writes both in one
  step.
- **The writer** owns the revision it expects and the answer it saw.
- **The world** owns the pause (`world.faults`); **the harness** owns the
  store fault, and both only read the rest.

## A writer's answer

```mermaid
stateDiagram-v2
    [*] --> Waiting: send, expecting revision r
    Waiting --> Committed: taken while r is current
    Waiting --> Conflict: taken after another writer moved r
    Waiting --> Unavailable: taken while the store refuses
    Waiting --> Lost: the writer gives up
    Lost --> Lost: taken later; may still commit
```

## Rules

- `AnswersMatchAudit`: every commit a writer saw is in the log, and the log
  holds no more commits than those plus the answers nobody saw.
- `RefusalsWroteNothing`: a conflict or an unavailable answer left no entry.
- `OneWinnerPerRevision`: of writers that expected one revision, at most one
  committed.
- `RevisionIsCommitCount`: the revision is the number of commits, so it never
  goes down.

## What the model shows

- **A lost answer can still commit.** Counting it as "no change" breaks the
  audit check on the first late commit.
- **The store, not the writer, decides a race.** If the store did not compare
  the expected revision, two racing writers would both commit.
- **Unavailable means nothing written.** A store that wrote and then answered
  `unavailable` would leave an entry behind a refusal.

## Bounded rule model

Two writers, each sending one change, and at most two commits. The
authority may pause, resume, lose its store and get it back at any time.

The model does not cover an authority restart. The in-memory stand-in forgets
everything when it restarts, so every answer carries the boot id of the run
that gave it, and the harness checks answers only against that run's log. E1's durable
stores make a restart keep the log.

The harness judges one winner per revision by the commits writers saw
answered. A late commit from a writer who gave up is not in that count; the
audit bound in `AnswersMatchAudit` catches it instead.

## Negative controls and witnesses

`scripts/state-docs/probes/authority-under-faults.mjs` turns off one guard at
a time.

| Probe | Expected to break |
| --- | --- |
| The store commits whatever revision a change expects | `OneWinnerPerRevision` |
| An unavailable store writes the change and answers unavailable | `RefusalsWroteNothing` |
| The harness counts a lost answer as "nothing changed" | `AnswersMatchAudit` |
| Witness: a request a writer gave up on commits later | `Witness` |
| Witness: one racing writer commits and the other conflicts | `Witness` |
| Witness: the store answers unavailable | `Witness` |
