---
id: gateway-live-doc
title: Edit a document together
kind: statechart
status: mixed
parent: gateway
summary: One session per open document takes every change in turn and saves it
  before anyone else sees it, so everyone ends with the same text and nothing a
  person was told is saved is lost.
sourceRevision: "78b20be54aea906d040fe5e81d04371a14d04321"
sources:
  - design/features/gateway/live-docs.md
  - crates/nessa-docs-core/src/version_ledger.rs
  - crates/nessa-docs/src/application/host.rs
  - crates/nessa-docs/src/application/session.rs
  - crates/nessa-docs/src/application/service.rs
  - crates/nessa-docs/src/application/tending.rs
  - crates/nessa-gateway-cloud/src/live_docs/desk.rs
  - crates/nessa-gateway-cloud/src/live_docs/access.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/LiveDoc.tla
  config: tla/services/gateway/LiveDoc.cfg
modelCheck:
  sourceRevision: "78b20be54aea906d040fe5e81d04371a14d04321"
  checker: tlc-1.7.4
  date: 2026-12-22T22:20:28.636Z
  config: tla/services/gateway/LiveDoc.cfg
  modelDigest: bf0637bd4afba7918680db23312648d1e4dd64f5cad7ff72e482cefbbe8e0713
  states: 1474
  held:
    - SavedIsKept
    - ShownIsKept
    - EndsTheSame
    - SavedOnce
    - NothingAfterAccessEnds
    - GoneStaysGone
  broke: []
  unchecked: []
---
# Edit a document together

People and agents change one Markdown document at the same time. The document
is one shared text that merges changes in any order (a CRDT). One chart
follows one **session**: the gateway's live copy of one document, from the
first person who opens it until it ends. The session is the only writer of the
document's change log. Its versions, and the agent's edits, are
[the next page](live-doc-versions.md).

```mermaid
stateDiagram-v2
    [*] --> Claiming: someone opens the document
    Claiming --> Ready: log claimed and read
    Claiming --> Ended: artifact gone / log dropped
    Ready --> Saving: a change, admitted and merged
    Saving --> Ready: saved / shown to everyone, then answered
    Saving --> Ended: refused, failed or no answer / join again
    Ready --> Ended: artifact deleted, everyone left
    Ended --> [*]
```

A person's connection is a second, concurrent chart, one for each join:

```mermaid
stateDiagram-v2
    [*] --> Connected: join, access asked / gets what it lacks
    Connected --> Connected: a saved change arrives
    Connected --> [*]: leave
    Connected --> [*]: access ended, removed, behind, reload
```

| Event | What happens |
| --- | --- |
| Open | One transaction raises the log's owner number and reads the log. An empty log gets the newest version's text as its first change. |
| Change | Access is asked, then the change is checked and merged, then written under the session's owner number. |
| Saved | Everyone connected is sent the change, and then its sender is answered. |
| Not saved, for any reason | The session's memory is ahead of the log, so the session ends with `reload`. Windows keep what was typed and send it again after they join again. A change that did land is recognised and not saved twice. |
| A write from an earlier session lands late | The log refuses it: its owner number is old. |
| Someone joins or leaves | The others are told who, and the person joining is told of each person there. The connection that carries edits to and from people outside is not a person and is not shown; each person outside is shown while their cursor is. Where someone's cursor is is passed on and never saved. |
| A computer keeps a copy (`docs.keep`) | Access is asked. Someone who may write gets writer numbers nobody has, for typing without a connection. The session is opened for it when it has to be. Nobody joins, and the text doesn't change. |
| Access ends | The person's connection closes in the same step. A later change from it is refused. The gateway asks again for everyone when a team's members change, and each minute for whatever else changed. |
| The session is lost (`reload`) and nobody comes back | The gateway opens the document again within a minute, and each minute until what is owed has a version or there is no room for one. |
| Artifact deleted | The session ends with `removed` and the log leaves a tombstone, so nothing can bring it back. A session nobody told finds it within a minute: when it asks access again, or once more after everyone has left. |

A caller that goes away while a write is out leaves the session in `Saving`;
the next event finds that and ends the session with `reload`.

A window reaches a session through its socket's desk
(`crates/nessa-gateway-cloud/src/live_docs`). The desk gives each join its own live
id, good only on that socket, and leaves every document when the socket
closes. Who is there is not in the
model. Neither are sizes: a change that would make the text, or the text with
its editing history, too large is refused before it is merged.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `SavedIsKept` | What a person was told is saved is in the log. |
| `ShownIsKept` | Nobody is shown a change the log could still lose. |
| `EndsTheSame` | With nothing on its way, the log, the session and every connected window hold the same text. |
| `SavedOnce` | The starting text and each change are saved once. |
| `NothingAfterAccessEnds` | No change is taken from a person whose access ended, and they stay disconnected. |
| `GoneStaysGone` | A deleted document's log stays empty. |

The model has two people with one change each and two sessions. The negative
controls are in [live-doc.mjs](../../../../scripts/state-docs/probes/live-doc.mjs).
