---
id: desktop-workspace-shared-reach
title: Open work shared from any gateway the window reaches
kind: statechart
status: implemented
sourceRevision: "59920b0750a338c5d73cfcc4e3ae9b78f4c3619e"
parent: desktop-workspace
summary: Chats, projects and issues shared with the person are listed and opened
  by the gateway that shared them, whichever way the window reaches it (the Mac
  it is signed in to, or a colleague's own gateway through the Mac's guest
  bridge). Each gateway answers what it shares for itself; the window keeps the
  newest read of each gateway's generation, and an open view of shared work
  reads only its own gateway, in the generation it was opened in.
sources:
  - docs/state/tla/services/desktop/workspace/SharedReach.tla
  - src/desktop/shares/model/reached.ts
  - src/desktop/shares/application/reached-gateways.ts
  - src/desktop/shares/adapters/reached-ports.ts
  - src/desktop/issues/ui/issue-detail.tsx
  - src/desktop/shares/ui/shares-context.tsx
  - src/desktop/shares/ui/shared-access.tsx
  - src/desktop/shares/ui/shared-with-you.tsx
  - src/desktop/shares/ui/shared-project.tsx
  - src/desktop/shares/ui/shared-issue.tsx
  - src/desktop/dependencies.ts
  - crates/nessa-auth/src/adapters/cedar/guest_call/policies.cedar
  - crates/nessa-gateway/src/product/issue_access.rs
  - crates/nessa-gateway/src/product/state.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/SharedReach.tla
  config: tla/services/desktop/workspace/SharedReach.cfg
modelCheck:
  sourceRevision: "625e75e282d0e7937d16cf99ba5a0adfa861eb1b"
  checker: tlc-1.7.4
  date: 2026-12-06T04:04:57.742Z
  config: tla/services/desktop/workspace/SharedReach.cfg
  modelDigest: 657068ed37cdf3f413172b12af31147a23944224406b01a455913e0bcebfc890
  states: 1637
  held:
    - TypeOK
    - WithdrawnHoldsNothing
    - ListedFromThisGeneration
    - KeptAcrossReconnect
    - RoutedHome
    - EndedInItsGeneration
    - EndedUntilListedAgain
    - ListedAgainShowsLive
  broke: []
  unchecked: []
---
# Open work shared from any gateway the window reaches

Sharing across Macs matters only for work a person owns themselves: what a
team or the organization owns already lives on the organization's gateway,
which every member's window signs in to. This page is the one path the
window takes for both: a **reached gateway** is any gateway the window talks
to, by one of two routes.

- **Signed in**: the Mac, and any gateway in the registry the window has a
  credential for. Its generation is the account it is signed in as.
- **Bridged**: a colleague's own gateway, reached through the person's Mac
  ([open chats a colleague shared](teammate-reach.md)). Its gateway id is
  `guest:<key>.<route>`: the route stays across client restarts, and each
  restart is a new generation of the reach.

Either route gives the window three things for that gateway: a client, a
conversation source (a bridged one is never listed), and `shares.listReceived`,
what the gateway shares with the person. Which work the person may read,
comment on or use is decided by that gateway alone, from its own share rows;
the route never widens it. A guest owns nothing there: every issue call from
a guest names its owner, and a board is never the guest's own
(`board_access`), whatever the share says.

## Who owns what

| Fact | Owner | How the window learns it |
| --- | --- | --- |
| What a gateway shares with the person | that gateway (`shares.listReceived`) | read when the window opens, is focused, every half minute, and after any refusal |
| A shared project's chats | that gateway (`shares.listSessions`, each row admitted by its own share) | asked after each newer read, for each project it shares |
| Which methods a guest may call at all | the gateway's manifest (`guest: true`), decided by Cedar `guest_call` | refused `not_allowed` otherwise |
| Whether a guest's share-admitted issue write still holds | the gateway, under `shared_hold`: guest roster, registry, owner moves, share rows, the order every path takes | refused `not_allowed` |
| Which gateway an open view reads | the view (`gatewayId` on its open target) | fixed when it opens |

## One open view

```mermaid
stateDiagram-v2
    [*] --> Open: opened as a gateway's read lists it
    Open --> Open: a read of another gateway (ignored)
    Open --> Away: its gateway drops (what it holds stays)
    Away --> Open: the same account or reach is back
    Open --> Ended: a whole read of its gateway, newer than the view, lists it no more
    Open --> Ended: its gateway is signed out of, withdrawn, or its reach ended
    Away --> Ended: its gateway is withdrawn
    Ended --> Open: a read of its gateway, asked after it ended, lists it again
    Ended --> [*]: Close
```

- Every lookup of shared work, and every "access ended", takes the gateway
  id: `useSharedPlace(gatewayId)` gives the view its own gateway's read,
  project chats and away state, and nothing of any other gateway.
- A read ends the view only in the generation it was opened in; a read taken
  after signing in as another account never does. A bridged gateway's
  generation here is its route: a client restart keeps the route and the
  open view, and a complete read of the restarted reach that no longer lists
  the work ends it.
- Once a view shows Ended it stays ended, even if the gateway's reach starts
  again, until a read of its own gateway, in the generation it was opened
  in and asked after it ended, lists the work again. Then the share is back
  and the view shows the work live again, with nothing to close and reopen.
  On the window's own gateway this is [Shared with you](shared-with-you.md)'s
  rule that a view shows its access ended only while the newest answer says
  the share is gone (`EndedOnlyWhenGone`); the latch here adds only that a
  reach started again with nothing read keeps the view ended.
- While the gateway is away the view keeps what it showed and says "*name*
  is away", the same note a bridged chat shows. An open issue holds its
  unsent comment while the editor is unavailable and restores it when
  the gateway returns.
- A chat link in a directly shared issue opens the session on the issue's
  gateway when that session is available to the workspace.
- The linked organization names the person who offered the gateway and
  any organization-qualified comment author. The directory matches both
  the organization and the principal id.
- Share updates from another gateway leave the open project's task
  subscription in place.
- The client for a gateway id is one lookup (`clientOf`): the Mac's own
  client, the reach's bridged session for `guest:`, or the registry's client.
  Issues, outputs, changes and held files of shared work all go through it.

## What is not shared

`changes.*` and `attachments.*` stay owner-only by Cedar on every gateway; a
guest calls only methods the manifest marks `guest: true`.

## Verification

[The shared-work eval story](../../../../../verification/eval/enterprise/stories/shared-work-preview.ts)
covers the draft, chat link, member names and task subscription. These
desktop behaviors sit outside the reach lifecycle model.

`SharedReach.tla` checks two gateways (one signed in, one bridged), reads in
flight across sign-out, sign-in, reconnect and a restart of the bridged
reach on its route, and one open view:

- **WithdrawnHoldsNothing**: a gateway let go lists nothing.
- **ListedFromThisGeneration**: what is held was read in the gateway's
  current generation.
- **KeptAcrossReconnect**: a reconnect as the same account keeps the read.
- **RoutedHome**: the view ends only by its own gateway's read.
- **EndedInItsGeneration**: a read ends the view only in the generation it
  was opened in.
- **EndedUntilListedAgain**: a view that showed its access ended shows the
  work live again only while its own gateway, in the view's generation,
  lists it: a reach that starts again on the same route with nothing read
  yet keeps it ended.
- **ListedAgainShowsLive**: once a read asked after the view ended lists the
  work again, the view shows it live.

The window latches every view; the model checks the latch on the bridged
gateway (a grant given back on the signed-in one takes a third read,
past the state cap).

Each has a probe that breaks the step it rests on
(`scripts/state-docs/probes/shared-reach.mjs`). The bridged reach's own
steps are [TeammateReach](teammate-reach.md)'s.
