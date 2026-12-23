---
id: gateway-page-draft
title: Test one draft together
kind: statechart
status: proposed
parent: gateway
summary: The builders of an app share one draft, and no one replaces, closes or
  publishes a draft they have not seen.
sources:
  - design/features/gateway/page-builders.md
diagramLinks: {}
model:
  spec: tla/services/gateway/PageDraft.tla
  config: tla/services/gateway/PageDraft.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T11:31:42.879Z
  config: tla/services/gateway/PageDraft.cfg
  modelDigest: 394bb6d4b6a8411a26d228ec6886dac63d582b2351c995f7b959d095f8a86074
  states: 1025
  held:
    - DraftSeen
    - NothingLost
    - OverIsTrue
  broke: []
  unchecked: []
---
# Test one draft together

A page has at most one draft, a release that only the owner and builders can
open. Nessa pages keeps it, and decides each change to it on the draft it has at
that moment.

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Current: a version is tried out
    Current --> Current: replaced, naming the draft that was seen
    Current --> Outdated: someone publishes another version
    Outdated --> Current: replaced by a version with the live one in it
    Current --> None: published / closed / page taken down
    Outdated --> None: closed / page taken down
```

- Replacing names the draft that was seen, or none. If another one is there by
  then, nothing changes and the answer names it.
- Closing names the draft too, and does nothing to a newer one.
- The draft says which live release its version has in it. Any builder may put it live
  while that is still the live one. The switch sends the change number read
  before that check.
- A repeated request finds its own draft there and is answered as done.

## What can go wrong between two steps

| It happens | Then |
|---|---|
| Two builders replace the draft at once | The second is refused with the draft that is there |
| A new draft replaces the one someone is closing | The close does nothing |
| Someone publishes while a draft is being tested | The draft stays open for testing, and can't go live |
| Someone publishes between the check and the switch | The switch is refused |
| An old window puts a draft live that was closed or replaced | It is refused. Only the draft there is, or a release that was live before, can go live. A draft closed after the check still goes live, because Nessa pages checks only the change number |
| An answer is lost | The same request is sent again, and changes nothing more |

## Rules the model checks

| Rule | Meaning |
|---|---|
| `DraftSeen` | A draft is replaced or closed only by someone who named it. |
| `NothingLost` | A draft goes live only over the live version it has in it. |
| `OverIsTrue` | What the draft says about the live version it has in it is right. |

The negative controls are in
[page-builders.mjs](../../../../scripts/state-docs/probes/page-builders.mjs).
