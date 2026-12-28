---
id: gateway-artifact-store
title: Keep an artifact's versions and their bytes together
kind: statechart
status: proposed
parent: gateway
summary: A version's bytes are written under a name of their own before one
  transaction records the version, so a stop between the two leaves a file to
  sweep and never a version without its bytes.
sources:
  - design/features/gateway/artifact-store.md
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactStore.tla
  config: tla/services/gateway/ArtifactStore.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T08:58:46.060Z
  config: tla/services/gateway/ArtifactStore.cfg
  modelDigest: 5bcad907fa166e7983f0bb09448e4dfcb84f45ac6bd3c645f09b99f13ea668f4
  states: 799
  held:
    - VersionHasBytes
    - OneVersionPerRequest
    - NoneOverwritten
    - DeletedStaysDeleted
    - NoStrayBytes
  broke: []
  unchecked: []
---
# Keep an artifact's versions and their bytes together

The artifact store owns an artifact: its versions, their bytes, the chats it
is linked to and what each request was answered. The rows are in the store's
database and the bytes are files beside it. No transaction covers both, so
the order of the steps does.

```mermaid
stateDiagram-v2
    [*] --> Pinned: write asked
    Pinned --> OnDisk: bytes flushed under a new name
    OnDisk --> Recorded: transaction adds the version and its receipt
    OnDisk --> Spare: receipt found / deleted / newer version / refused
    Spare --> [*]: its file removed
    Recorded --> Dropped: artifact deleted, its files kept as owed
    Dropped --> [*]: files removed, now or by a later deletion or start
    OnDisk --> Stray: gateway stops / outcome unknown
    Spare --> Stray: gateway stops
    Stray --> [*]: sweep at the next start
```

- A file's name is random and used by one write only. No later version can
  come to name a file that something else decided to remove.
- One transaction reads the receipt, then the artifact, then the newest
  version, and adds the version with its receipt. The same request again gets
  the first answer.
- When the database does not say whether a transaction was made, the file
  stays. Only the names read at the next start can tell.
- A deletion keeps the names of its files as owed in the same transaction and
  removes them after it. A stop, or an answer that was lost, leaves them owed.
  The next deletion, or the next start, removes them.
- What a stop leaves of a write on disk is removed by
  [the sweep](artifact-sweep.md).

## Rules the model checks

| Rule | Meaning |
|---|---|
| `VersionHasBytes` | Every version's bytes are on disk. |
| `OneVersionPerRequest` | A request makes one version however often it is sent, and its answers name that version. |
| `NoneOverwritten` | A version whose writer named a base is built on the one just before it. |
| `DeletedStaysDeleted` | No write adds a version to a deleted artifact. |
| `NoStrayBytes` | A file no version names is being written or removed, or was left for the sweep. |

The negative controls are in
[artifact-store.mjs](../../../../scripts/state-docs/probes/artifact-store.mjs).
