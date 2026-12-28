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
  - src/desktop/workspace/adapters/gateway/artifact-comment-pages.ts
  - src/desktop/workspace/model/artifact-comment-pending.ts
  - src/desktop/workspace/adapters/gateway/artifacts-gateway.ts
  - packages/nessa-client/src/presentation/client-follows.ts
sourceRevision: "a046ad43880975379a8beac407a9d285dc70e03a"
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ArtifactView.tla
  config: tla/services/desktop/workspace/ArtifactView.cfg
modelCheck:
  sourceRevision: "a046ad43880975379a8beac407a9d285dc70e03a"
  checker: tlc-1.7.4
  date: 2026-12-22T20:21:10.099Z
  config: tla/services/desktop/workspace/ArtifactView.cfg
  modelDigest: 7657213f28bca1177c4c68872e2ef141a4c4ac4db2444350e6cccc8766e73726
  states: 651
  held:
    - NeverShowsOlderVersion
    - OldAnswerNeverOverwrites
    - EachPartKeepsItsOwnOrder
    - GoneIsDeleted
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
    [*] --> Reading: open / artifacts.listVersions, artifacts.listComments
    Reading --> Showing: an answer with a newer change number
    Showing --> Showing: a newer version or comment list applies
    Showing --> Showing: an older or equal change number is dropped
    Showing --> Reading: its follow tells a newer change / read again
    Showing --> Reading: it left its chat / followed by itself, read again
    Showing --> Gone: artifact_not_found
    Reading --> Gone: artifact_not_found
    Gone --> [*]: close
    Showing --> [*]: close
```

- **What it reads.** On open it asks `artifacts.listVersions` and
  `artifacts.listComments`; each answer carries the artifact's change number. The
  versions answer gives the newest version and, from the same read, every
  version an agent made for a comment thread (the thread's "Edited · vN"), so
  both apply or drop together under the version's change number. The gateway
  answers the versions a page at a time, and the client reads every page. The
  newest version and the change number are those of the last page. That is safe
  because a recorded version never changes and new ones only come at the end;
  the name and title on earlier pages can be older, and the view does not use
  them. What `artifacts.follow`
  tells is that something changed, and is only a reason to read again.
  One change number counts every version, comment, name and place of an
  artifact. Whatever kind it names, each part whose number is lower is
  read again, so a name changed and changed back is not missed. The first
  thing a follow tells is the number, after a lost connection as well. After a person's commit the draft owner's answer
  causes the same read.
- **Newer only, per part.** The view keeps one change number for the
  version it shows and another for the comment list it shows. An answer
  applies only when its number is higher than its own part's number. It is
  never compared with the other part's number: a comment list served before a
  newer version was shown is still newer than the comments the view shows,
  and applies. So a read answered before a later change never brings back an
  older version or older comments, and never holds back the other part.
- **One comment list is one change number.** `artifacts.listComments` answers a
  page at a time, and a thread's older replies come from `artifacts.listReplies`.
  The gateway adapter reads every page and every older reply before it
  answers the view; when any page carries a change number other than the
  first page's, the threads moved between pages and it starts again from the
  first page. After a few attempts that all see the threads move it answers
  unavailable, and the next change reads again. So the view only
  ever applies a whole list read at one change number.
- **A comment write only acknowledges.** The answer to `artifacts.addComment`,
  `artifacts.addReply` or `artifacts.resolveComment` is never merged into the list. When
  its change number is higher than the list's, the view reads the list
  again. Until then the rail shows what the person sent as a pending row,
  keyed by the write's request id; the row goes when a list at the
  acknowledged change number or later applies, or at once when the write is
  refused, whose reason shows under the composer. The rail trims the text
  and refuses blank text, text holding NUL, and text over the protocol's
  byte limit before it sends.
- **Leaving a chat is not removal.** When a chat no longer has the artifact, the
  follow through that chat ends: the artifact was deleted, or only taken out of
  that chat. The view follows the artifact by itself, which tells which.
- **Removal is final, for both parts.** Once the artifact is gone (a version
  read is refused `artifact_not_found` with and without the chat), nothing else applies to either part, and the view reads nothing more, until
  it closes.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NeverShowsOlderVersion` | While open, the view never shows an older version or older comments than it showed, and applies nothing after gone. |
| `OldAnswerNeverOverwrites` | Each part applies only an answer newer than its own last applied change number. |
| `EachPartKeepsItsOwnOrder` | An answer newer than its own part is never dropped because of the other part's number. |
| `GoneIsDeleted` | The view shows the artifact gone only when it was deleted. |

The model keeps the two parts' numbers apart exactly as
`applyArtifactNews` (`model/artifact-view.ts`) does; one control compares a
comments answer with the version part's number and is caught.
[artifact-view.mjs](../../../../../scripts/state-docs/replays/artifact-view.mjs)
replays the model's simulated traces through `applyArtifactNews`; its
control keeps one number for both parts and is caught.

The negative controls are in
[artifact-view.mjs](../../../../../scripts/state-docs/probes/artifact-view.mjs).
