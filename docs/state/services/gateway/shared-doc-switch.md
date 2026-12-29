---
id: gateway-shared-doc-switch
title: Change who can open a shared document or app
kind: statechart
status: mixed
parent: gateway
summary: Each choice of who can open a page has a room of its own; the owner's
  gateway reads the old room to its end and fills the new one before anyone gets
  in.
sourceRevision: "0ffd3a816b02dcbfb97cf021c0d5d4a259a5500c"
sources:
  - design/features/gateway/shared-docs.md
  - crates/nessa-shared-docs-core/src/switch.rs
  - crates/nessa-shared-docs/src/application/desk.rs
  - crates/nessa-shared-docs/src/application/page_side.rs
  - crates/nessa-shared-docs/src/application/app_mover.rs
  - crates/nessa-shared-docs/src/application/shared_docs.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SharedDocSwitch.tla
  config: tla/services/gateway/SharedDocSwitch.cfg
modelCheck:
  sourceRevision: "0ffd3a816b02dcbfb97cf021c0d5d4a259a5500c"
  checker: tlc-1.7.4
  date: 2026-12-29T11:59:50.227Z
  config: tla/services/gateway/SharedDocSwitch.cfg
  modelDigest: fa4a2f36293c940df53ae14e70fee022bf28aa58e47ba331535e50e3cd3ff758
  states: 478
  held:
    - NothingLeftBehind
    - FilledBeforeOpen
    - NeverStuck
    - SwitchFinishes
  broke: []
  unchecked: []
---
# Change who can open a shared document or app

Changing who can open the page closes the page's room at once and opens an empty
one that waits for its content. Who could open the page before is in the old
room, which takes nothing more. One chart follows one switch:

```mermaid
stateDiagram-v2
    [*] --> Filled
    Filled --> Reading: who can open it changed, the old room is closed
    Reading --> Filling: old room read to its end
    Filling --> Filled: content put in, people get in
    Reading --> Reading: changed again, still read the last filled room
    Filling --> Reading: changed again
```

The gateway keeps no note of the switch. The page says that its room waits and
which room holds the content, so a gateway that stopped goes on from the page.
Doing a step twice fills the room once.

A document and an app take the same steps. They differ in what fills the new
room. The gateway keeps a document, so it puts its own in. It keeps nothing of
an app, so it reads the old room's saved copy and the changes after it, and
runs the app script's own `movedCopy` on them. Going from private to public
leaves comments out.

| Event | What happens |
| --- | --- |
| The gateway starts, or the owner changes who can open the page | It asks the page. A room that waits is filled. |
| It changes again before the room was filled | The page still names the last room with content. |
| Reading fails, or the gateway stops | Reading starts over. What was already saved in the document merges to the same text. An app's old room is read again from its start. |
| An app's content can't be read, or moving it takes too much time or memory | The new room is left waiting and only the owner can look at it. The gateway tries again each hour. |

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NothingLeftBehind` | Everything a person was told is kept is in the document, in the page's room, or in a room that is still read. |
| `FilledBeforeOpen` | Nobody finds an empty document where there was one. |
| `NeverStuck` | A switch that has not ended always has a next step. |
| `SwitchFinishes` | A switch ends, however often the gateway stops on the way. |

Nessa Cloud keeps the old room readable for the owner for seven days. The rules
hold only when the gateway comes back within them. The negative controls are in
[shared-doc.mjs](../../../../scripts/state-docs/probes/shared-doc.mjs).
