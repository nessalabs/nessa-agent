---
id: desktop-workspace-change-versions
title: Follow a change and its files
kind: statechart
status: implemented
parent: desktop-workspace
summary: One changes store per conversation shows the listing from the latest
  changes.read it issued, drops file answers for any other version, and never
  leaves a file loading with nothing on its way.
sources:
  - src/desktop/workspace/model/changes.ts
  - src/desktop/workspace/model/changes.test.ts
  - docs/state/tla/services/desktop/workspace/ChangeVersions.tla
  - protocol/product/v1.json
  - docs/design/change-review.md
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ChangeVersions.tla
  config: tla/services/desktop/workspace/ChangeVersions.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T10:09:05.978Z
  config: tla/services/desktop/workspace/ChangeVersions.cfg
  modelDigest: d9bdc51ad94bd4fb133338798416ed6b2f0562a7e44efc061cb7da21ced5e303
  states: 508
  held:
    - NeverOlder
    - DiffIsShownVersion
    - NoStuckLoading
  broke: []
  unchecked: []
---
# Follow a change and its files

The Changes row of the chat details card and the Changes view show the
change in the repository that holds a conversation's folder: the listing
from `changes.read` and each file's two sides from `changes.file`. The
methods are described in [change review](../../../../design/change-review.md).
Tracking issue [#1566](https://github.com/nessalabs/nessa-agent/issues/1566);
[#1570](https://github.com/nessalabs/nessa-agent/issues/1570) builds the
store. The store is [`model/changes.ts`](../../../../../src/desktop/workspace/model/changes.ts) and [`ui/chrome/changes-source.tsx`](../../../../../src/desktop/workspace/ui/chrome/changes-source.tsx).

## One owner

The desktop keeps one **changes store per (gateway, conversationId)**. The
card's row and the view both read it. It holds the latest `root` the gateway
answered, the shown listing, the file sides it has read, and the guide
([follow the guide](change-guide-view.md)). Reviewed marks are their own
fact ([reviewed marks](change-review-marks.md)).

There is no file watcher. The store calls `changes.read` and
`changes.guide.read` together when the card opens, when the view opens, while
the view is open each time the conversation's view shows a turn settled, and
on Refresh.

## Which answer wins

A version is a hash, so two versions cannot be ordered. The store orders its
own calls instead: each `changes.read` takes the next sequence number, and
only the answer to the latest call issued is applied. An older answer that
lands later is dropped, whatever it says.

When an applied listing has a new version, the store drops every file side it
holds: they belong to the old version. A `changes.file` answer is applied only
when its version is the shown listing's.

## A file is never left loading

The view asks for a file's sides only when it has nothing for that file. A
`changed` answer marks the file stale, which shows as loading, and calls
`changes.read`. The next applied listing clears every stale file, **even when
its version is the one shown before**: an edit that was undone, or a save read
halfway, gives the same version back, and keeping the stale entry would leave
the file loading with nothing asking for it.

```mermaid
stateDiagram-v2
    [*] --> NotAsked
    NotAsked --> Loading: in view / changes.file
    Loading --> Ready: ready for the shown version
    Loading --> NotAsked: listing with a new version applied
    Loading --> Stale: changed / changes.read
    Stale --> NotAsked: next listing applied, any version
    Ready --> NotAsked: listing with a new version applied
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
    G-->>S: answer #3, version B again (the edit was undone)
    S-->>V: stale file cleared and asked again
```

## Rules the model checks

[`ChangeVersions.tla`](../../../tla/services/desktop/workspace/ChangeVersions.tla)
models one conversation with one changed file whose contents stand for the
version, edits that can put back earlier contents, `changes.read` answers
landing in any order, `changes.file` asked only for a file with nothing, the
gateway's hash check, and a `changed` answer that reads the listing again.

| Rule | Meaning |
|---|---|
| `NeverOlder` | An answer to an older request never replaces a newer one. |
| `DiffIsShownVersion` | A diff shown belongs to the shown listing's version and has that version's text. |
| `NoStuckLoading` | A file shown loading always has an answer or a listing on its way. |

Negative controls in
[`scripts/state-docs/probes/chat-details.mjs`](../../../../../scripts/state-docs/probes/chat-details.mjs):

| Control | Breaks |
|---|---|
| Apply listing answers in arrival order | `NeverOlder` |
| Keep a file's sides across a listing change | `DiffIsShownVersion` |
| Keep a stale file when the listing comes back with the same version | `NoStuckLoading` |
| Apply a file answer for another version | `DiffIsShownVersion` |
| Answer `changes.file` without hashing what was read | `DiffIsShownVersion` |

## What the model leaves out

Many files behave as one here, because every rule is per file. The bounds
are two edits and three `changes.read` calls; `NoStuckLoading` allows a stale
file once the bound on reads is spent, which the real store does not have.
The gateway's guide check is [its own page](../../gateway/change-guide-check.md).

## Model coverage

Disposition: direct model, implemented.
[`changes.test.ts`](../../../../../src/desktop/workspace/model/changes.test.ts)
replays these actions against the store's reducer in random order, and runs
the controls against mutated reducers.
