---
id: desktop-provider-discussion
title: Read a provider task's discussion
kind: statechart
status: implemented
parent: desktop-workspace
sourceRevision: 511795aa8b6d9e710967e38c9a27fece9f0d3d0f
summary: Opening a provider task reads its description and comments once, at the
  committed version, through the guarded board read. Only the latest read for
  the open task paints, a recheck that sees a change reads again, and a source
  switch, close or hidden window drops what was shown.
sources:
  - docs/state/tla/services/desktop/workspace/ProviderDiscussion.tla
  - src/desktop/issues/ui/provider-cards.tsx
  - src/desktop/issues/application/usecases/watch-provider-review.ts
  - src/desktop/issues/adapters/gateway/issue-gateway.ts
  - crates/nessa-gateway/src/providers/board.rs
  - crates/nessa-gateway/src/product/provider_board.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ProviderDiscussion.tla
  config: tla/services/desktop/workspace/ProviderDiscussion.cfg
modelCheck:
  sourceRevision: "511795aa8b6d9e710967e38c9a27fece9f0d3d0f"
  checker: tlc-1.7.4
  date: 2026-12-16T19:41:45.688Z
  config: tla/services/desktop/workspace/ProviderDiscussion.cfg
  modelDigest: 76c22d02bb760127e46a66bcd896781bfe5f05b5a2185aae44ec60fa5b79007c
  states: 1048
  held:
    - TypeOK
    - ContentOnlyWhenShown
    - ShownIsCurrentSource
    - ShownWasAuthorized
    - LatestRequestOnly
    - EmptyIsDistinct
    - ShownHasComments
    - AnswerMatchesRequest
    - ClosedHoldsNothing
    - HiddenHoldsNothing
  broke: []
  unchecked: []
---
# Read a provider task's discussion

A project whose tasks come from a configured provider shows each task in a
read-only dialog. The dialog's lower half is the task's discussion: the
description, then every current comment, oldest first, as inert Markdown.
The rule is
[PROVIDER-023](../../../../../design/features/issues/providers.md).

## Who owns what

| Fact | Owner |
| --- | --- |
| Comments and their order at one version | The provider's issue read, checked against `$defs/issue` |
| Who may read them now | The guarded board read in `provider_board.rs`: project admission, source version and checkpoint before and after the exchange |
| Revoked for this task | A shareable, correlated `revoked` reply to `visible` or `read` of the opened issue. Cedar refusal answers the same `forbidden` |
| Which answer paints | `useProviderCards`: one request counter for the discussion, keyed by source, project, feed and task |
| When to read again | The shared five-second recheck in `watch-provider-review.ts`, with the same ten-second deadline as linked reviews |

Nothing is saved. The gateway never sends a partial discussion: a frame,
schema or duplicate comment id failure answers unavailable, and an answer
over the Product payload limit (`MAX_PAYLOAD_BYTES`) answers
`response_too_large`. Board admission is the grant: the description and
comments are part of the issue the board already shows, so no separate
Cedar action applies, unlike linked reviews.

## States

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Loading: open task
    Loading --> Shown: latest read, comments
    Loading --> Empty: latest read, no comments
    Loading --> Revoked: forbidden
    Loading --> Unavailable: any other failure
    Loading --> Loading: earlier read answers (dropped)
    Shown --> Loading: recheck changed or failed, window hidden
    Empty --> Loading: recheck changed or failed, window hidden
    Loading --> Loading: window hidden or shown again
    Unavailable --> Loading: Try again
    Shown --> Closed: close or source switch
    Empty --> Closed: close or source switch
    Loading --> Closed: close or source switch
    Unavailable --> Closed: close or source switch
    Revoked --> Closed: close or source switch
```

Hiding the window while a discussion is shown, empty or loading drops it and
any read in flight, holds Loading without asking and reads again when the
window is shown. Unavailable and Revoked stay as they are while hidden.
A source switch means a new source version. A sync that only moves the
checkpoint keeps the open task and its discussion. Revoked offers no retry; closing and
reopening the task reads again.

## Bounded rule model

The model follows one open task through up to three reads, two sources and
one added comment, with access revoked and regranted and the window hidden
and shown at any time, and one answer in flight. The gateway answers with what it holds when it answers;
the window paints only the answer to its latest request for the current
source. It checks that content shows only as Shown, that a shown or empty
discussion belongs to the current source and was answered with access, that
the painted answer is the latest request's, that Empty and Shown differ by
whether there are comments, that Closed holds nothing and that a hidden
window shows no discussion. It checks a
finite state space only, not the TypeScript or Rust code. The negative
controls are in
[issues-desktop.mjs](../../../../../scripts/state-docs/probes/issues-desktop.mjs).
