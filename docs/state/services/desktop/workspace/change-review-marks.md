---
id: desktop-workspace-change-review-marks
title: Mark files of a change reviewed
kind: statechart
status: implemented
parent: desktop-workspace
summary: A reviewed mark is kept per device by (gateway, root, path, blob), so a
  file counts as reviewed only at the contents that were marked, in the
  repository they were marked in.
sources:
  - src/desktop/workspace/model/changes.ts
  - src/desktop/workspace/model/changes.test.ts
  - docs/state/tla/services/desktop/workspace/ChangeReviewMarks.tla
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ChangeReviewMarks.tla
  config: tla/services/desktop/workspace/ChangeReviewMarks.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T10:09:05.010Z
  config: tla/services/desktop/workspace/ChangeReviewMarks.cfg
  modelDigest: a5cbc430a3aa54c427715538929183c7f11e27bc5c5b9ab2feb15f2b2bf9e4b9
  states: 404
  held:
    - MarkIsForItsDiff
  broke: []
  unchecked: []
---
# Mark files of a change reviewed

Every file in the Changes view has a Reviewed checkbox, the same in Overview,
Guide and Diff. The counter beside the modes is terse ("2/6"); its tooltip
says it in words. [#1570](https://github.com/nessalabs/nessa-agent/issues/1570) built it: the key is
`reviewMark` in [`model/changes.ts`](../../../../../src/desktop/workspace/model/changes.ts),
the storage [`review-marks-storage.ts`](../../../../../src/desktop/adapters/review-marks-storage.ts). The listing marks are counted against is the one
[the changes store](change-versions.md) shows.

## What a mark is

A mark is `(gateway, root, path, oldBlob, newBlob)`, with `largeStamp`
(size and modification time) standing in for `newBlob` for an untracked file
too large to hash. That is the diff the person looked at: which file, both
sides, in which repository. A file shows not reviewed again when:

- its working-tree side changes, even if it later changes back to contents
  that were never marked;
- the base side changes, after a fetch or a rebase moves the merge base, even
  though the working tree did not;
- the conversation's folder moves to another repository, even when a file
  there has the same path and the same contents.

Marks are a fact of this device. The workspace store has no per-device
storage for UI facts, so one adapter keeps them
(`src/desktop/adapters/review-marks-storage.ts`): local storage, at most
5,000 marks with the oldest dropped first, and other windows kept in step
through the `storage` event. The counter is the shown listing's files that
are reviewed, over its files.

```mermaid
stateDiagram-v2
    [*] --> NotReviewed
    NotReviewed --> Reviewed: tick / keep (gateway, root, path, oldBlob, newBlob)
    Reviewed --> NotReviewed: untick / remove that mark
    Reviewed --> NotReviewed: listing shows another side for the path
    Reviewed --> NotReviewed: folder moves to another repository
    NotReviewed --> Reviewed: listing shows a diff that was marked
```

## Rules the model checks

[`ChangeReviewMarks.tla`](../../../tla/services/desktop/workspace/ChangeReviewMarks.tla)
models two repositories whose one file starts with the same contents, edits
that can be undone, the base moving, the folder moving once, the listing
applied at any time, and ticking and unticking.

| Rule | Meaning |
|---|---|
| `MarkIsForItsDiff` | A file counts as reviewed only if that repository's file was marked with the diff shown: the same base side and the same working-tree side. |

With the right key, a mark is the diff itself, so the marks and the ghost
record of what was marked are the same set and the rule holds by
construction. It says something only under its controls: each wrong key
breaks it.

| Control | Breaks |
|---|---|
| Count marks by path alone | `MarkIsForItsDiff` |
| Key marks by the working-tree side alone | `MarkIsForItsDiff` |
| Key marks without the repository | `MarkIsForItsDiff` |

The controls are in
[`scripts/state-docs/probes/chat-details.mjs`](../../../../../scripts/state-docs/probes/chat-details.mjs).
The storage cap and cross-window sync are outside the model.

## Model coverage

Disposition: direct model, implemented.
[`changes.test.ts`](../../../../../src/desktop/workspace/model/changes.test.ts)
replays ticks, edits, base moves and a folder move, and runs the three
controls against other keys.
