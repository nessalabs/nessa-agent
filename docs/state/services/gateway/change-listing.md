---
id: gateway-change-listing
title: List a repository's change once for everyone waiting
kind: statechart
status: implemented
parent: gateway
summary: One listing runs per repository root; a request joins only a listing
  that starts after it arrived, and guide writers hold the root's guide lock
  from before they wait until they store.
sources:
  - docs/state/tla/services/gateway/ChangeListing.tla
  - docs/design/change-review.md
  - crates/nessa-changes/src/application/listings.rs
  - crates/nessa-changes/src/application/service.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ChangeListing.tla
  config: tla/services/gateway/ChangeListing.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T09:24:00.939Z
  config: tla/services/gateway/ChangeListing.cfg
  modelDigest: a19677cbb0b78c291aa463e6cde06899aea7c1536a2ca4dba90ead5c4e507e5d
  states: 1019
  held:
    - NeverOlderThanArrival
    - StoredNeverRegresses
    - NoOrphanJoined
    - JoinedIsRunning
  broke: []
  unchecked: []
---
# List a repository's change once for everyone waiting

Every `changes.*` method and both agent tools need the list of what changed in
a repository. Listing runs git and hashes files, so one listing runs per
repository root at a time and every request waiting for it shares it. A chat with
a worktree of its own counts from [where its work goes](chat-work.md), so requests
share a listing only when they also count from the same start. This
page is the gateway's side of
[change review](../../../design/change-review.md); the check a guide goes
through is [check a change guide](change-guide-check.md), and this model adds
the requests that are not guides and the order guides are stored in.
[#1568](https://github.com/nessalabs/nessa-agent/issues/1568) built it.

## Who owns what

| Fact | Owner |
|---|---|
| Which listing runs for a root, and who waits for it | `Listings` in `nessa-changes` (one entry per root and start) |
| The rows and their version | the listing computation (`Listing::new`), and nothing else |
| Which guide is stored for a root | the guide store, written only while the root's guide lock is held |
| Which folder a conversation has | `ConversationService::conversation_folder` |
| Which listings a page or file read may use | `Kept` in `nessa-changes`: the four a root used most recently, sixteen in all, none unused for ten minutes |

## A request and its listing

```mermaid
stateDiagram-v2
    [*] --> Waiting: request arrives
    Waiting --> Joined: the next listing starts
    Joined --> Answered: the listing ends
    Answered --> [*]
```

A request that arrives while a listing runs does not join it: that listing
read the disk before the request was sent, and may be from before the agent's
last edit. It waits for the next listing, which starts when the running one
ends and which every request waiting by then shares. A listing that fails
answers every request that joined it with the same failure.

## Kept listings

Every listing that ends is kept by root and version, and so is used again
each time it serves a page or a file. A page or file read names a version:
it is answered from the kept listing of that version for the root the
conversation's folder is in now, or `moved` when there is none. A kept
listing is only ever read, never changed, so the order of reads does not
matter; what matters is that a read never reaches a listing of another root,
and the key is the root resolved for this request, not anything the request
says.

## A guide and the lock

```mermaid
sequenceDiagram
    participant W1 as Guide writer 1
    participant W2 as Guide writer 2
    participant L as Listings (root)
    participant S as Guide store
    W1->>W1: take the root's guide lock
    W1->>L: wait for the next listing
    W2->>W2: wait for the guide lock
    L-->>W1: listing 1 (version A)
    W1->>S: store guide for A
    W1->>W1: let go of the lock
    W2->>L: wait for the next listing
    L-->>W2: listing 2 (version B)
    W2->>S: store guide for B
```

A guide writer takes the root's guide lock before it waits for a listing and
lets go of it only after it stored the guide or refused it. Without the lock,
a guide checked against listing 1 could be stored after a guide checked
against listing 2, and the older one would win.

## Rules the model checks

[`ChangeListing.tla`](../../tla/services/gateway/ChangeListing.tla) models one
root, edits at any time, two guide writers, reads that take no lock, and one
listing at a time that reads the disk as it starts.

| Rule | Meaning |
|---|---|
| `NeverOlderThanArrival` | A stored guide was checked against a listing that started after it was sent. |
| `StoredNeverRegresses` | A guide checked against an earlier listing never replaces one checked against a later one. |
| `NoOrphanJoined` | When no listing runs, no request is left waiting on one. |
| `JoinedIsRunning` | A request is joined only to the listing that runs now. |

| Control | Breaks |
|---|---|
| Join the listing already running when the guide takes the lock | `NeverOlderThanArrival` |
| End a listing without answering the read that joined it | `NoOrphanJoined` |
| Check and store guides without the root's guide lock | `StoredNeverRegresses` |

The controls are in
[`scripts/state-docs/probes/changes-service.mjs`](../../../../scripts/state-docs/probes/changes-service.mjs).
`crates/nessa-changes/tests/application/listings.rs` replays
`NeverOlderThanArrival`, `NoOrphanJoined` and `JoinedIsRunning` against the
real `Listings` in a random order. `StoredNeverRegresses` is the guide lock's
rule: `ChangesService::set_guide` takes the root's lock before its listing and
lets go only after the store, and only the model checks it.

## Model coverage

Disposition: direct model, implemented.
