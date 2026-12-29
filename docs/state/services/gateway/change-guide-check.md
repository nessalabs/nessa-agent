---
id: gateway-change-guide-check
title: Check a change guide against a fresh listing
kind: statechart
status: proposed
parent: gateway
summary: A guide is stored only when its version is the version of a listing
  that started after the guide arrived, so a guide never passes against a
  listing from before the agent's last edit.
sources:
  - docs/state/tla/services/gateway/ChangeGuideCheck.tla
  - docs/design/change-review.md
diagramLinks: {}
model:
  spec: tla/services/gateway/ChangeGuideCheck.tla
  config: tla/services/gateway/ChangeGuideCheck.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T09:34:02.765Z
  config: tla/services/gateway/ChangeGuideCheck.cfg
  modelDigest: 91d707679085dc65054d6c884589b746bfa817b5bb0b7fe83edd7b6168f0b5df
  states: 374
  held:
    - NeverOlderThanArrival
  broke: []
  unchecked: []
---
# Check a change guide against a fresh listing

The agent explains a change by writing a guide with `set_change_guide`; the
owner can do the same with `changes.setGuide`. Both go through one check,
described with the methods in [change review](../../../design/change-review.md).
[#1568](https://github.com/nessalabs/nessa-agent/issues/1568) builds it.
Status is proposed.

## Fresh means started after the guide arrived

A guide names the version it was written for. The check compares that
version with a fresh listing of the repository. Listings are costly, so one
runs per repository root at a time and requests share it. Sharing has one
rule: a request joins a listing only if that listing **started after the
request arrived**. A request that arrives while a listing is running waits for
the next one, which every later arrival shares.

Without that rule, the agent can edit a file, then send a guide written for
the version before the edit, and the check would pass against a listing that
began before the edit. The stored guide would claim a version the repository
had already left.

```mermaid
stateDiagram-v2
    [*] --> Waiting: guide arrives
    Waiting --> Joined: the next listing starts
    Joined --> Stored: listing ends, its version is the guide's
    Joined --> Stale: listing ends, another version / revision_moved
    Stored --> [*]
    Stale --> [*]
```

```mermaid
sequenceDiagram
    participant A as Agent
    participant G as Gateway
    participant L as Listing
    L->>L: listing 1 starts (version A)
    A->>A: edits a file (now version B)
    A->>G: set_change_guide(version A)
    G->>G: listing 1 started before the guide arrived: wait
    L-->>G: listing 1 ends (A), not shared with this guide
    G->>L: listing 2 starts
    L-->>G: listing 2 ends (B)
    G-->>A: revision_moved, current version B
```

## A guide to a pull request

`set_pull_guide` keeps a guide for a pull request under the repository's name and
the pull request's number. Its version stands for the head commit. There is no
listing to share: after the guide arrives, the gateway reads the head, every
changed file with the commit it belongs to (or the head again where GitHub does not
say), and keeps the guide only if the head never moved
and its version is the guide's. The app reads it with `changes.getPullGuide`, names
the commit it shows, and is told whether the guide was written for that one.

## Rules the model checks

[`ChangeGuideCheck.tla`](../../tla/services/gateway/ChangeGuideCheck.tla)
models one root, edits at any time, one listing at a time that reads the disk
as it starts, and a guide written for any version the writer saw.

| Rule | Meaning |
|---|---|
| `NeverOlderThanArrival` | A stored guide's version is never older than the repository when the guide was sent. |

| Control | Breaks |
|---|---|
| Join a listing that started before the guide arrived | `NeverOlderThanArrival` |

The control is in
[`scripts/state-docs/probes/chat-details.mjs`](../../../../scripts/state-docs/probes/chat-details.mjs).
The other checks (paths, coverage, part count, ranges, sequences, size) are
pure functions of the guide and the listing and are unit-tested by #1568.

## Model coverage

Disposition: direct model, proposed.
