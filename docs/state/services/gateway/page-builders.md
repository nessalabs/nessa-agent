---
id: gateway-page-builders
title: Build one app together
kind: statechart
status: proposed
parent: gateway
summary: Several people publish one app from their own computers, and nobody
  overwrites what another one published.
sources:
  - design/features/gateway/page-builders.md
diagramLinks: {}
model:
  spec: tla/services/gateway/PageBuilders.tla
  config: tla/services/gateway/PageBuilders.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T11:31:41.639Z
  config: tla/services/gateway/PageBuilders.cfg
  modelDigest: 1e23895675d1baea853bac6d45ff4bbb0368720a385d500539c27c96ae028160
  states: 684
  held:
    - NobodyOverwritten
    - HasIsTrue
    - NothingHidden
    - MineIsKnown
  broke: []
  unchecked: []
---
# Build one app together

Each builder has the app as an artifact in their own Nessa. Nessa pages has the
releases, says which one is live, and holds the one shared draft. This page is
about the order of steps between them.

```mermaid
stateDiagram-v2
    [*] --> UpToDate: copy of the live version taken
    UpToDate --> Changed: the builder or their agent edits
    Changed --> UpToDate: published, now live
    UpToDate --> Behind: someone else published
    Changed --> BehindChanged: someone else published
    Behind --> UpToDate: live version taken in
    BehindChanged --> BehindChanged: publish / refused, says who published
    BehindChanged --> Merging: live version taken in over a named version
    Merging --> Merging: another live version comes in on top
    Merging --> Changed: the agent wrote both changes into a new version
    Merging --> UpToDate: the builder keeps the live version
```

- This gateway writes down the digest of every release it made or took in for a
  page, and only ever adds to that. A version has a release in it when it, or a version it
  was edited from, has the same digest. The walk back stops at a version that was
  taken in, because that one replaced what was there.
- A publish goes ahead only when the version has the live release in it. The page's
  change number, read before that check, is sent with the switch, so a publish
  that lands in between is refused by Nessa pages.
- A new release is written down before the switch. After a stop the gateway then
  knows its own release when it finds it live.
- Taking the live version in adds it as the artifact's next version. Nothing
  is removed, so the builder's own change is still the version before it.
- It does so unasked only when the newest version here has been live. Otherwise
  the builder names the version they are about to merge.
- An edit is taken to keep what was there. A builder who brings back an older
  version of their own drops the rest on purpose.
- The shared draft is in [Test one draft together](page-draft.md).

## What can go wrong between two steps

| It happens | Then |
|---|---|
| Two builders publish at once | The second switch is refused. The answer says who published |
| Someone publishes after the check and before the switch | The change number moved, so the switch is refused |
| The answer to the switch is lost | The same request is sent again. The version is known to hold the live release, so nobody is told they are behind their own work |
| The gateway stops after a release was made and before the switch | Visitors see no change. Publishing again works |
| The gateway stops between writing the live version down and adding it | No version has its digest, so nothing changed. Taking it in again works |
| Another version goes live while a merge waits | It is added on top, and the same version of the builder still waits to be merged |
| The answer to taking it in is lost | The same request answers with the same version and release |
| Two windows take it in for the first time | One artifact is made, and both get it |
| The builder's agent writes while the live version is on its way | The version named is no longer the newest, so nothing is added |

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NobodyOverwritten` | Every edit that was ever live is in the live release. |
| `HasIsTrue` | A version said to have a release in it has all of it. |
| `NothingHidden` | The live version is only taken in unasked over a version that was live. |
| `MineIsKnown` | A release this gateway made and put live is always known as its own. |

Going back to an older release is left out: it removes edits on purpose. A
version that has the older release in it may then be published over it.

The negative controls are in
[page-builders.mjs](../../../../scripts/state-docs/probes/page-builders.mjs).
