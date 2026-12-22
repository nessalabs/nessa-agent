---
id: gateway-copy-follower
title: Keep a copy in Nessa Cloud
kind: statechart
status: proposed
parent: gateway
summary: One artifact's encrypted copy follows the artifact, survives a stop at
  any step, and is gone when it should be.
sources:
  - design/features/gateway/cloud-copies.md
diagramLinks: {}
model:
  spec: tla/services/gateway/CopyFollower.tla
  config: tla/services/gateway/CopyFollower.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T09:51:42.857Z
  config: tla/services/gateway/CopyFollower.cfg
  modelDigest: bd4218bea4151f9e37a0b987f18ee69f0402bcf4866da7b06f43371ff6fa3309
  states: 1686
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

## Rules the model checks

[Turning copies on and off](copy-standing.md) has its own rules.

| Rule | Meaning |
|---|---|
| `CopiedIsThere` | What the gateway calls copied is what the cloud holds. |
| `NoneForgotten` | The gateway never loses sight of a copy it may have made. |
| `CatchesUp` | When changes and failures end, the copy says what the artifact says, or is gone if it should be. |

The recorded run follows one artifact through a new version, two changes of
whether it is copied, and one failure. A wider run by hand on 2026-12-22, with
`TurnsOn = 1`, `TurnsOff = 1`, `Revisions = 1`, `Toggles = 2`, `Failures = 2`,
`Stops = 1` and `StartsOn = TRUE`, also checked `NothingAfterOff` and
`StoppedElsewhereStays` of the same file. It held every rule over 774,247 states.

The cloud's side is the shelf in the
[copies contract](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/copies/copies.md),
which has its own model.

The negative controls are in
[copy-follower.mjs](../../../../scripts/state-docs/probes/copy-follower.mjs).
