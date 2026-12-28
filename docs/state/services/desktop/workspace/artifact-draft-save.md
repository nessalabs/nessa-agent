---
id: desktop-workspace-artifact-draft-save
title: Save a draft
kind: statechart
status: proposed
parent: desktop-workspace
summary: Every change to a draft is written to this device at once; a commit
  whose answer is lost is sent again with the same request id only for the same
  bytes on the same base, and nothing typed is dropped on any answer.
sources:
  - src/desktop/workspace/application/artifact-drafts.ts
  - src/desktop/workspace/adapters/storage/artifact-draft-store.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ArtifactDraftSave.tla
  config: tla/services/desktop/workspace/ArtifactDraftSave.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T07:35:33.591Z
  config: tla/services/desktop/workspace/ArtifactDraftSave.cfg
  modelDigest: 058d74a5f782a492c0205092b12b8ff5afd044f6da8b1af645dde1d9e66f29ae
  states: 760
  held:
    - DraftNeverDroppedSilently
  broke: []
  unchecked: []
---
# Save a draft

```mermaid
stateDiagram-v2
    [*] --> Editing: first change, autosaved
    Editing --> Committing: Done, close, switch, five minutes
    Committing --> [*]: committed, no typing since
    Committing --> Editing: committed with typing since / built on the new version
    Committing --> Editing: stale / merged
    Committing --> Failed: no answer
    Failed --> Committing: commit again / same request id only for the same bytes and base
    Committing --> Cap: version_limit_reached
```

- **Autosave.** Every change is written at once: on the desktop to a file the
  host keeps, in a browser to IndexedDB. A failed write keeps the draft in
  memory and the view says "Not saved on this device"; the next change writes
  again.
- **Lost answers.** "No answer" covers both a request that never arrived and
  one decided whose answer was lost. Sending again reuses the request id only
  when the bytes, the base and `replace` are the same, so the gateway's
  receipt answers it; anything else is a new request. A draft restored after
  a restart with a commit on its way is restored as failed.
- **Typing goes on.** The person types while a commit is on its way; a
  committed answer then moves the draft onto the new version instead of
  clearing it.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `DraftNeverDroppedSilently` | Typing not typed over is in the autosave, in memory with "Not saved" showing, or in a version. |

The negative controls are in
[artifact-draft.mjs](../../../../../scripts/state-docs/probes/artifact-draft.mjs).
