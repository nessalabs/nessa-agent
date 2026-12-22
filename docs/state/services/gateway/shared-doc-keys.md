---
id: gateway-shared-doc-keys
title: Give a private document's key to the people on its list
kind: statechart
status: mixed
parent: gateway
summary: The page's people list says who may come in; the owner's gateway makes
  the list of people the key is locked for follow it, one step at a time.
sourceRevision: "9a932502c1ae99d28297825559efd095dab5bab7"
sources:
  - design/features/gateway/shared-docs.md
  - crates/nessa-shared-docs-core/src/readers.rs
  - crates/nessa-shared-docs/src/application/key_keeper.rs
  - crates/nessa-shared-docs/src/application/follower.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SharedDocKeys.tla
  config: tla/services/gateway/SharedDocKeys.cfg
modelCheck:
  sourceRevision: "9a932502c1ae99d28297825559efd095dab5bab7"
  checker: tlc-1.7.4
  date: 2026-12-22T11:18:26.063Z
  config: tla/services/gateway/SharedDocKeys.cfg
  modelDigest: bcd5f309b457139946e2506058e71f8508192c8eec6aeab88aa5b255caab72ad
  states: 1250
  held:
    - NeverGivenBack
    - NeverStuck
    - KeysFollowPeople
  broke: []
  unchecked: []
---
# Give a private document's key to the people on its list

Nessa Cloud decides who may open a private page and closes a removed person's
connection. The key is the second lock: the service can't read the content, so
the owner's gateway locks the key for each person who joined. One chart follows
one person on one page:

```mermaid
stateDiagram-v2
    [*] --> Outside
    Outside --> Joined: accepts the invite
    Joined --> Reader: the gateway locks the key for them
    Reader --> Removed: removed from the page, their connection closes
    Joined --> Removed: removed from the page
    Removed --> Outside: the key is no longer kept for them
```

The people list is the truth. The gateway reads both lists and fixes one
difference at a time. A removal takes its turn with those steps, so no earlier
decision can hand the key back after a removal was answered.

| Event | What happens |
| --- | --- |
| Somebody accepted | Nobody tells the gateway, so it reads the people list every few seconds while an invite is open. |
| A step fails or its answer is lost | The lists are compared again. Giving or taking twice changes nothing more. |
| The people list can't be read | Nothing is changed. Not knowing is never read as "nobody". |
| Another of the owner's devices does the same | It may undo a step for a moment. The next comparison fixes it. |

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NeverGivenBack` | After a removal is answered here, no earlier step here gives that person the key. |
| `NeverStuck` | While the two lists differ there is a step to take. |
| `KeysFollowPeople` | When nobody comes or goes, the people with the key are the people on the list. |

A person who was removed may have kept the key and what they already read. They
can't reach anything new, because the service lets them in nowhere. The negative
controls are in
[shared-doc.mjs](../../../../scripts/state-docs/probes/shared-doc.mjs).
