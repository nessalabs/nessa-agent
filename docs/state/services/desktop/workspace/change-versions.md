---
id: desktop-workspace-change-versions
title: Follow a change and its files
kind: statechart
status: implemented
parent: desktop-workspace
summary: One changes store per conversation shows the listing from the latest
  changes.list it issued, drops file answers for any other version, never leaves
  anything loading with nothing on its way, and cannot loop through changed.
sources:
  - src/desktop/workspace/model/changes.ts
  - src/desktop/workspace/model/changes.test.ts
  - src/desktop/workspace/ui/chrome/changes-source.tsx
  - docs/state/tla/services/desktop/workspace/ChangeVersions.tla
  - protocol/product/v1.json
  - docs/design/change-review.md
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ChangeVersions.tla
  config: tla/services/desktop/workspace/ChangeVersions.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T13:06:58.749Z
  config: tla/services/desktop/workspace/ChangeVersions.cfg
  modelDigest: 86fa3f5fbb960835585876fe0850435473151618e49ec851eb6fbe8360022ab7
  states: 1749
  held:
    - DiffIsShownVersion
    - NoStuckLoading
    - NoRetryLoop
    - MovesBounded
    - NeverOlder
  broke: []
  unchecked: []
---
# Follow a change and its files

The Changes row of the chat details card and the Changes view show the
change in the repository that holds a conversation's folder: the listing
from `changes.list` and each file's sides from `changes.readFile`. The methods
are described in [change review](../../../../design/change-review.md).
Tracking issue [#1566](https://github.com/nessalabs/nessa-agent/issues/1566);
[#1570](https://github.com/nessalabs/nessa-agent/issues/1570) builds the
store. The store is [`model/changes.ts`](../../../../../src/desktop/workspace/model/changes.ts), driven by
[`changes-source.tsx`](../../../../../src/desktop/workspace/ui/chrome/changes-source.tsx).

## One owner

The desktop keeps one **changes store per (gateway, sessionId)**. The
card's row and the view both read it. It holds the latest `root` the gateway
answered, the shown listing, the file sides it has read, and the guide
([follow the guide](change-guide-view.md)). Reviewed marks are their own
fact ([reviewed marks](change-review-marks.md)).

There is no file watcher. The store calls `changes.list` and
`changes.getGuide` together when the card opens, when the view opens, while
the view is open each time the conversation's view shows a turn settled, and
on Refresh.

## Which answer wins

A version is a hash, so two versions cannot be ordered. The store orders its
own calls instead: each `changes.list` takes the next sequence number, and
only the answer to the latest call issued is applied. An older answer that
lands later is dropped, whatever it says.

One read is all its pages. The store asks the next page with
`page: { version, offset }` until there is no `next`, and applies the listing
only when the last page is in. A `moved` page means the gateway's listing is
no longer kept, so the store issues a new read, with the next sequence
number. It does that at most twice in a row, counting `moved` pages and
`moved` file answers together; the count goes back to zero only when the
store reads on its own (opening, a settled turn, Refresh), not when the
re-read listing arrives, so a listing that keeps going between a page and a
file read still ends in the error. A third `moved` shows the
listing in error with Retry, as a failed read does, so steady edits elsewhere
cannot keep the view loading.

When an applied listing has a new version, the store drops every file side it
holds: they belong to the old version. A `changes.readFile` answer is applied only
when its version is the shown listing's. A side is read in ranges from offset
0 and shown when its last range is in. The store reads at most two sides at
a time for each gateway, below the gateway's four concurrent change reads, so
a listing or guide read always has room; a side still waiting when the shown
version changes is not read.

## Nothing is left loading

Each side of a file has its own state below: a deleted file has only an old
side, an added file only a new one, and a `submodule` row has no text and is
never asked. `changed` can only come for the new side and `missing` only for
the old one, so a file can show its new side while its old side is missing.
The view asks for a side only when it has nothing for that side.

- A `changed` answer marks the side stale, which shows as loading, and calls
  `changes.list`, unless a read is already on its way, whose answer settles
  the side. The next applied listing clears every stale file, **even
  when its version is the one shown before**: an edit that was undone, or a
  save read halfway, gives the same version back, and keeping the stale entry
  would leave the side loading with nothing asking for it. The other side of
  the same file is not touched.
- A read can be refused (`changes_git_failed`) or lost (the socket closed,
  the gateway restarted). When that was the latest read, the listing shows
  an error with Retry, and a stale file shows an error too, not loading.
  Retry is a new read. A lost or refused `changes.readFile` answer shows that
  file in error with Retry the same way.
- A `changes.readFile` answer `moved` (the gateway no longer keeps the shown
  listing, or restarted) marks the side stale and reads the listing again,
  like `changed`, and counts toward the same at-most-twice bound as a
  `moved` page. While a read is already on its way it only marks the side
  stale and is not counted, so several sides answering `moved` at once, as
  after a gateway restart, send one read, not one each.
- A `missing` answer (the base side's blob is no longer in the repository)
  shows that the base side is not there. It asks nothing and is kept while the
  version stays, so the file is never asked again for that version. Only a
  listing with a new version clears it.

So `changed` only comes from a real edit, and a read it sends back to the
gateway that returns the same version needs an edit undone. That is what
stops a loop: a blob that is gone for good answers `missing`, not `changed`.

```mermaid
stateDiagram-v2
    [*] --> NotAsked
    NotAsked --> Loading: in view / changes.readFile
    Loading --> Ready: ready for the shown version
    Loading --> Missing: missing for the shown version
    Loading --> NotAsked: listing with a new version applied
    Loading --> Stale: changed or moved / changes.list
    Stale --> NotAsked: next listing applied, any version
    Stale --> Error: the latest read failed
    Loading --> Error: the file answer failed
    Error --> NotAsked: next listing applied, any version
    Ready --> NotAsked: listing with a new version applied
    Missing --> NotAsked: listing with a new version applied
```

```mermaid
sequenceDiagram
    participant V as Changes view
    participant S as Changes store
    participant G as Gateway
    V->>S: open
    S->>G: changes.list #1
    S->>G: changes.list #2 (turn settled)
    G-->>S: answer #2, version B, first page
    S->>G: changes.list #2, page(B, next)
    G-->>S: last page of B
    S-->>V: listing B
    G-->>S: answer #1, version A
    S-->>S: older than #2: dropped
    S->>G: changes.readFile(B, path, new, offset 0)
    G-->>S: changed
    S-->>V: file loading
    S->>G: changes.list #3
    G-->>S: answer #3, version B again (the edit was undone)
    S-->>V: stale file cleared and asked again
```

## Rules the model checks

[`ChangeVersions.tla`](../../../tla/services/desktop/workspace/ChangeVersions.tla)
models one conversation with one changed file whose contents stand for the
version, edits that can put back earlier contents, `changes.list` answers
landing in any order or never, file answers that can be lost, `changes.readFile` asked only for a file with
nothing, the gateway's hash check, a base blob that may be missing, and a
`changed` answer that reads the listing again. One read stands for all its
pages, and `moved` is modelled for a page and for a file with its bound,
`MaxMoves`, which is 1 in the model to stay inside the state bound (twice in
the store). The store starts with its opening read on its way. A file
answer `moved` is modelled only while the disk still matches the listing. The model's file is one side: the two
sides of a real file have the same rules and no rule joins them.

| Rule | Meaning |
|---|---|
| `NeverOlder` | The listing shown never goes back to an older request's answer: a ghost keeps what was shown before each listing applied. |
| `DiffIsShownVersion` | A diff shown belongs to the shown listing's version and has that version's text. |
| `NoStuckLoading` | A file or a listing shown loading always has an answer on its way. |
| `NoRetryLoop` | Reads sent by `changed` that come back with the same version are no more than the edits made. |
| `MovesBounded` | `moved`, for a page or a file, never sends the store round more reads in a row than the bound, counted by a ghost since the store last read on its own. |

Negative controls in
[`scripts/state-docs/probes/chat-details.mjs`](../../../../../scripts/state-docs/probes/chat-details.mjs):

| Control | Breaks |
|---|---|
| Apply listing answers in arrival order (with no edits, to stay inside the state bound) | `NeverOlder` |
| Keep a file's sides across a listing change | `DiffIsShownVersion` |
| Keep a stale file when the listing comes back with the same version | `NoStuckLoading` |
| Keep a file stale when the latest read fails | `NoStuckLoading` |
| Keep a file loading when its answer is lost | `NoStuckLoading` |
| Apply a file answer for another version | `DiffIsShownVersion` |
| Answer `changes.readFile` without hashing what was read | `DiffIsShownVersion` |
| Answer changed when the old side's blob is missing | `NoRetryLoop` |
| Read again after moved without a bound | `MovesBounded` |
| Keep a file loading when its answer is moved | `NoStuckLoading` |
| Reset the moved count when the re-read listing arrives | `MovesBounded` |

## What the model leaves out

Many files behave as one here, because every rule is per file, and one read
stands for its pages and one file answer for its ranges. The bounds are two
edits and three `changes.list` calls; when the bound on reads is spent, a
`changed` answer shows the file in error instead of reading again, which the
real store does not need. The gateway's guide check is
[its own page](../../gateway/change-guide-check.md).

## Model coverage

Disposition: direct model, implemented. [`changes.test.ts`](../../../../../src/desktop/workspace/model/changes.test.ts)
replays these actions against the store's reducer in random order, with each
side of a file on its own, and runs the controls against mutated reducers.
