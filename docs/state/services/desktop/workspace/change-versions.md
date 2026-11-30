---
id: desktop-workspace-change-versions
title: Follow a change and its guide
kind: statechart
status: proposed
parent: desktop-workspace
summary: One changes store per conversation shows the listing from the latest
  changes.read it issued, drops file answers for any other version, and calls
  the guide current only while its version is the shown listing's.
sources:
  - docs/state/tla/services/desktop/workspace/ChangeVersions.tla
  - protocol/product/v1.json
  - docs/design/change-review.md
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ChangeVersions.tla
  config: tla/services/desktop/workspace/ChangeVersions.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T09:14:50.023Z
  config: tla/services/desktop/workspace/ChangeVersions.cfg
  modelDigest: cba68dfb747acb20765662ed2379afcd3ff5507d33dcc5f3feb3cc3edf7ed24a
  states: 1204
  held:
    - NeverOlder
    - DiffIsShownVersion
    - GuideCurrentIsReal
  broke: []
  unchecked: []
---
# Follow a change and its guide

The Changes row of the chat details card and the Changes view show the
change in the repository that holds a conversation's folder: the listing
from `changes.read`, each file's two sides from `changes.file`, and the
agent's guide from `changes.guide.read`. The methods are described in
[change review](../../../../design/change-review.md). Tracking issue
[#1566](https://github.com/nessalabs/nessa-agent/issues/1566);
[#1570](https://github.com/nessalabs/nessa-agent/issues/1570) builds the
store. Status is proposed: no code implements it yet.

## One owner

The desktop keeps one **changes store per (gateway, conversationId)**. The
card's row and the view both read it. It holds the latest `root` the
gateway answered, the shown listing, the file sides it has read, and the
guide. Guides and reviewed marks are kept by `(gateway, root)`
([reviewed marks](change-review-marks.md)), so a folder that moves to
another repository never shows the old repository's guide or marks.

There is no file watcher. The store calls `changes.read` when the card
opens, when the view opens, while the view is open each time the
conversation's view shows a turn settled, and on Refresh.

## Which answer wins

A version is a hash, so two versions cannot be ordered. The store orders its
own calls instead: each `changes.read` takes the next sequence number, and
only the answer to the latest call issued is applied. An older answer that
lands later is dropped, whatever it says.

When an applied listing has a new version, the store drops every file side it
holds (they belong to the old version) and decides again whether the guide is
current. A `changes.file` answer is applied only when its version is the
shown listing's. A `changed` answer shows the file as loading and calls
`changes.read`; the answer to that call replaces the listing.

The guide is shown as current only while its version equals the shown
listing's. That is decided when the guide arrives and again whenever a listing
is applied. A guide written for another version still shows, with the quiet
line "Written for an earlier version of this change", its line ranges ignored,
files no longer in the change dropped, and changed files it does not name
listed under Smaller changes as "Not in the guide".

```mermaid
stateDiagram-v2
    [*] --> Empty
    Empty --> Loading: card or view opens / changes.read #n
    Loading --> Shown: answer #n (the latest issued)
    Loading --> Loading: answer #m, m older than n / dropped
    Shown --> Shown: turn settled or Refresh / changes.read #n+1
    Shown --> Shown: answer for the latest, new version / drop file sides, recheck guide
    Shown --> Shown: file answer for the shown version / show the diff
    Shown --> Shown: file answer for another version / dropped
    Shown --> Shown: file changed / file loading, changes.read
    Shown --> Shown: guide arrives / current when its version is the shown one
```

```mermaid
sequenceDiagram
    participant V as Changes view
    participant S as Changes store
    participant G as Gateway
    V->>S: open
    S->>G: changes.read #1
    S->>G: changes.read #2 (turn settled)
    G-->>S: answer #2, version B
    S-->>V: listing B
    G-->>S: answer #1, version A
    S-->>S: older than #2: dropped
    S->>G: changes.file(B, path)
    G-->>S: changed
    S-->>V: file loading
    S->>G: changes.read #3
    G-->>S: answer #3, version C
    S-->>V: listing C, file sides dropped, guide rechecked
```

## Rules the model checks

[`ChangeVersions.tla`](../../../tla/services/desktop/workspace/ChangeVersions.tla)
models one conversation with one changed file (its contents stand for the
version), edits at any time, `changes.read` answers landing in any order, one
`changes.file` request at a time with the gateway's hash check, a `changed`
answer that reads the listing again, and a guide written and read at any time.

| Rule | Meaning |
|---|---|
| `NeverOlder` | An answer to an older request never replaces a newer one. |
| `DiffIsShownVersion` | A diff shown belongs to the shown listing's version and has that version's text. |
| `GuideCurrentIsReal` | The guide is called current only while it was written for the shown listing. |

Negative controls in
[`scripts/state-docs/probes/chat-details.mjs`](../../../../../scripts/state-docs/probes/chat-details.mjs):

| Control | Breaks |
|---|---|
| Apply listing answers in arrival order | `NeverOlder` |
| Keep a file's sides across a listing change | `DiffIsShownVersion` |
| Apply a file answer for another version | `DiffIsShownVersion` |
| Answer `changes.file` without hashing what was read | `DiffIsShownVersion` |
| Decide whether the guide is current only when it arrives | `GuideCurrentIsReal` |

## What the model leaves out

Many files behave as one here, because every rule is per file. The gateway's
guide check is [its own page](../../gateway/change-guide-check.md). The
conversation's folder moving is in [reviewed marks](change-review-marks.md),
the only fact here that outlives a listing. The bounds are two edits and two
`changes.read` calls.

## Model coverage

Disposition: direct model, proposed. #1570 adds a random-order property test
that replays these actions against the store's reducer.
