---
id: gateway-live-doc-whole
title: Save a whole document into a live one
kind: statechart
status: mixed
parent: gateway
summary: A whole document replaces the live text only while that is still the
  text its writer read; typing in the way is made a version first, so whoever is
  refused can read it.
sourceRevision: "78b20be54aea906d040fe5e81d04371a14d04321"
sources:
  - design/features/gateway/live-docs.md
  - crates/nessa-docs/src/application/host.rs
  - crates/nessa-docs/src/application/session.rs
  - crates/nessa-docs/src/application/service.rs
  - crates/nessa-docs/src/infrastructure/artifact_versions.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/LiveDocWhole.tla
  config: tla/services/gateway/LiveDocWhole.cfg
modelCheck:
  sourceRevision: "78b20be54aea906d040fe5e81d04371a14d04321"
  checker: tlc-1.7.4
  date: 2026-12-22T22:21:30.235Z
  config: tla/services/gateway/LiveDocWhole.cfg
  modelDigest: 44eeb559b3b91640e76a66f77f0aed675b149265697de61574824e100faf6874
  states: 1287
  held:
    - WholeSavedOnce
    - WholeReplacesWhatWasRead
    - RefusedCanReadAgain
    - SavedIsNotRefused
    - AnsweredHasItsVersion
  broke: []
  unchecked: []
---
# Save a whole document into a live one

An agent's `publish_file` over a document and a window's `artifacts.addVersion`
bring the whole text, made from one version. An agent's `edit_artifact` names
only the words it changes and follows
[the page before](live-doc-versions.md).

```mermaid
stateDiagram-v2
    [*] --> Read: read a version
    Read --> Deciding: sent with that version and a request id
    Deciding --> Answered: the log holds this request / its first answer
    Deciding --> Stale: a newer version, or typing since it / revision_moved
    Deciding --> Saving: the live text is still that version
    Saving --> Owed: saved with its version owed
    Saving --> Deciding: no answer, asked again
    Owed --> Answered: version made
    Stale --> [*]
    Answered --> [*]
```

- **The version is only half of what was read.** Typing reaches the live text
  minutes before it reaches a version. A whole document is taken only when the
  live text has nothing past the version it was made from.
- **A refusal can be acted on.** Typing in the way is made a version before
  the answer goes out. Reading the newest version then shows it. The same
  holds for an agent's edit whose words are not found.
- **Every accepted save is one log write.** One that changes nothing writes
  only its request and the version that already holds the text. Asked again
  after later versions, it still gives that answer.
- **Windows stay open.** The part that differs goes in as one change, so
  everyone sees it arrive like typing.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `WholeSavedOnce` | However often it is asked, the document is saved once. |
| `WholeReplacesWhatWasRead` | It replaced exactly the text its writer had read. |
| `RefusedCanReadAgain` | Everything in the way when it was refused is in a version, or owed one. |
| `SavedIsNotRefused` | A save that landed is not refused when it is asked again. |
| `AnsweredHasItsVersion` | A save its writer was told is done is in a version of its own. |

The model has two typed changes, three sendings of one save and two lost
sessions. The negative controls are in
[live-doc.mjs](../../../../scripts/state-docs/probes/live-doc.mjs).
