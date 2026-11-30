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
  date: 2026-11-30T14:16:30.929Z
  config: tla/services/desktop/workspace/IssuesCounts.cfg
  modelDigest: e513fec301d2ff55a37ae825d32bd5f7b58f68a19df24851ebf14e98449fb20a
  states: 1367
  held:
    - TypeOK
    - NoLeak
    - EndedShowsNothing
    - QuietAgrees
    - CardsAgree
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
5. **Cards follow access, so the feed never resumes.** The owner-wide feed
   skips the cards of projects the person may not read, so what the window
   holds depends on access at the time. A resume from a cursor would keep
   whatever was skipped, so every open of this feed is a fresh snapshot.
   The feed remembers each project whose cards it skipped; when a pass finds
   one readable again it ends, and the window opens a fresh snapshot. A
   frame's cursor is its last card, never a skipped change after it.

```mermaid
stateDiagram-v2
    [*] --> Live: subscribed / pass sends the first list
    Live --> Live: change or timer / pass, send if different
    Live --> Down: subscription ended or connection lost / keep the last list
    Down --> Opening: subscribe again / told forgotten, first pass may send
    Opening --> Opening: list arrives / hold the newest
    Opening --> Live: answered / apply the held list
    Live --> Down: a skipped project is readable again / feed ends
    Live --> Ended: refused / clear the list
```

## Bounded rule model

The model follows one project (every rule can break with one), open counts
up to one, one issue change, two changes of access (taken away and given
back), one drop before any change of access, one refusal before any change
of access, and at most one list on the wire. The server's subscription
number, the last list it sent, the projects it skipped, its wake and the
frames on the wire are modeled; frames on the wire survive a drop, and the
gateway opens a new subscription, and may send on it, before the window has
its answer. For cards it keeps one fact per project: whether the window
holds every change of it. It checks that no list names a project the person
could not read when it was sent (`NoLeak`), that a refused feed shows
nothing (`EndedShowsNothing`), that with nothing on the way and nothing left
to pass the window shows the store's counts (`QuietAgrees`), and that it
then holds every change of every project the person may read
(`CardsAgree`). Resuming instead of a fresh snapshot, or staying open when a
skipped project is readable again, breaks `CardsAgree`.

It leaves out liveness (that the timer and delivery do run), the order and
paging of cards, which follow
[Follow a project's issues on the board](issues-view.md), several gateways
(each is its own feed and list), and the size of a list (rule 4). The model
checks design safety on a finite state space, not the Rust or the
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
