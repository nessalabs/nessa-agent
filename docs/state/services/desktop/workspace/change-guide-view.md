---
id: desktop-workspace-change-guide-view
title: Follow the guide for a change
kind: statechart
status: implemented
parent: desktop-workspace
summary: The changes store holds the answer to its latest guide read, shows it
  only while its repository is the shown listing's, and calls it current only
  while its version is that listing's.
sources:
  - docs/state/tla/services/desktop/workspace/ChangeGuideView.tla
  - protocol/product/v1.json
  - src/desktop/workspace/model/changes.ts
  - src/desktop/workspace/model/changes.test.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ChangeGuideView.tla
  config: tla/services/desktop/workspace/ChangeGuideView.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T10:09:04.081Z
  config: tla/services/desktop/workspace/ChangeGuideView.cfg
  modelDigest: a5c8382295518aff5d0a4067b147de5c097900d7f82bfd812a794523f2e6fd82
  states: 1653
  held:
    - GuideForShownRoot
    - GuideNeverOlder
    - GuideCurrentIsReal
    - GuideShownWhenHeld
  broke: []
  unchecked: []
---
# Follow the guide for a change

The Overview and Guide modes of the Changes view show the agent's guide, read
with `changes.guide.read`. The [changes store](change-versions.md) holds it
beside the listing, in
[`model/changes.ts`](../../../../../src/desktop/workspace/model/changes.ts)
([#1570](https://github.com/nessalabs/nessa-agent/issues/1570)).

## Rules

- Guides are kept by repository root. `changes.guide.read` answers with the
  `root` it read, and the store shows a guide only while that root is the
  shown listing's. When the conversation's folder moves into another
  repository, the guide for the old one is no longer shown.
- Guide reads are numbered like listings: only the answer to the latest read
  issued is held. The store issues a guide read with every listing read, so
  the guide can land before its listing; it is held, and shown once that
  listing is applied, rather than dropped until the next refresh.
- The guide is current only while its version equals the shown listing's.
  That is decided when the guide arrives and again whenever a listing is
  applied.
- A guide that is not current still shows, with the quiet line "Written for an
  earlier version of this change": its line ranges are ignored, files no
  longer in the change are dropped, and changed files it does not name are
  listed under Smaller changes as "Not in the guide". With no guide, Overview
  and Guide say the agent has not written one yet.

```mermaid
stateDiagram-v2
    [*] --> NoGuide
    NoGuide --> Held: latest read, root not shown yet
    Held --> Current: listing for its root applied, same version
    Held --> Earlier: listing for its root applied, other version
    NoGuide --> Current: latest read, same root, same version
    NoGuide --> Earlier: latest read, same root, other version
    Current --> Earlier: listing with a new version applied
    Earlier --> Current: listing back at the guide's version
    Earlier --> Current: a newer guide arrives for the shown version
    Current --> Held: listing for another root applied
    Earlier --> Held: listing for another root applied
```

```mermaid
sequenceDiagram
    participant S as Changes store
    participant G as Gateway
    S->>G: changes.guide.read #1 (folder in repository A)
    Note over G: the folder moves into repository B
    S->>G: changes.read, changes.guide.read #2
    G-->>S: guide #2 for B: held (no listing for B shown yet)
    G-->>S: listing for B: guide #2 shown
    G-->>S: guide #1 for A: dropped (older)
```

## Rules the model checks

[`ChangeGuideView.tla`](../../../tla/services/desktop/workspace/ChangeGuideView.tla)
models two repositories, an edit that can be undone, the folder moving once,
listings applied at any time, guides written at any time, and guide reads
whose answers land in any order.

| Rule | Meaning |
|---|---|
| `GuideForShownRoot` | A guide shown belongs to the repository of the listing shown. |
| `GuideNeverOlder` | An answer to an older guide read never replaces a newer one. |
| `GuideCurrentIsReal` | The guide is called current only while written for the shown listing. |
| `GuideShownWhenHeld` | A guide held for the shown listing's repository is the guide shown. |

| Control | Breaks |
|---|---|
| Apply guide answers in arrival order | `GuideNeverOlder` |
| Apply a guide answer for another repository | `GuideForShownRoot` |
| Keep the guide when the listing moves to another repository | `GuideForShownRoot` |
| Drop a guide that lands before its listing | `GuideShownWhenHeld` |
| Decide whether the guide is current only when it arrives | `GuideCurrentIsReal` |

The controls are in
[`scripts/state-docs/probes/chat-details.mjs`](../../../../../scripts/state-docs/probes/chat-details.mjs).
Which listing is shown is [the listing model's](change-versions.md); here it
is whatever was applied last.

## Model coverage

Disposition: direct model, implemented.
[`changes.test.ts`](../../../../../src/desktop/workspace/model/changes.test.ts)
replays the model's actions against the store's reducer in random order and
runs the same controls against mutated reducers.
