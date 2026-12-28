---
id: desktop-workspace-teammate-reach
title: Open chats a colleague shared from their own gateway
kind: statechart
status: implemented
sourceRevision: "5c1293b601c279a66e4224d1472fa38889d1ec9c"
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
  - src/desktop/shares/adapters/visited-ports.ts
  - src/desktop/shares/application/reached-together.ts
  - src/desktop/org-link/application/link-mac.ts
  - src/desktop/dependencies.ts
  - crates/nessa-auth-adapters/src/cedar/guest_call/policies.cedar
  - src/desktop/shares/ui/shared-with-you.tsx
  - src/desktop/shares/ui/shares-context.tsx
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
  - src/desktop/workspace/adapters/gateway/multi-gateway-source.ts
  - src/desktop/workspace/ui/panes/conversation.tsx
  - packages/nessa-client/src/application/guest-reach.ts
  - packages/nessa-client/src/presentation/visitor-reach.ts
  - crates/nessa-gateway/src/product/socket.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/TeammateReach.tla
  config: tla/services/desktop/workspace/TeammateReach.cfg
modelCheck:
  sourceRevision: "f5dc09ce0edbff761ce6753a6361066d4baa77a4"
  checker: tlc-1.7.4
  date: 2026-12-05T10:59:44.466Z
  config: tla/services/desktop/workspace/TeammateReach.cfg
  modelDigest: 3752d756c3df4a65ff45d22a5d141ac26338d4e24a52c77efead0132f791a244
  states: 1016
  held:
    - TypeOK
    - WithdrawnHoldsNothing
    - EndedHoldsNothing
    - ChatsFromThisReach
    - NewestApplied
    - AwayShown
    - LiveNotAway
    - KeptUntilTold
    - OneRouteWhileHeld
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
| Which personal gateways have something for the teammate, and what each is called | the organization's gateway (`shareOffers.list`) | read when the window opens, is focused, and every half minute, only when the gateway advertises `shareOffers.list` and `organization.attestGuest` in `ConnectionReady.methods` |
| Whether a gateway is live, away or ended | the reach (`guestReaches` in `@nessa/client/internal`) | told on each change |
| What a gateway shares with the teammate | that gateway (`shares.listReceived` over the live bridged session) | read when the reach turns live, on the same occasions as the offers, and after any refusal in one of its chats |
| Which chats of a gateway the window holds, and whether they are away | the window (`reachedGateways`) | derived from the two above |

The organization the window reaches through is the one the teammate's Mac is
linked to, and only while the window is signed in to it: the bridge runs from
the Mac's link. The reaches are started over the window's client of that
organization and its client of the Mac; when either client is replaced (its
connection gave up and a new one was made), every reach is hung up and
started again over the new clients, as a new generation. Each gateway keeps
its entry, its route, its source and its chats, which say it is away until the
new reach is live; a read asked in the earlier generation is not taken. An
open chat stays open through it. While the Mac says it is
linked but the window can't reach that organization (signed in, but its
connection is down), the window keeps every reach and everything it holds,
and reads the offers again once it can. The Mac saying it is linked no more,
or the window no longer signed in to the organization it is linked to (signed
out, or its sign-in refused), lets every reach go.

Reads of the offers, and the ending of every reach, run one at a time: new
reaches start only once the ones before have hung up, so an old reach's
hang-up never cuts a new bridge to the same gateway (a hang-up names only the
gateway, and would end the new reach for good). Every step of an ending is
bounded by its own request or connect timeout. The offers are read again
whenever the set of organizations the window is connected to changes, as well
as when Shared with you opens, on focus, and every half minute. Stopping (Shared with
you's provider going away) ends every reach and holds nothing; the next read
starts again. The bridged sessions connect with the window's own
credential, so only the app's window reaches; a browser's cookie session has
no guest route and lists only what the Mac itself shares.

## One reached gateway

```mermaid
stateDiagram-v2
    [*] --> Opening: an offers read names it (new generation)
    Opening --> Live: the bridge opens
    Live --> Live: shares.listReceived answered (newest of this generation)
    Live --> Away: P left the relay
    Live --> Opening: the bridge closed
    Away --> Opening: after a pause
    Opening --> Ended: refused for good
    Live --> Ended: refused for good
    Live --> Opening: clients replaced (new generation)
    Away --> Opening: clients replaced (new generation)
    Ended --> Opening: clients replaced (new generation)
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
  read that still names the gateway does not start it again. Reaches started
  again over replaced clients do try it again, as a new generation under the
  same route.
- An offer of the window's own Mac (a person offering it to a team they are
  in) is not reached: the Mac never reaches itself as a guest.

## Other organizations

An organization of the same enterprise that shares something with the person is
reached the same way, by a second set of reaches under the same rules
(`visitedPorts`), and both sets are shown as one list (`reachedTogether`). What
differs is who tells the window about it and how it gets there:

| | A colleague's own gateway | Another organization |
| --- | --- | --- |
| Named by | `shareOffers.list` of the organization the Mac is linked to | `visitors.listOffers` of every gateway the window is signed in to, the first that names an organization, or the one an open visit was made through |
| Key and title | the gateway's key, the offer's title | the organization's id and name |
| Vouched for by | `organization.attestGuest` | `visitors.attest`, for a key the window makes and keeps to itself |
| Connection | through the person's own Mac | the window dials the organization's address itself ([visitor connection](../../enterprise/visitor-connection.md)) |
| Needs a Mac | yes | no: a browser window visits too |

Every read of the offers has the home organization ask the enterprise for its
newest view first, waiting at most two seconds, so an open window shows a new
share at its next read (every 30 seconds, and when the window is looked at
again). Each attempt reads the offers again, so it dials with the revision the offer
has now. An organization that is no longer named ends its reach. If it is
named again, the next read of the offers starts a new one. Every other
failure is tried again after a pause, because the window can't tell a refusal
that will pass (the organization has just started, or its view is behind)
from one that won't.

A visit belongs to the sign-in it was made through: the gateway that named the
organization, over the client the window had there. It is renewed only through
that one. While that gateway is away, or its offers were not read whole, the
visit stays; the other gateways and their visits go on. Once the window is
signed out there, or has a new client there (perhaps signed in as someone
else), the visit ends, and the read that follows at once starts it over with
the sign-in the window has now, holding none of the earlier visit's chats. A statement that could not be renewed
is asked for again after one second, then with growing pauses, inside the time
the old one still has.

## Guest-only gateways

Each held gateway has a conversation source of its own for as long as it is
held (`gatewaySource` over a connect that answers the reach's live and open
session, waits while it opens or its session has closed, and refuses while it
is away or ended; every connect while waiting shares one wait). The reach
alone owns that session: the source is lent a handle whose `close` leaves it
open, so a connect the source gave up on, or the source's own disposal, never
ends the reach. The window's conversations route to it under
`guest:<gatewayKey>.<route>`, the route given when the gateway was first held
and kept through every new reach, like any remote gateway. A gateway offered
again after it was withdrawn gets a new route and a new source, so its chats
never meet revisions the window kept of the earlier one. The index never lists
it (`listed: false`): the source holds only the guest chats the
window tells it, which open in the window's one chat view with the access the
share gives. Reads, comments and sends go over the bridge; a refusal reads the
gateway's shares again. Everything else a chat asks of its gateway (held
files, outputs, changes, issues) finds the gateway's client through one
lookup: a reached gateway first, then the registry. Pictures are read back
over the bridge this way; the guest methods allow `artifacts.read`, which the
colleague's gateway decides by the share like any shared read, and refuses
for a chat not shared.

Each gateway's shares are read as far as Shared with you has asked (eight
pages of 32 at first; Show more reads eight more, from every gateway). A read
cut short keeps the chats it left out, as the window's own does.

Shared with you lists the window's own shares, then each reached gateway's
chats, marked by who offered the gateway and named by the gateway's offer
title with the access and, while away, "Away". While a gateway held is live
and has not answered (and its read has not failed), or is still opening for
the first time, the page does not say nothing is shared. An offer without a title names its gateway "A teammate’s
gateway". A reached gateway's projects and issues are listed and opened
as [shared work from any reached gateway](shared-reach.md) says.

## Model

`TeammateReach.tla` has one gateway, two generations and two reads. The
organization's offer comes and goes, the organization goes out of reach and
comes back, the Mac's link ends (or the window signs out of its
organization), the reach moves as the library moves it, and
the window's clients are replaced (the reaches start again), and reads are
asked and answered in any order. Its invariants:

- **WithdrawnHoldsNothing**: a gateway the window no longer holds has no chats.
- **EndedHoldsNothing**: a reach that ended holds no chats.
- **ChatsFromThisReach**: every read taken was asked in the generation it was
  taken in.
- **OneRouteWhileHeld**: a gateway's chats keep the route they were first
  given for as long as the gateway is held.
- **NewestApplied**: the read held is the newest the generation took.
- **AwayShown**: chats held while the gateway is not live say it is away.
- **LiveNotAway**: a live gateway's chats do not.
- **KeptUntilTold**: the window keeps a gateway until an offers read or the
  end of the link says otherwise, so an organization out of reach drops
  nothing.

Ten negative controls (`scripts/state-docs/probes/teammate-reach.mjs`) each
remove one guard, and each breaks a rule:

- taking a read asked in an earlier generation
- taking an older read after a newer one
- taking a read while the reach is not live
- keeping the chats of a reach that ended
- keeping the chats of a gateway no longer offered
- keeping the chats of every gateway once the link ended
- saying nothing when the gateway is away
- still saying away once it is live again
- letting go while the organization can't be reached
- giving a gateway's chats a new route when its reach starts again

`reached.test.ts` covers the reducer, `reached-gateways.test.ts` the loop with
its sources, and the stress step `teammateReach` the whole path: a colleague's
gateway, the organization's relay, the window's own Mac and its bridge, down
to the picture in the colleague's turn read back over the bridge.
