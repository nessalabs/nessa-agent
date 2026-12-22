---
id: gateway-live-doc-cap
title: When a live document runs out of versions
kind: statechart
status: mixed
parent: gateway
summary: Someone else can take a document's last version while one is owed; the
  typing it was for goes back to being in no version, and stays in the text.
sourceRevision: "1624d249ad80dce50b94044b2cc82ccf0cc7df4b"
sources:
  - design/features/gateway/live-docs.md
  - crates/nessa-docs-core/src/saved_log.rs
  - crates/nessa-docs/src/application/session.rs
  - crates/nessa-docs/src/application/service.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/LiveDocCap.tla
  config: tla/services/gateway/LiveDocCap.cfg
modelCheck:
  sourceRevision: "b8f0f73b9f3617032d9debeaee23be89f62d9d41"
  checker: tlc-1.7.4
  date: 2026-12-22T09:36:00.580Z
  config: tla/services/gateway/LiveDocCap.cfg
  modelDigest: 8909bcb05be3d8177267091cc45a41d71826351550072e9f59be4890372951ad
  states: 245
  held:
    - TypingIsKept
    - DoneIsAVersion
  broke: []
  unchecked: []
---
# When a live document runs out of versions

An artifact holds a limited number of versions, and others can add to them.
One chart follows what people typed since the last version. How a version is
owed and made is on [the page before](live-doc-versions.md).

```mermaid
stateDiagram-v2
    [*] --> Unversioned: typed and saved
    Unversioned --> Unversioned: Done, no version left / version_cap
    Unversioned --> Owed: Done, a version is left
    Owed --> InAVersion: made
    Owed --> Unversioned: someone else took the last one / version_cap
    InAVersion --> [*]
```

**Owed is not made.** The log keeps both places: the last one a version is owed
for, and the last one that is in a version. Someone else's newer version
replaces the live text only when everything typed is in a version. With no
versions left, typing goes on in the live text, and who typed is kept.

No storage left ends the same way as no versions left: the version goes back to
being unversioned. The store is asked again five minutes later if someone is
still writing, and once when the last writer leaves after new typing, so a full
store is not asked on every tick.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `TypingIsKept` | Every letter typed is in the live text or in a version. |
| `DoneIsAVersion` | Everything the log calls "in a version" is in one. |

The model has three typed letters, four versions and someone else who
publishes at any moment. The negative controls are in
[live-doc.mjs](../../../../scripts/state-docs/probes/live-doc.mjs).
