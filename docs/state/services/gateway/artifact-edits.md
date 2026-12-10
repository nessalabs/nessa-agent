---
id: gateway-artifact-edits
title: Writes to a document or page
kind: statechart
status: proposed
parent: gateway
summary: The gateway decides a write to a markdown or HTML artifact only from
  facts it owns, its newest version, its receipts and what the request asks;
  content is lost only through an explicit, audited replacement.
sources:
  - design/features/desktop/chat-artifacts.md
  - protocol/product/v1.json
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactEdits.tla
  config: tla/services/gateway/ArtifactEdits.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T06:17:59.727Z
  config: tla/services/gateway/ArtifactEdits.cfg
  modelDigest: 9d967a5636799b97692f12cb5ca180859a0d8302c9b16026e019b080ae783dc3
  states: 297
  held:
    - NewestKeepsAcceptedEdits
    - PatchFindsItsText
    - ReplacementAudited
  broke: []
  unchecked: []
---
# Writes to a document or page

A document (markdown) or page (HTML) changes in three ways, and the gateway
decides each from its own newest version, never from a claim of the caller
about which content it holds.

```mermaid
stateDiagram-v2
    [*] --> Newest: write asked, session lock taken
    Newest --> Patched: edit_artifact / each old text found exactly once, applied in order
    Newest --> EditRefused: edit_not_found, edit_ambiguous, not_a_document
    Newest --> Replaced: publish_file or artifact.revise with base = newest and replace / audited with the blocks it overrode
    Newest --> Revised: artifact.revise with base = newest and no other writer's blocks overridden
    Newest --> WholeRefused: stale_version, replace_required
    Patched --> [*]
    Replaced --> [*]
    Revised --> [*]
    EditRefused --> [*]
    WholeRefused --> [*]
```

- **A patch needs no base.** `edit_artifact {artifactId, edits: [{old, new}]}`
  touches only text it names, applied to the newest version in order; each
  `old` must occur exactly once in the text as it stands after the edits
  before it.
- **A whole write is a replacement.** Over an artifact whose newest version is
  markdown or HTML, `publish_file` needs `{artifactId, baseVersion}` equal to
  the newest and `replace: true`, whatever media type the new bytes declare.
  It is always audited as a replacement.
- **A person's revise.** `artifact.revise` must name the newest as its base;
  `replace` is sent only when the person kept their blocks over someone
  else's in a merge, and those blocks are audited.

Status: proposed. Every method and refusal here exists in the schema and is
answered `method_unavailable` until the gateway serves it.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NewestKeepsAcceptedEdits` | Every accepted change, deletions too, is in the newest version, unless a later write took it over knowingly. |
| `PatchFindsItsText` | A patch is applied only where each old text occurs exactly once. |
| `ReplacementAudited` | Every replacement lists the blocks it overrode. |

The negative controls are in
[artifact-edits.mjs](../../../../scripts/state-docs/probes/artifact-edits.mjs).
