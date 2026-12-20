---
id: enterprise-visitor-end-race
title: "Sweep and gate visitor sessions without racing writers"
kind: statechart
status: proposed
parent: enterprise
summary: "A visitor session ends once, with the cause the sweep read, when its
  enterprise view or offer disappears. Writers update the fact before waking the
  sweep; the sweep holds the roster lock while checking live sessions; the gate
  checks both calls and pushes without recording an end; and a refresh never
  moves a session onto a newer offer revision."
sources:
  - docs/state/tla/services/enterprise/VisitorEndRace.tla
  - docs/design/enterprise-layer/contracts.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/VisitorEndRace.tla
  config: tla/services/enterprise/VisitorEndRace.cfg
  steps:
    WriteBegin: "A fact writer (view, withdraw, or share) begins updating the shared fact."
    WriteEnd: "The writer commits the fact and wakes the sweep."
    Hold: "An admission holds the roster lock before committing a new session."
    Admit: "Admission inserts a live visitor session for the dialed offer revision."
    Refresh: "A live session refreshes its statement while keeping its original
      dialed revision."
    Close: "The visitor closes the connection cleanly."
    SweepRead: "The sweep reads the current facts under the roster lock."
    SweepEnd: "The sweep ends a session whose facts no longer hold and records the
      cause once."
    Act: "A call or push runs through the gate against the current facts."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-20T00:51:54.727Z
  config: tla/services/enterprise/VisitorEndRace.cfg
  modelDigest: c9970e9dd55289ef1196add5e4b4c81d1a54f086b79e40b715d93cecfd26e3c3
  states: 771
  held:
    - TypeOK
    - NoActOnRemovedFact
    - NoSessionPastSweep
    - EndedOnce
    - NoRescue
    - RecordedCauseWasRead
    - Witness
  broke: []
  unchecked: []
---
# Sweep and gate visitor sessions without racing writers

This page refines the visitor session lifecycle around the concurrency boundary
between fact writers (`ViewCache`, `OfferLedger`), admission, the sweep, and
the per-frame gate.

## Who owns what

- **Fact writers**: commit the new view or offer ledger state first, then wake
  the sweep.
- **Visitor roster & sweep**: serialize admission and sweep under the roster
  lock and record each session's end at most once, naming the cause read by the
  sweep.
- **Per-frame gate**: refuses calls and pushes whenever the underlying facts no
  longer hold, without itself recording a duplicate session end.

## State flow

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Live: Admit(d) with valid view and offer
    Live --> Live: Refresh (keeps original dialed revision)
    Live --> Ended: Close or SweepEnd (recorded once)
```
