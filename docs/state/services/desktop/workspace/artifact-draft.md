---
id: desktop-workspace-artifact-draft
title: Edit a document as a draft
kind: statechart
status: proposed
parent: desktop-workspace
summary: One owner, ArtifactDrafts, keeps the person's draft of a markdown
  artifact and is the only sender of its commits; a stale commit merges block by
  block with the newest version, and Keep mine replaces only the conflicting
  blocks.
sources:
  - design/features/desktop/chat-artifacts.md
  - src/desktop/workspace/model/artifact-merge.ts
  - src/desktop/workspace/model/artifact-draft.ts
  - src/desktop/workspace/application/artifact-drafts.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ArtifactDraft.tla
  config: tla/services/desktop/workspace/ArtifactDraft.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T08:07:12.620Z
  config: tla/services/desktop/workspace/ArtifactDraft.cfg
  modelDigest: 1fe2ab744c197eb7a1cd7c12897eda41679a16ec752f6cbf4a20d2f99617d71e
  states: 1119
  held:
    - DraftNeverDroppedSilently
    - NoSilentRebase
    - KeepMineOnlyConflicts
    - VersionCapHolds
    - CommitsOnlyChanges
  broke: []
  unchecked: []
---
# Edit a document as a draft

The person edits a markdown artifact in place. Their text is a draft kept by
one owner, `ArtifactDrafts`, keyed by (gateway, conversation, artifact). Only
the main window edits, so a draft has one writer; the view only reads it.
How a commit travels (autosave, a lost answer, retries) is
[Save a draft](artifact-draft-save.md).

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Editing: the person changes the text / draft built on the newest
    Editing --> Editing: typing
    Editing --> None: commit answered with a new version, no typing since
    Editing --> Editing: stale / clean block merge onto the newest
    Editing --> Conflict: stale / a block both sides changed differently
    Conflict --> Conflict: Keep mine or Take theirs on one block
    Conflict --> Editing: every conflicting block settled
    Editing --> Cap: version_limit_reached / the draft stays here
```

- **When it commits.** Done, closing the view, switching file, and every five
  minutes while the draft differs from the version it is built on. A draft
  equal to its base sends nothing. Done pressed while a commit is on its way
  waits for that answer and commits again if the text moved meanwhile. A draft
  held at the cap answers the cap again, never "unchanged", so the window
  never discards it as empty.
- **Built on what it committed.** After a commit lands, the next draft starts
  from the version it just wrote, even when the view still shows the older
  one, so the person never conflicts with their own edit.
- **Bytes.** The draft reads the newest version's text through the window's
  held-file reader and uploads through the conversation's staging
  (`stageFile`), with the artifact's own media type.
- **Stale merges, never replaces.** A stale answer never loads the newest
  over the draft. Blocks are the text between blank lines; a block only one
  side changed takes that side, deletions included; a block both sides
  changed differently is a conflict shown in place, holding the person's text
  until settled.
- **Keep mine.** It applies to that block only and sends `replace: true`; the
  gateway audits the blocks it overrides. The draft remembers the agent's
  text it kept over. On a later stale answer, where the base still holds that
  text and the person's draft still differs there, the block stays kept,
  even if the person edited it again meanwhile; where the agent changed it
  again it is a conflict again.
- **Blocks are found by their text.** The desktop has only texts, not block
  ids. Where one side deleted a block and changed the one beside it, the run
  is one change; typing anywhere in that run is a conflict for the person,
  never a silent merge. The model gives blocks fixed identities, so its agent
  never both deletes b1 and changes b2; the merge's property test covers that
  run.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `DraftNeverDroppedSilently` | Everything the person typed and did not drop by choice is in the draft or a version. |
| `NoSilentRebase` | A committed version changes a block only where the person typed over what it held, or as an audited replacement. |
| `KeepMineOnlyConflicts` | A replacement lists only conflicting blocks. |
| `VersionCapHolds` | No artifact goes past its version cap. |
| `CommitsOnlyChanges` | No commit makes a version equal to the one before. |

The negative controls are in
[artifact-draft.mjs](../../../../../scripts/state-docs/probes/artifact-draft.mjs).
Property tests in `artifact-merge.test.ts` and `artifact-drafts.test.ts`
replay random edits, agent versions and lost answers against the same rules.
[artifact-draft.mjs](../../../../../scripts/state-docs/replays/artifact-draft.mjs)
replays the model's simulated traces through `model/artifact-draft.ts` and
`model/artifact-merge.ts`, comparing the draft, its conflicts and every
version's text and `replace`; its control loads the newest over the draft
on stale and is caught.
