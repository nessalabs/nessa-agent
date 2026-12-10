---
id: desktop-workspace-artifact-view
title: Show an artifact in the focus view
kind: statechart
status: proposed
parent: desktop-workspace
summary: The artifact focus view only reads; it applies a version or a comment
  list only when its change number is newer than the one that part shows, and
  the artifact's removal is final for both parts.
sources:
  - design/features/desktop/chat-artifacts.md
  - src/desktop/workspace/model/artifact-view.ts
  - src/desktop/workspace/ui/artifacts/use-artifact.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ArtifactView.tla
  config: tla/services/desktop/workspace/ArtifactView.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T08:04:08.943Z
  config: tla/services/desktop/workspace/ArtifactView.cfg
  modelDigest: 35564a45b12fdcafc6171ab0d63d438a7d36bf4ec6db194646ab7fd426f74e01
  states: 874
  held:
    - NeverShowsOlderVersion
    - OldAnswerNeverOverwrites
    - EachPartKeepsItsOwnOrder
  broke: []
  unchecked: []
---
# Show an artifact in the focus view

An artifact opens in the window's focus view, alone with its chat beside it
or as the active file in Outputs. The view only reads: it never sends a
commit and owns no request number. Commits belong to the draft owner
([Edit a document as a draft](artifact-draft.md)).

```mermaid
stateDiagram-v2
    [*] --> Reading: open / artifact.get, artifact.comments
    Reading --> Showing: an answer with a newer change number
    Showing --> Showing: a newer version or comment list applies
    Showing --> Showing: an older or equal change number is dropped
    Showing --> Reading: artifact.changed names a newer change / read again
    Showing --> Gone: artifact.changed unpublished, or artifact_not_found
    Reading --> Gone: artifact_not_found
    Gone --> [*]: close
    Showing --> [*]: close
```

- **What it reads.** On open it asks `artifact.get` and `artifact.comments`;
  each answer carries the artifact's change number. The `artifact.changed`
  stream event says a newer version or comment change exists and is only a
  reason to read again; after a person's commit the draft owner's answer
  causes the same read.
- **Newer only, per part.** The view keeps one change number for the
  version it shows and another for the comment list it shows. An answer
  applies only when its number is higher than its own part's number. It is
  never compared with the other part's number: a comment list served before a
  newer version was shown is still newer than the comments the view shows,
  and applies. So a read answered before a later change never brings back an
  older version or older comments, and never holds back the other part.
- **Removal is final, for both parts.** Once the artifact is gone (the event
  says `unpublished`, or a version read is refused `artifact_not_found`),
  nothing else applies to either part, and the view reads nothing more, until
  it closes.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NeverShowsOlderVersion` | While open, the view never shows an older version or older comments than it showed, and applies nothing after gone. |
| `OldAnswerNeverOverwrites` | Each part applies only an answer newer than its own last applied change number. |
| `EachPartKeepsItsOwnOrder` | An answer newer than its own part is never dropped because of the other part's number. |

The model keeps the two parts' numbers apart exactly as
`applyArtifactNews` (`model/artifact-view.ts`) does; one control compares a
comments answer with the version part's number and is caught.
[artifact-view.mjs](../../../../../scripts/state-docs/replays/artifact-view.mjs)
replays the model's simulated traces through `applyArtifactNews`; its
control keeps one number for both parts and is caught.

The negative controls are in
[artifact-view.mjs](../../../../../scripts/state-docs/probes/artifact-view.mjs).
