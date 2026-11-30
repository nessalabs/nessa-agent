---
id: desktop-workspace-change-review-marks
title: Mark files of a change reviewed
kind: statechart
status: proposed
parent: desktop-workspace
summary: A reviewed mark is kept per device by (gateway, root, path, blob), so a
  file counts as reviewed only at the contents that were marked, in the
  repository they were marked in.
sources:
  - docs/state/tla/services/desktop/workspace/ChangeReviewMarks.tla
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ChangeReviewMarks.tla
  config: tla/services/desktop/workspace/ChangeReviewMarks.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T09:14:54.046Z
  config: tla/services/desktop/workspace/ChangeReviewMarks.cfg
  modelDigest: 84f4f0aed5dea6e60fe100e4c9fee9390ba7579f00302b00d50ed681d6b75e31
  states: 156
  held:
    - MarkIsForItsBlob
  broke: []
  unchecked: []
---
# Mark files of a change reviewed

Every file in the Changes view has a Reviewed checkbox, the same in Overview,
Guide and Diff. The counter beside the modes is terse ("2/6"); its tooltip
says it in words. Status is proposed: [#1570](https://github.com/nessalabs/nessa-agent/issues/1570)
builds it. The listing marks are counted against is the one
[the changes store](change-versions.md) shows.

## What a mark is

A mark is `(gateway, root, path, newBlob ?? oldBlob)`: which file, at which
contents, in which repository. A file whose contents change after it was
marked shows not reviewed, and the conversation's folder moving to another
repository never carries marks across, even when a file there has the same
path and the same contents.

Marks are a fact of this device. The workspace store has no per-device
storage for UI facts, so one adapter keeps them
(`src/desktop/adapters/review-marks-storage.ts`): local storage, at most
5,000 marks with the oldest dropped first, and other windows kept in step
through the `storage` event. The counter is the shown listing's files that
are reviewed, over its files.

```mermaid
stateDiagram-v2
    [*] --> NotReviewed
    NotReviewed --> Reviewed: tick / keep (gateway, root, path, blob)
    Reviewed --> NotReviewed: untick / remove that mark
    Reviewed --> NotReviewed: listing shows another blob for the path
    Reviewed --> NotReviewed: folder moves to another repository
    NotReviewed --> Reviewed: listing shows a blob that was marked
```

## Rules the model checks

[`ChangeReviewMarks.tla`](../../../tla/services/desktop/workspace/ChangeReviewMarks.tla)
models two repositories whose one file starts with the same contents, edits,
the folder moving once, the listing applied at any time, and ticking and
unticking.

| Rule | Meaning |
|---|---|
| `MarkIsForItsBlob` | A file counts as reviewed only if that repository's file was marked at the contents shown. |

| Control | Breaks |
|---|---|
| Count marks by path alone | `MarkIsForItsBlob` |
| Key marks without the repository | `MarkIsForItsBlob` |

Both controls are in
[`scripts/state-docs/probes/chat-details.mjs`](../../../../../scripts/state-docs/probes/chat-details.mjs).
The storage cap and cross-window sync are outside the model.

## Model coverage

Disposition: direct model, proposed.
