---
id: gateway-artifact-edits
title: Writes to a document or page
kind: statechart
status: implemented
parent: gateway
summary: The gateway decides a write to a markdown or HTML artifact only from
  facts it owns, its newest version, its receipts and what the request asks;
  content is lost only through an explicit, audited replacement.
sources:
  - crates/nessa-agent-ports/src/agent_execution/sessions/artifacts.rs
  - crates/nessa-conversation/src/application/service/publishing/artifacts.rs
  - crates/nessa-conversation/src/application/service/publishing/publish_file.rs
  - crates/nessa-conversation/src/application/service/publishing/live_documents.rs
  - crates/nessa-docs-core/src/edits.rs
  - design/features/desktop/chat-artifacts.md
  - protocol/product/v1.json
sourceRevision: "19cbb9efa1e987212d6402bfc7a1f079d4de0e21"
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactEdits.tla
  config: tla/services/gateway/ArtifactEdits.cfg
modelCheck:
  sourceRevision: "b96fca371f06f3aaeb106f894a5dc00ec487ebc7"
  checker: tlc-1.7.4
  date: 2026-12-22T14:01:09.276Z
  config: tla/services/gateway/ArtifactEdits.cfg
  modelDigest: bb28bba3e874d59037fef55fedbd10dc30e005a0a92a0c622195b45653462473
  states: 297
  held:
    - NewestKeepsAcceptedEdits
    - PatchFindsItsText
    - ReplacementAudited
  broke: []
  unchecked: []
---
# Writes to a document or page

A Markdown document is a live document: these three writes go through its live
text, where people may be typing, and
[Save a whole document into a live one](live-doc-whole.md) owns how they are
decided there. This page owns the rules both share, and how an HTML page's
write is decided in the artifact store.

A document (markdown) or page (HTML) changes in three ways, and the gateway
decides each from its own newest version, never from a claim of the caller
about which content it holds.

```mermaid
stateDiagram-v2
    [*] --> Newest: write asked, session lock taken
    Newest --> Patched: edit_artifact / each old text found exactly once, applied in order
    Newest --> EditRefused: edit_not_found, edit_ambiguous, not_a_document
    Newest --> Replaced: publish_file or artifacts.addVersion with base = newest and replace / audited with the blocks it overrode
    Newest --> Revised: artifacts.addVersion with base = newest and no other writer's blocks overridden
    Newest --> WholeRefused: revision_moved, replace_required
    Patched --> [*]
    Replaced --> [*]
    Revised --> [*]
    EditRefused --> [*]
    WholeRefused --> [*]
```

- **A patch needs no base.** `edit_artifact {artifactId, edits: [{old, new}]}`
  touches only text it names, applied in order to a Markdown document's live
  text or an HTML page's newest version; each
  `old` must occur exactly once in the text as it stands after the edits
  before it.
- **A whole write is a replacement.** Over an artifact whose newest version is
  markdown or HTML, `publish_file` needs `{artifactId, ifVersion}` equal to
  the newest and `replace: true`, whatever type the file's extension gives it.
  A file of another type over a Markdown document is `not_a_document`: it
  would take the text away from whoever is typing in it.
  It is always audited as a replacement.
- **A person's revise.** `artifacts.addVersion`, a person's or an app's for them, must name the newest as its base;
  `replace` is sent only when the person kept their blocks over someone
  else's in a merge, and those blocks are audited.
- **An app's save makes a new artifacts.** `artifacts.create` from an installed
  app's own session records version 1 of a new name in a chat it has just
  started in a project (`ArtifactSource::App`, the person as actor).
  It never writes over a version, so none of the rules above is asked of it;
  a later version is a revise, by the person or by an app for them, or the
  agent's write.

Status: built. One chat's writes (publish, edit, revise) take turns: each
holds the chat's publish slot from reading the newest version to answering.
An edit of an HTML page applies its edits to the newest version's bytes and
writes the result as a patch `from` that version; the store refuses it if the
newest is no longer that version (`revision_moved`).
A document larger than 8 MiB (`artifact.document_bytes`) is not read: an
agent's edit or replacement is refused `too_large`, a person's replacing
revise `invalid_request`. At most 64 edits go in one call
(`artifact.edits`). A replacement's audit is the list of the base's
blank-line-separated blocks that the new bytes do not keep at the same place,
saved on the record as `replaced`; past 4,096 entries the list ends with
`u32::MAX`, meaning every later block. A replace over a plain output records
no audit. Whether a write is to a document is read from the newest version of
the artifact it names, never from the new bytes or the file's name. The same
unchanged document published again, by the same lease, turn and person, is
answered with its newest version and is not refused. A revise is answered from its receipt first; an HTML page's
receipt outlives the page, a Markdown document's goes with it. After a revise is decided, its upload's hold is let
go of when nothing of the chat names that file, decided and let go under the
session lock; an upload for an artifact the chat no longer lists, or for a
chat that cannot be loaded, stays held until the chat lets go of its files.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NewestKeepsAcceptedEdits` | Every accepted change, deletions too, is in the newest version, unless a later write took it over knowingly. |
| `PatchFindsItsText` | A patch is applied only where each old text occurs exactly once. |
| `ReplacementAudited` | Every replacement lists the blocks it overrode. |

The negative controls are in
[artifact-edits.mjs](../../../../scripts/state-docs/probes/artifact-edits.mjs).
