---
id: desktop-workspace-change-guide-view
title: Follow the guide for a change
kind: statechart
status: implemented
parent: desktop-workspace
summary: The changes store keeps the answer to its latest guide read whatever
  repository it names, shows it only while that is the repository of the listing
  it shows, and works out whether it is current from the two.
sources:
  - src/desktop/workspace/model/changes.ts
  - src/desktop/workspace/model/changes.test.ts
  - src/desktop/workspace/ui/chrome/changes-source.tsx
  - docs/state/tla/services/desktop/workspace/ChangeGuideView.tla
  - protocol/product/v1.json
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ChangeGuideView.tla
  config: tla/services/desktop/workspace/ChangeGuideView.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T10:08:34.928Z
  config: tla/services/desktop/workspace/ChangeGuideView.cfg
  modelDigest: 0f828dba61a953d20dea49fd1df00c2b9428c43e8a9793044287d297bbea83a8
  states: 1140
  held:
    - GuideForShownRoot
    - GuideIsLatestAnswer
    - GuideNeverOlder
  broke: []
  unchecked: []
---
# Follow the guide for a change

The Overview and Guide modes of the Changes view show the agent's guide, read
with `changes.guide.read`. The [changes store](change-versions.md) holds it
beside the listing. The store is [`model/changes.ts`](../../../../../src/desktop/workspace/model/changes.ts) ([#1570](https://github.com/nessalabs/nessa-agent/issues/1570)).

## Rules

- Guide reads are numbered like listings: the store keeps only the answer to
  the latest guide read issued, and drops older answers that land later.
- Guides are kept by repository root, and `changes.guide.read` answers with
  the `root` it read. The store keeps the latest answer **whatever its root**
  and shows it only while that root is the shown listing's. The store issues
  `changes.read` and `changes.guide.read` together, so on first open, or
  after the folder moves into another repository, the guide can arrive
  before the listing it belongs to. Dropping it then would leave the view
  saying the agent has not written a guide until the next read.
- When a listing for another root is applied, the guide is hidden, not
  thrown away: the kept answer shows again if a listing for its root comes
  back before a newer guide read answers.
- Whether the guide is current is not kept. It is worked out each time from
  the guide shown and the listing shown: current while its version equals
  the shown listing's.
- A guide that is not current still shows, with the quiet line "Written for an
  earlier version of this change": its line ranges are ignored, files no
  longer in the change are dropped, and changed files it does not name are
  listed under Smaller changes as "Not in the guide". With no guide, Overview
  and Guide say the agent has not written one yet.

```mermaid
stateDiagram-v2
    [*] --> NoGuide
    NoGuide --> Kept: latest guide read answered
    Kept --> Shown: a listing for its root is shown
    Shown --> Kept: a listing for another root is shown
    Shown --> Shown: a newer guide read answers for the same root
    Kept --> Kept: a newer guide read answers
```

```mermaid
sequenceDiagram
    participant S as Changes store
    participant G as Gateway
    S->>G: changes.read #1 and changes.guide.read #1 (folder in repository A)
    G-->>S: guide #1 for A: kept, nothing shown yet
    G-->>S: listing #1 for A: shown, and the kept guide with it
    Note over G: the folder moves into repository B
    S->>G: changes.read #2 and changes.guide.read #2
    G-->>S: listing #2 for B: guide for A hidden
    G-->>S: guide #2 for B: kept and shown
```

## Rules the model checks

[`ChangeGuideView.tla`](../../../tla/services/desktop/workspace/ChangeGuideView.tla)
models two repositories, a store that starts with no listing, an edit, the
folder moving once, listings applied at any time, a guide written for the
first repository at any time, and guide reads whose answers land in any
order, before or after the listing.

| Rule | Meaning |
|---|---|
| `GuideForShownRoot` | A guide shown belongs to the repository of the listing shown. |
| `GuideNeverOlder` | The kept answer never goes back to an older guide read. |
| `GuideIsLatestAnswer` | Whatever order the answers came in, the guide shown is the latest guide answer whenever that answer is for the shown repository. |

`GuideIsLatestAnswer` compares the store with a ghost copy of the latest
answer, which the right store keeps the same way, so it says something only
under its control: a store that drops an early guide breaks it.

| Control | Breaks |
|---|---|
| Apply guide answers in arrival order | `GuideNeverOlder` |
| Show a guide answer for another repository | `GuideForShownRoot` |
| Keep the guide when the listing moves to another repository | `GuideForShownRoot` |
| Drop a guide answer that comes before its listing | `GuideIsLatestAnswer` |

The controls are in
[`scripts/state-docs/probes/chat-details.mjs`](../../../../../scripts/state-docs/probes/chat-details.mjs).
Which listing is shown is [the listing model's](change-versions.md); here it
is whatever was applied last.

## Model coverage

Disposition: direct model, implemented. [`changes.test.ts`](../../../../../src/desktop/workspace/model/changes.test.ts)
replays guide reads, listings and folder moves against the store's reducer in
random order, and runs the arrival-order control against a mutated reducer.
