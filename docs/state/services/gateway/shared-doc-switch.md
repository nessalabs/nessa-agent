---
id: gateway-shared-doc-switch
title: Switch a shared document or app between public and private
kind: statechart
status: mixed
parent: gateway
summary: Each mode has a room of its own; the owner's gateway reads the old room
  to its end, makes a new key when the page goes private, and fills the new room
  before anyone gets in.
sourceRevision: "47d65e863975710ede3bccb50076bfa674f6d1f7"
sources:
  - design/features/gateway/shared-docs.md
  - crates/nessa-shared-docs-core/src/switch.rs
  - crates/nessa-shared-docs/src/domain/page_lock.rs
  - crates/nessa-shared-docs/src/application/desk.rs
  - crates/nessa-shared-docs/src/application/page_side.rs
  - crates/nessa-shared-docs/src/application/app_mover.rs
  - crates/nessa-shared-docs/src/application/shared_docs.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SharedDocSwitch.tla
  config: tla/services/gateway/SharedDocSwitch.cfg
modelCheck:
  sourceRevision: "a82e70482c019a854d6e919b14b2dd9d0e9b3c0b"
  checker: tlc-1.7.4
  date: 2026-12-22T14:12:04.333Z
  config: tla/services/gateway/SharedDocSwitch.cfg
  modelDigest: 386abdec24e6ce0facea4815a30fbe8a1863dc4f795ecec1a300b803f5a0ce0b
  states: 1288
  held:
    - NothingLeftBehind
    - PrivateStaysLocked
    - EachRoomItsOwnKey
    - OneKeyForRoom
    - FilledBeforeOpen
    - NeverStuck
    - SwitchFinishes
  broke: []
  unchecked: []
---
# Switch a shared document or app between public and private

A public page's content is open, and a private one's is locked with a key.
A page open to anyone
with its link counts as private here: its content is locked too, with the key in
its link, which is on the room before it opens. Changing who can open the page closes the page's room at once and opens an empty one that
waits for its content. One chart follows one switch:

```mermaid
stateDiagram-v2
    [*] --> Filled
    Filled --> Reading: mode changed, the old room is closed
    Reading --> Locking: old room read to its end, now private
    Reading --> Filling: old room read to its end, now public
    Locking --> Filling: a new key made and set on the room, or the link's key found on it
    Filling --> Filled: content put in, people get in
    Reading --> Reading: mode changed again, still read the last filled room
    Locking --> Reading: mode changed again
    Filling --> Reading: mode changed again
```

The gateway keeps no note of the switch. The page says that its room waits and
which room holds the content, so a gateway that stopped goes on from the page.
A key is made for one room and found again by that room, so doing a step twice
gives the same key, and the published files and the room agree.

A document and an app take the same steps. They differ in what fills the new
room. The gateway keeps a document, so it puts its own in. It keeps nothing of
an app, so it reads the old room's saved copy and the changes after it, and
runs the app script's own `movedCopy` on them. Going from private to public
leaves comments out.

| Event | What happens |
| --- | --- |
| The gateway starts, or the owner changes the mode | It asks the page. A room that waits is filled. |
| The mode changes again before the room was filled | The page still names the last room with content. |
| Reading fails, or the gateway stops | Reading starts over. What was already saved in the document merges to the same text. An app's old room is read again from its start. |
| An app's content can't be read, or moving it takes too much time or memory | The new room is left waiting and only the owner can look at it. The gateway tries again each hour. |

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NothingLeftBehind` | Everything a person was told is kept is in the document, in the page's room, or in a room that is still read. |
| `PrivateStaysLocked` | A private room holds only locked content, a public one only open content. |
| `EachRoomItsOwnKey` | A page that goes private again gets a new key, so who could read it before can't read what comes later. |
| `OneKeyForRoom` | The room takes the key the owner's account keeps for it. |
| `FilledBeforeOpen` | Nobody finds an empty document where there was one. |
| `NeverStuck` | A switch that has not ended always has a next step. |
| `SwitchFinishes` | A switch ends, however often the gateway stops on the way. |

Nessa Cloud keeps the old room readable for the owner for seven days. The rules
hold only when the gateway comes back within them. The negative controls are in
[shared-doc.mjs](../../../../scripts/state-docs/probes/shared-doc.mjs).
