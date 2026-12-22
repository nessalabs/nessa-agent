---
id: gateway-copy-follower
title: Keep a copy in Nessa Cloud
kind: statechart
status: mixed
parent: gateway
summary: One artifact's encrypted copy follows the artifact, survives a stop at
  any step, and is gone when it should be.
sourceRevision: "1950abae9b5c54285b31bf49a7c91372b772707b"
sources:
  - design/features/gateway/cloud-copies.md
  - crates/nessa-copies-core/src/artifact.rs
  - crates/nessa-copies/src/application/follower.rs
  - crates/nessa-copies/src/application/sending.rs
  - crates/nessa-copies/src/application/removing.rs
  - crates/nessa-copies/src/application/lock_again.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CopyFollower.tla
  config: tla/services/gateway/CopyFollower.cfg
modelCheck:
  sourceRevision: "6c8717b5b8908326a3b693744520470fcde2e927"
  checker: tlc-1.7.4
  date: 2026-12-22T11:22:54.494Z
  config: tla/services/gateway/CopyFollower.cfg
  modelDigest: 87122e3459b116c23308e8aa6783172d3a33e16a380cb3ac55177d11cac09130
  states: 1643
  held:
    - CopiedIsThere
    - NoneForgotten
    - CatchesUp
  broke: []
  unchecked: []
---
# Keep a copy in Nessa Cloud

The gateway that made an artifact keeps its copy. It compares each artifact's
change number with the one its copy is known to say, and does one thing at a
time. The chart follows one artifact while copies are on.
[Turning copies on and off](copy-standing.md) follows this computer's copies as a
whole.

```mermaid
stateDiagram-v2
    [*] --> NotThere
    NotThere --> MaybeThere: written down, then a new attempt
    MaybeThere --> Copied: saved, or the cloud already says this change
    Copied --> MaybeThere: the artifact changed, or the copy is missing
    MaybeThere --> Leaving: no longer to be copied
    Copied --> Leaving: no longer to be copied
    Leaving --> NotThere: a new attempt, then removed
    Leaving --> MaybeThere: to be copied again, always saved anew
```

On disk these are two facts: whether a copy may be there, and which change it is
known to say.

## What each order protects

- "May be there" is written before anything is sent. A stop between the cloud's
  save and the local record leaves a copy the gateway still knows to look for.
- The change is read before the content. A change made while the copy is being
  sent leaves the record behind, so it is sent next.
- A removal starts a new attempt first. A save that the gateway gave up on is
  then refused if it arrives after the removal.
- After a removal was tried, the copy is saved again even if the cloud still
  shows the right one, because the removal may still be on its way.
- A removal ends the attempt in the cloud. Another device that was locking the
  copy again can then not bring it back.
- A copy older than the one this gateway made last counts as missing, because the
  cloud may have been restored from a backup.

## Rules the model checks

[Turning copies on and off](copy-standing.md) has its own rules.

| Rule | Meaning |
|---|---|
| `CopiedIsThere` | What the gateway calls copied is what the cloud holds. |
| `NoneForgotten` | The gateway never loses sight of a copy it may have made. |
| `CatchesUp` | When changes and failures end, the copy says what the artifact says, or is gone if it should be. |

The recorded run follows one artifact through two changes, each a new version or
whether it is copied, and one failure or one other device that locks the copy
again. A wider run by hand on 2026-12-22, with `TurnsOn = 1`, `TurnsOff = 1`,
`Changes = 2`, `Failures = 2`, `Stops = 1` and `StartsOn = TRUE`, also checked
`NothingAfterOff` and `StoppedElsewhereStays` of the same file. It held every rule
over 893,039 states.

The cloud's side is the shelf in the
[copies contract](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/copies/copies.md),
which has its own model.

The negative controls are in
[copy-follower.mjs](../../../../scripts/state-docs/probes/copy-follower.mjs).
