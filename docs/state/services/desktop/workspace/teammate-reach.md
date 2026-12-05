---
id: desktop-workspace-teammate-reach
title: Open chats a colleague shared from their own gateway
kind: statechart
status: implemented
sourceRevision: "0a751c786693513689e2be88ba5ed2ad4d898cec"
parent: desktop-workspace
summary: A teammate's window reaches each personal gateway the organization
  offers them something on, through the teammate's own Mac, and lists what that
  gateway shares with them under Shared with you. Each chat opens in the
  window's own chat view over a guest-only gateway that is routed to and never
  listed. The window keeps, per gateway, only the newest read of the reach's
  generation, says the chats are away while the gateway is, and holds nothing
  once the reach ended or its offer went.
sources:
  - docs/state/tla/services/desktop/workspace/TeammateReach.tla
  - src/desktop/shares/model/reached.ts
  - src/desktop/shares/application/reached-gateways.ts
  - src/desktop/shares/adapters/reached-ports.ts
  - src/desktop/shares/adapters/reached-backing.ts
  - src/desktop/org-link/application/link-mac.ts
  - src/desktop/dependencies.ts
  - crates/nessa-auth/src/adapters/cedar/guest_call/policies.cedar
  - src/desktop/shares/ui/shared-with-you.tsx
  - src/desktop/shares/ui/shares-context.tsx
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
  - src/desktop/workspace/adapters/gateway/multi-gateway-source.ts
  - src/desktop/workspace/ui/panes/conversation.tsx
  - packages/nessa-client/src/application/guest-reach.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/TeammateReach.tla
  config: tla/services/desktop/workspace/TeammateReach.cfg
modelCheck:
  sourceRevision: "0a751c786693513689e2be88ba5ed2ad4d898cec"
  checker: tlc-1.7.4
  date: 2026-12-05T08:32:14.270Z
  config: tla/services/desktop/workspace/TeammateReach.cfg
  modelDigest: b4fe96f65189773630998016498f8cf2602aaff5976321b93d24b18f445f9667
  states: 640
  held:
    - TypeOK
    - WithdrawnHoldsNothing
    - EndedHoldsNothing
    - ChatsFromThisReach
    - NewestApplied
    - AwayShown
    - LiveNotAway
    - KeptUntilTold
  broke: []
  unchecked: []
---
# Open chats a colleague shared from their own gateway

A colleague shares a chat on their own Mac with a teammate in the
organization, and their window offers it through the organization's gateway
([link the Mac and keep its offers](org-offer-keeper.md)). This page covers the
teammate's side: their window finds the offer, reaches the colleague's gateway
through the teammate's own Mac, and opens the chat
([bridge a teammate's window](../../auth/auth-guest-bridge.md)).

## Who owns what

| Fact | Owner | How the window learns it |
| --- | --- | --- |
| Which personal gateways have something for the teammate, and what each is called | the organization's gateway (`share.offers`) | read when the window opens, is focused, and every half minute |
| Whether a gateway is live, away or ended | the reach (`guestReaches` in `@nessa/client`) | told on each change |
| What a gateway shares with the teammate | that gateway (`share.received` over the live bridged session) | read when the reach turns live, on the same occasions as the offers, and after any refusal in one of its chats |
| Which chats of a gateway the window holds, and whether they are away | the window (`reachedGateways`) | derived from the two above |

The organization the window reaches through is the one the teammate's Mac is
linked to, and only while the window is signed in to it: the bridge runs from
the Mac's link. The reaches are started over the window's client of that
organization and its client of the Mac; when either client is replaced (its
connection gave up and a new one was made), every reach is let go and started
again over the new clients, as a new generation. While the Mac says it is
linked but the window can't reach that organization (signed in, but its
connection is down), the window keeps every reach and everything it holds,
and reads the offers again once it can. The Mac saying it is linked no more,
or the window no longer signed in to the organization it is linked to (signed
out, or its sign-in refused), lets every reach go.

Reads of the offers, and the ending of every reach, run one at a time: new
reaches start only once the ones before have hung up, so an old reach's
hang-up never cuts a new bridge to the same gateway. Stopping (Shared with
you's provider going away) ends every reach and holds nothing; the next read
starts again. The bridged sessions connect with the window's own
credential, so only the app's window reaches; a browser's cookie session has
no guest route and lists only what the Mac itself shares.

## One reached gateway

```mermaid
stateDiagram-v2
    [*] --> Opening: an offers read names it (new generation)
    Opening --> Live: the bridge opens
    Live --> Live: share.received answered (newest of this generation)
    Live --> Away: P left the relay
    Live --> Opening: the bridge closed
    Away --> Opening: after a pause
    Opening --> Ended: refused for good
    Live --> Ended: refused for good
    Opening --> [*]: no longer offered
    Live --> [*]: no longer offered
    Away --> [*]: no longer offered
    Ended --> [*]: no longer offered
```

- A gateway newly offered starts a generation of its own, opening, holding
  nothing. One the offers stop naming is let go with all the window held for
  it, its source taken out.
- An answer is taken only while its generation is held and live, and only
  when newer than the read held. A read asked before the gateway was
  withdrawn and offered again is dropped.
- While the gateway is not live and the window holds chats from it, each says
  it is away (`SessionSummary.away`, the gateway's name): the chat keeps what
  it last showed and its foot says "*name* is away. This chat opens again
  when it's back." Its row under Shared with you adds "Away".
- An ended reach holds nothing: its chats leave the window, and an offers
  read that still names the gateway does not start it again.

## Guest-only gateways

Each reach of a held gateway has a conversation source of its own
(`gatewaySource` over a connect that answers the reach's live session, waits
while it opens, and refuses while it is away). The reach alone owns that
session: the source is lent a handle whose `close` leaves it open, so a
connect the source gave up on, or the source's own disposal, never ends the
reach. The window's conversations route to it under
`guest:<gatewayKey>.<generation>` like any remote gateway, so a new reach's
chats never meet revisions the window kept of an earlier one, but the index
never lists it (`listed: false`): the source holds only the guest chats the
window tells it, which open in the window's one chat view with the access the
share gives. Reads, comments and sends go over the bridge; a refusal reads the
gateway's shares again. Everything else a chat asks of its gateway (held
files, outputs, changes, issues) finds the gateway's client through one
lookup: a reached gateway first, then the registry. Pictures are read back
over the bridge this way; the guest methods allow `artifact.read`, which the
colleague's gateway decides by the share like any shared read, and refuses
for a chat not shared.

Each gateway's shares are read as far as Shared with you has asked (eight
pages of 32 at first; Show more reads eight more, from every gateway). A read
cut short keeps the chats it left out, as the window's own does.

Shared with you lists the window's own shares, then each reached gateway's
chats, marked by who offered the gateway and named by the gateway's offer
title with the access and, while away, "Away". While a gateway held has not
answered yet, the page does not say nothing is shared. An offer without a title names its gateway "A teammate’s
gateway". A reached gateway's projects and issues are not listed: a guest
session reads chats only.

## Model

`TeammateReach.tla` has one gateway, two generations and two reads. The
organization's offer comes and goes, the organization goes out of reach and
comes back, the Mac's link ends (or the window signs out of its
organization), the reach moves as the library moves it, and
reads are asked and answered in any order. Its invariants:

- **WithdrawnHoldsNothing**: a gateway the window no longer holds has no chats.
- **EndedHoldsNothing**: a reach that ended holds no chats.
- **ChatsFromThisReach**: the chats held were read in the reach's own
  generation.
- **NewestApplied**: the read held is the newest the generation took.
- **AwayShown**: chats held while the gateway is not live say it is away.
- **LiveNotAway**: a live gateway's chats do not.
- **KeptUntilTold**: the window keeps a gateway until an offers read or the
  end of the link says otherwise, so an organization out of reach drops
  nothing.

Eight negative controls (`scripts/state-docs/probes/teammate-reach.mjs`) each
remove one guard, and each breaks a rule:

- taking a read asked in an earlier generation
- taking an older read after a newer one
- taking a read while the reach is not live
- keeping the chats of a reach that ended
- keeping the chats of a gateway no longer offered
- saying nothing when the gateway is away
- still saying away once it is live again
- letting go while the organization can't be reached

`reached.test.ts` covers the reducer, `reached-gateways.test.ts` the loop with
its sources, and the stress step `teammateReach` the whole path: a colleague's
gateway, the organization's relay, the window's own Mac and its bridge, down
to the picture in the colleague's turn read back over the bridge.
