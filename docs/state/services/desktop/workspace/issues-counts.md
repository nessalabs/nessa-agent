---
id: desktop-workspace-issues-counts
title: Count every project's open issues for the sidebar
kind: statechart
status: implemented
parent: desktop-workspace
summary: The Issues sidebar reads one owner-wide feed per gateway. The gateway
  sends issue.counts, a whole list of the projects the person may read with
  their open counts, and the window keeps only its current subscription's list.
sources:
  - docs/state/tla/services/desktop/workspace/IssuesCounts.tla
  - crates/nessa-gateway/src/product/subscription/issues.rs
  - src/desktop/issues/model/issue-copy.ts
  - src/desktop/issues/application/usecases/follow-project.ts
  - src/desktop/issues/ui/issues-sidebar.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/IssuesCounts.tla
  config: tla/services/desktop/workspace/IssuesCounts.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T13:54:56.793Z
  config: tla/services/desktop/workspace/IssuesCounts.cfg
  modelDigest: c37974ab5c68d9c06f0928514ac0983deb75ec5cecdbc9653b15df3474e3926f
  states: 737
  held:
    - TypeOK
    - NoLeak
    - EndedShowsNothing
    - QuietAgrees
  broke: []
  unchecked: []
---
# Count every project's open issues for the sidebar

In the Issues layout the sidebar shows **Issues** with the open count of
every project, and each project with its own open count. Following every
project's feed to count them does not scale, so each gateway offers one
**owner-wide feed**: `issue.subscribe` without a project. It carries the
same `issue.changed` frames as a project's feed, for every project the
person may read, and one more event, `issue.counts`.

The issues store owns the counts. The feed counts and the window only shows
what the feed sent:

1. **Whole lists, not changes.** `issue.counts` names every project the
   person may read that has issues, with its open count (`todo`, `working`,
   `review`, `backlog`; not `done` or `canceled`). A list replaces the one
   before it. A project missing from the list is not shown, and the
   owner-wide list hides its cards too.
2. **A pass decides.** The feed runs a pass after it opens, after every
   change to the owner's issues and every 60 seconds. A pass checks access
   for each project, counts, and sends the list only when it differs from
   the last list this subscription sent. A new subscription has sent
   nothing, so its first pass always sends. The timer is how a change of
   access, which wakes nothing, reaches the list.
3. **One subscription's list.** The window keeps the list on the owner-wide
   copy, stamped with the copy's feed number. A list from any other
   subscription, or one that arrives once the copy is not live, is dropped.
   While the feed reconnects the last list stays. The gateway can send on
   a new subscription before the window has its answer, so the window holds
   the newest list that arrives before the answer and applies it with the
   answer; dropping it would leave the old list, since the gateway does not
   send the same list twice. A refused feed clears it.
4. **Whole or nothing.** A list is never cut to fit a frame. The schema
   allows 1024 projects, more than the 1000 channels an owner can make plus
   the default project, and 1024 of the widest entries fit one frame. A
   list that would not fit ends the feed instead of hiding projects.

```mermaid
stateDiagram-v2
    [*] --> Live: subscribed / pass sends the first list
    Live --> Live: change or timer / pass, send if different
    Live --> Down: subscription ended or connection lost / keep the last list
    Down --> Opening: subscribe again / told forgotten, first pass may send
    Opening --> Opening: list arrives / hold the newest
    Opening --> Live: answered / apply the held list
    Live --> Ended: refused / clear the list
```

## Bounded rule model

The model follows one project (every rule can break with one), open counts up to one, one issue change,
one change of access, one drop and one refusal. The server's subscription
number, the last list it sent, its wake and the frames on the wire are
modeled; frames on the wire survive a drop, and the gateway opens a new
subscription, and may send on it, before the window has its answer. It checks that no list names a
project the person could not read when it was sent (`NoLeak`), that a
refused feed shows nothing (`EndedShowsNothing`), and that with nothing on
the way and nothing left to pass, the window shows the store's truth
(`QuietAgrees`). Quiet needs the timer's pass after a change of access,
which is why a timer that does not pass breaks it.

It leaves out liveness (that the timer and delivery do run), the cards on the owner-wide feed, which follow
[Follow a project's issues on the board](issues-view.md), several gateways
(each is its own feed and list), and the size of a list (a page holds every
project; lists are bounded by the number of projects an owner has). The
model checks design safety on a finite state space, not the Rust or the
TypeScript. The negative controls are in
[issues-desktop.mjs](../../../../../scripts/state-docs/probes/issues-desktop.mjs).

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section
remain outside verification.

Source review scope: design written before the code at `13c0a336`. A model
result establishes bounded design safety only. Browser appearance and
interaction were not checked.
