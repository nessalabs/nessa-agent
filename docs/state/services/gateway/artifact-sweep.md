---
id: gateway-artifact-sweep
title: Sweep the files a stop left behind
kind: statechart
status: proposed
parent: gateway
summary: The sweep lists files, then what is being written, then the names in
  the database, and stops when another gateway owns the store, so it never
  removes a version's bytes.
sources:
  - design/features/gateway/artifact-store.md
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactSweep.tla
  config: tla/services/gateway/ArtifactSweep.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T08:23:46.618Z
  config: tla/services/gateway/ArtifactSweep.cfg
  modelDigest: d877746bb9806c90e4f88d5552b3baeb9d71fc17af19f1ac1ce2738b4715381c
  states: 1334
  held:
    - VersionHasBytes
    - SweepRemovesLeftovers
  broke: []
  unchecked: []
---
# Sweep the files a stop left behind

A gateway that stops between writing a version's bytes and recording it, or
between deleting an artifact and removing its files, leaves files no version
names. The sweep removes them when the store opens, beside writes that have
already begun.

```mermaid
stateDiagram-v2
    [*] --> Listed: directory read
    Listed --> Pinned: files being written read from memory
    Pinned --> Read: names read in a transaction of the owning gateway
    Pinned --> Refused: another gateway owns the store
    Read --> [*]: files neither pinned nor named removed
    Refused --> [*]
```

The order matters. A write pins its file's name before the file exists and
takes the pin away only after its transaction. A file that was listed and is
no longer pinned has therefore already been named or given up when the names
are read. A gateway that lost the store may still be running: its read of
the names is refused, so it cannot remove a file the new gateway wrote.

A write whose transaction has an unknown outcome keeps its pin for as long as
the gateway runs, because the transaction can still land. Every gateway of one
store must see one directory; a store whose gateways do not is not supported.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `VersionHasBytes` | Every version's bytes stay on disk, whatever a sweep removes. |
| `SweepRemovesLeftovers` | A sweep that ran to its end removed what an earlier stop had left. |

The negative controls are in
[artifact-store.mjs](../../../../scripts/state-docs/probes/artifact-store.mjs).
