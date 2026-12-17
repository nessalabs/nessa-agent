---
id: desktop-provider-slot-view
title: Keep a provider issue's slot page current in the window
kind: statechart
status: proposed
parent: desktop-workspace
summary: The window reads an opened provider issue's issue.details slot page
  with numbered requests, paints only the newest request's answer from behind
  the fence it was told of, asks again when its feed tells of a newer issue
  version, and closes the slot when the feed tells of a source switch or lost
  access. With no page offered it paints the plain issue.
sources:
  - docs/state/tla/services/desktop/workspace/ProviderSlotView.tla
  - src/desktop/issues/model/provider-slot.ts
  - src/desktop/issues/ui/provider-slot.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ProviderSlotView.tla
  config: tla/services/desktop/workspace/ProviderSlotView.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T08:42:26.274Z
  config: tla/services/desktop/workspace/ProviderSlotView.cfg
  modelDigest: b55dd5b7cf0ca5f8e28dd1765f650cce065be7831c5f2ef3be33cdfe18904768
  states: 1318
  held:
    - PaintedIsTold
    - PaintedMatchesOffer
    - PaintedWasReal
  broke: []
  unchecked: []
---
# Keep a provider issue's slot page current in the window

[Show a provider's slot page on an issue](provider-slot.md) says what a slot
page may do and what the gateway admits. This page is the window's side: the
gateway holds the truth, and the window hears of it late, in order, through
the issue feed.

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Loading: issue opened (request n)
    Loading --> Shown: answer to request n, page offered, same fence
    Loading --> Plain: answer to request n, no page, same fence
    Loading --> Loading: feed tells of a newer version (request n+1)
    Shown --> Loading: feed tells of a newer version (request n+1)
    Plain --> Loading: feed tells of a newer version (request n+1)
    Loading --> Closed: feed tells of a new fence
    Shown --> Closed: feed tells of a new fence
    Plain --> Closed: feed tells of a new fence
    Shown --> Closed: issue closed
```

| Fact | Owner | The window |
| --- | --- | --- |
| The issue's version, and whether its provider offers a page | the gateway, from the saved mirror and `provider_describe` | paints a copy of one answer |
| The fence: the project's source and the person's access | the gateway | closes when told it moved |
| Which answer may be painted | the slot's newest request number | drops every other |

The fence covers both a source switch and lost access, because both close the
slot the same way. An answer from past a fence the window has not been told of
yet is dropped, not painted: the feed's news of that fence arrives after it
and closes the slot. While it loads again, the slot keeps painting what it
had, so a new version does not flash the plain card.

Each answer with a page opens a page instance at the gateway
([Show a provider's slot page on an issue](provider-slot.md)). The window ends
every instance it does not paint: the one it stops painting when a newer page
or a close replaces it, and an answer it drops or no longer waits on
(`src/desktop/issues/ui/provider-slot.tsx`).

## Model coverage

The [model](../../../tla/services/desktop/workspace/ProviderSlotView.tla)
lets the gateway answer each read at any later moment with what is true then,
lets answers arrive in any order, and lets the version and the fence move
between every step. It checks that what a settled slot (Shown or Plain) paints
is never older than what the window was told, is from behind the fence it was
told of, is never ahead of the gateway, and is a page exactly when the
provider offered one for that version. A slot asking again keeps its older
paint behind the same fence until the answer comes; the model leaves that
paint out, and the reducer's test checks it stays behind the fence. The reducer in `src/desktop/issues/model/provider-slot.ts` replays the
same steps in a random-order property test.
