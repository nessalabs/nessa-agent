---
id: gateway-shared-doc
title: Carry edits between a document and people outside
kind: statechart
status: mixed
parent: gateway
summary: The owner's gateway carries a document's changes to and from the
  document's live room in Nessa Cloud, and the gateway's document stays the
  truth.
sourceRevision: "228303ff69da10138b6f64cc4980148a605aaa8f"
sources:
  - design/features/gateway/shared-docs.md
  - crates/nessa-shared-docs/src/application/carrier.rs
  - crates/nessa-shared-docs/src/application/send.rs
  - crates/nessa-shared-docs/src/application/desk.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SharedDocCarry.tla
  config: tla/services/gateway/SharedDocCarry.cfg
modelCheck:
  sourceRevision: "d626829565fde7cecb20848efa3ada6d7221d746"
  checker: tlc-1.7.4
  date: 2026-12-22T22:56:21.421Z
  config: tla/services/gateway/SharedDocCarry.cfg
  modelDigest: b2894fef6f436fdc83787424366135176ca7c6bdfcd786f2df683a6879681a4f
  states: 1846
  held:
    - BothSidesTheSame
    - NothingForgotten
    - OutsideIsKept
    - CopyIsExact
    - NoEcho
    - ReplacedKeepsAll
  broke: []
  unchecked: []
---
# Carry edits between a document and people outside

The gateway holds the document ([Edit a document together](live-doc.md)). A published document also has a **room** in Nessa Cloud:
an ordered list of changes that people outside read and add to. The room can't
read a change, so it can't check one either. One chart follows the **carrier**,
the part of the owner's gateway that joins one page's room:

```mermaid
stateDiagram-v2
    [*] --> Away
    Away --> Behind: joined, told what came after `held`
    Behind --> Behind: next change taken, saved in the document
    Behind --> CaughtUp: dealt with the room's last change
    CaughtUp --> Behind: somebody outside typed
    CaughtUp --> Waiting: the document has more than the room / send it
    Waiting --> CaughtUp: our change came back in order
    CaughtUp --> Replacing: the room holds something the document can't take, or other text under the same numbers
    Replacing --> Away: content replaced, everyone joins again
    Behind --> Away: connection lost
    CaughtUp --> Away: connection lost
    Waiting --> Away: connection lost, the change is kept
```

The carrier keeps two things apart: the document, and the **mirror**, which is
exactly what the room holds up to `held`. What to send is always "what the
document has and the mirror lacks", so nothing is queued and nothing from
outside is sent back to the people who typed it. The mirror, `held` and the
unanswered change are the sync engine's
([Carry a log to a remote room](https://github.com/nessalabs/sync-engine/blob/main/docs/state/shared-log-carry.md)).
The gateway talks to the room and to the document.

| Event | What happens |
| --- | --- |
| A change from outside | The document saves it under the person who typed it. Only then do the mirror and `held` move on. If the document can't save it, the carrier joins again from the old `held` and gets it once more. |
| A change here | Once caught up, everything the room lacks goes as one change. The next waits for the answer. |
| Connection lost | An unanswered change keeps its id, and the room keeps one change for each id. |
| The gateway stops | `held`, the mirror and the unanswered change are gone. The carrier starts from the room's saved copy. A change sent twice merges to the same text. |
| The person signs out of Nessa Cloud | The carrier stops and leaves the room at once. A locked vault only means that nobody can say who is signed in, so it changes nothing. |
| The room asks for a saved copy | The mirror goes, with `held` as its place. Changes go both ways while the copy is on its way. If the connection ends first, the copy is given up and the room asks again. |
| A change the document can't take | It is skipped, and the ones after it that fit are still taken. At the room's end the carrier replaces the room's content with the document. |
| The document went back to an earlier moment | The room still has what was lost. A change the room says came from the owner's own account may bring back text under numbers from here. |
| Someone else replaced the content | The room's generation is new, so the carrier starts from its beginning. |

## Rules the model checks

| Rule | Meaning |
|---|---|
| `BothSidesTheSame` | With nothing left to carry, the document and the room hold the same text. |
| `NothingForgotten` | The carrier rests only when the document has everything from the room, and the mirror is the room. |
| `OutsideIsKept` | Every change the carrier counts as dealt with is saved in the document. |
| `CopyIsExact` | A saved copy is the changes it stands for, no more and no fewer. |
| `NoEcho` | People outside never get their own changes sent back. |
| `ReplacedKeepsAll` | Replacing the content loses no change that the document can take. |

The model has one change typed here, one outside, one the document can't take,
one failure and one replacement. With two of each it also holds (311,266
states), which is more than the checker takes on every run. Two gateways never
carry one page: a page belongs to the gateway that published it. The negative controls are in
[shared-doc.mjs](../../../../scripts/state-docs/probes/shared-doc.mjs).
