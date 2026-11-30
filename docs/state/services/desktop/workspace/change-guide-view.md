---
id: desktop-workspace-change-guide-view
title: Follow the guide for a change
kind: statechart
status: proposed
parent: desktop-workspace
summary: The changes store applies a guide only from its latest guide read and
  only for the repository of the listing it shows, and calls it current only
  while its version is that listing's.
sources:
  - docs/state/tla/services/desktop/workspace/ChangeGuideView.tla
  - protocol/product/v1.json
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ChangeGuideView.tla
  config: tla/services/desktop/workspace/ChangeGuideView.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T09:33:59.426Z
  config: tla/services/desktop/workspace/ChangeGuideView.cfg
  modelDigest: 092c7d338d42620f5b3a88a65d73acd5d7ea5254791565d35f5de8742fb16fdb
  states: 1715
  held:
    - GuideForShownRoot
    - GuideNeverOlder
    - GuideCurrentIsReal
  broke: []
  unchecked: []
---
# Follow the guide for a change

The Overview and Guide modes of the Changes view show the agent's guide, read
with `changes.guide.read`. The [changes store](change-versions.md) holds it
beside the listing. Status is proposed:
[#1570](https://github.com/nessalabs/nessa-agent/issues/1570) builds it.

## Rules

- Guides are kept by repository root. `changes.guide.read` answers with the
  `root` it read, so a guide is applied only when that root is the shown
  listing's. When the conversation's folder moves into another repository, a
  guide answer still on its way for the old one is dropped, and an applied
  listing for another root drops the guide the store holds.
- Guide reads are numbered like listings: only the answer to the latest read
  issued is applied.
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
    NoGuide --> Current: latest read, same root, same version
    NoGuide --> Earlier: latest read, same root, other version
    Current --> Earlier: listing with a new version applied
    Earlier --> Current: listing back at the guide's version
    Earlier --> Current: a newer guide arrives for the shown version
    Current --> NoGuide: listing for another root applied
    Earlier --> NoGuide: listing for another root applied
```

```mermaid
sequenceDiagram
    participant S as Changes store
    participant G as Gateway
    S->>G: changes.guide.read #1 (folder in repository A)
    Note over G: the folder moves into repository B
    S->>G: changes.read, changes.guide.read #2
    G-->>S: listing for B
    G-->>S: guide #2 for B: applied
    G-->>S: guide #1 for A: dropped (older, other root)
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

| Control | Breaks |
|---|---|
| Apply guide answers in arrival order | `GuideNeverOlder` |
| Apply a guide answer for another repository | `GuideForShownRoot` |
| Keep the guide when the listing moves to another repository | `GuideForShownRoot` |
| Decide whether the guide is current only when it arrives | `GuideCurrentIsReal` |

The controls are in
[`scripts/state-docs/probes/chat-details.mjs`](../../../../../scripts/state-docs/probes/chat-details.mjs).
Which listing is shown is [the listing model's](change-versions.md); here it
is whatever was applied last.

## Model coverage

Disposition: direct model, proposed.
