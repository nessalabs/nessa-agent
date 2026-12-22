---
id: gateway-shared-doc-switch
title: Switch a shared document between public and private
kind: statechart
status: mixed
parent: gateway
summary: Each mode has a room of its own; the owner's gateway reads the old room
  to its end, makes a new key when the page goes private, and fills the new room
  before anyone gets in.
sourceRevision: "660084a449b40e600c9228633e4622e279fcc793"
sources:
  - design/features/gateway/shared-docs.md
  - crates/nessa-shared-docs-core/src/switch.rs
  - crates/nessa-shared-docs/src/application/desk.rs
  - crates/nessa-shared-docs/src/application/shared_docs.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SharedDocSwitch.tla
  config: tla/services/gateway/SharedDocSwitch.cfg
modelCheck:
  sourceRevision: "660084a449b40e600c9228633e4622e279fcc793"
  checker: tlc-1.7.4
  date: 2026-12-22T11:18:21.201Z
  config: tla/services/gateway/SharedDocSwitch.cfg
  modelDigest: 0b442367e2cc288f70853b24c79d643c5cfa3507c689e39a21c81af0c6dc0f57
  states: 1200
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
# Switch a shared document between public and private

A public document's content is open, and a private one's is locked with a key.
Changing the mode closes the page's room at once and opens an empty one that
waits for its content. One chart follows one switch:

```mermaid
stateDiagram-v2
    [*] --> Filled
    Filled --> Reading: mode changed, the old room is closed
    Reading --> Locking: old room read to its end, now private
    Reading --> Filling: old room read to its end, now public
    Locking --> Filling: a new key made and set on the room
    Filling --> Filled: content put in, people get in
    Reading --> Reading: mode changed again, still read the last filled room
    Locking --> Reading: mode changed again
    Filling --> Reading: mode changed again
```

The gateway keeps no note of the switch. The page says that its room waits and
which room holds the content, so a gateway that stopped goes on from the page.
A key is made for one room and found again by that room, so doing a step twice
gives the same key, and the published files and the room agree.

| Event | What happens |
| --- | --- |
| The gateway starts, or the owner changes the mode | It asks the page. A room that waits is filled. |
| The mode changes again before the room was filled | The page still names the last room with content. |
| Reading fails, or the gateway stops | Reading starts over. What was already saved in the document merges to the same text. |

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NothingLeftBehind` | Everything a person was told is kept is in the document or in a room that is still read. |
| `PrivateStaysLocked` | A private room holds only locked content, a public one only open content. |
| `EachRoomItsOwnKey` | A page that goes private again gets a new key, so who could read it before can't read what comes later. |
| `OneKeyForRoom` | The room takes the key the owner's account keeps for it. |
| `FilledBeforeOpen` | Nobody finds an empty document where there was one. |
| `NeverStuck` | A switch that has not ended always has a next step. |
| `SwitchFinishes` | A switch ends, however often the gateway stops on the way. |

Nessa Cloud keeps the old room readable for the owner for seven days. The rules
hold only when the gateway comes back within them. The negative controls are in
[shared-doc.mjs](../../../../scripts/state-docs/probes/shared-doc.mjs).
