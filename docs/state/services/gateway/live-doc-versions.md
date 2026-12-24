---
id: gateway-live-doc-versions
title: Versions and agent edits of a live document
kind: statechart
status: mixed
parent: gateway
summary: A version is a copy of the saved text at one place in the change log,
  owed in the same write as the change; the agent's edit is applied to the text
  as it is now and always gets a version of its own.
sourceRevision: "78b20be54aea906d040fe5e81d04371a14d04321"
sources:
  - design/features/gateway/live-docs.md
  - crates/nessa-docs-core/src/version_ledger.rs
  - crates/nessa-docs-core/src/edits.rs
  - crates/nessa-docs/src/application/session.rs
  - crates/nessa-docs/src/infrastructure/artifact_versions.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/LiveDocVersions.tla
  config: tla/services/gateway/LiveDocVersions.cfg
modelCheck:
  sourceRevision: "78b20be54aea906d040fe5e81d04371a14d04321"
  checker: tlc-1.7.4
  date: 2026-12-22T22:20:50.182Z
  config: tla/services/gateway/LiveDocVersions.cfg
  modelDigest: 7fcb8767b0c4644ddca1089ed53874cfebe20f5673491cae88fc798af56975c0
  states: 1649
  held:
    - EditSavedOnce
    - EditFindsItsText
    - VersionsAreSavedCopies
    - AgentVersionIsItsEdit
    - AnsweredHasVersion
    - OwedCanBeMade
  broke: []
  unchecked: []
---
# Versions and agent edits of a live document

The change log and the artifact store commit separately. A version is
therefore first **owed**, in the same write as the change that asked for it,
and then made. One chart follows one owed version:

```mermaid
stateDiagram-v2
    [*] --> Owed: Done, last writer left, five minutes, an agent's edit
    Owed --> Asked: the oldest owed goes first
    Asked --> Made: recorded or unchanged
    Asked --> Capped: someone else took the last version / version_limit_reached
    Asked --> Owed: no answer / asked again for the same place
    Asked --> [*]: artifact gone
    Made --> [*]: the log forgets it
    Capped --> [*]: the typing is in no version again
```

An agent's `edit_artifact` follows this chart:

```mermaid
stateDiagram-v2
    [*] --> Deciding: asked with a request id
    Deciding --> Answered: the log holds this request / its first answer
    Deciding --> Refused: text missing or not unique, thread gone, version_limit_reached
    Deciding --> Saving: every edit found in the text as it is now
    Saving --> Owed: saved with its version owed
    Saving --> Deciding: no answer, asked again
    Owed --> Answered: version made
    Owed --> Answered: someone else took the last version / saved, but in no version
    Answered --> [*]
    Refused --> [*]
```

- **One place, one version.** The artifact store settles a place in the log
  once. A call for that place again, or for an earlier one, changes nothing.
  Text equal to the newest version makes no version. An emptied document is
  kept as one empty line, because the store takes no empty file.
- **People's typing gets its own version first.** If people typed since the
  last version, the edit's write owes two versions: theirs, then the agent's.
  So the agent's version shows exactly what the agent changed.
- **The receipt is the log entry.** The request id is saved with the change,
  so an edit asked again after a lost answer is never applied twice.
- **A saved copy waits.** Old changes are replaced by a saved copy of the text
  only when no version is owed, so an owed version can always be rebuilt. The
  copy keeps who typed since the last version, and when they started.
- **A whole document** follows [its own page](live-doc-whole.md).
- **A version someone else published** is taken before the next change is
  accepted, when everything in the log is in a version. The windows open then
  join again. When people have typed since the last version, their text
  becomes the version after it, so both are kept. Every save of a Markdown
  document goes through its session now; this rule keeps both texts should a
  write ever reach the store another way.
- **At the version cap, or with no storage left for it,** an agent's edit is
  refused before it changes anything. People go on typing: their text is saved in the log and
  `version_limit_reached` is the answer to Done. What happens when someone else takes the
  last version is on [its own page](live-doc-cap.md).

## Rules the model checks

| Rule | Meaning |
|---|---|
| `EditSavedOnce` | However often it is asked, the edit is saved once. |
| `EditFindsItsText` | The edit is saved only while the text it names is there. |
| `VersionsAreSavedCopies` | A version is the text at its place in the log, and later versions come from later places. |
| `AgentVersionIsItsEdit` | The agent's version adds its edit and nothing else. |
| `AnsweredHasVersion` | An edit the agent was told is done is in a version. |
| `OwedCanBeMade` | No saved copy went past a version still owed. |

The model has one agent request, two typed changes (one takes away the text the
edit looks for) and one restart. The negative controls are in
[live-doc.mjs](../../../../scripts/state-docs/probes/live-doc.mjs).
