---
id: auth-guest-bridge
title: Bridge a teammate's window to a personal chat
kind: statechart
status: proposed
summary: The teammate's own gateway L holds a dedicated guest key and bridges
  their window's session to the owner's personal gateway P through the org
  relay. The window reads the org's offers, asks O for a statement for L's guest
  key, hands it to L (guests.dial) and opens the bridged session with the dial's
  ticket. Answers of an older offers read are dropped, L keeps the newest
  statement, a hang-up closes every bridge, and away is shown only when the
  relay says P is not connected to it.
parent: auth
sources:
  - docs/state/tla/services/auth/GuestBridge.tla
diagramLinks: {}
model:
  spec: tla/services/auth/GuestBridge.tla
  config: tla/services/auth/GuestBridge.cfg
  steps:
    Init: Nothing is offered, the window has read nothing, L holds no dial, and P is
      on the relay.
    SetOffer: The owner shares with Kai, or stops; O keeps or drops the offer.
    SetRelay: P sleeps or wakes, and leaves or rejoins the relay.
    ReadOffers: The window reads O's offers. A read that starts reaching P starts a
      new reach; one that stops hangs up.
    Ask: The window asks O for a statement for L's guest key; O signs only while an
      offer reaches Kai.
    Answer: O's answer arrives. One of an older reach is dropped; otherwise the
      window hands it to L (guests.dial), which keeps the newer statement and
      refreshes P with it on an open bridge.
    Expire: L's clock passes the held statement's end; new bridges are refused.
    Upgrade: L takes the window's bridged session and, with a live statement, joins
      P through the relay.
    Retry: An away reach tries again after a pause.
    Close: The bridge closes.
    RefreshRefused: P refuses the statement L refreshed the bridge with; L closes the bridge.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T22:12:14.338Z
  config: tla/services/auth/GuestBridge.cfg
  modelDigest: a4f58688fc1a9b3c3cd00afe5191090ec08aca866bf997374e27b1b6705e8cf8
  states: 476
  held:
    - TypeOK
    - NoBridgeWithoutDial
    - HangUpSticks
    - NewestStatement
    - ShownHonest
    - NotStuck
    - BridgeOpenedLive
  broke: []
  unchecked: []
---
# Bridge a teammate's window to a personal chat

This is the teammate's side of [reaching a teammate's personal chat as a guest](auth-guest-session.md) (phase G-L of track G; the plan is `/mnt/project-files/enterprise-track-g/plan.md`). P decides every read and turn ([guest session](auth-guest-session.md)); O decides whom it signs for and the org relay whom it joins ([org attest](auth-org-attest.md)). This page owns only what Kai's own gateway L and Kai's window do to get there.

Authorities, each read where it is used and never copied:

| Fact | One authority | Everyone else |
| --- | --- | --- |
| Which gateways have something for Kai | O's offers (`shareOffers.list`) | The window's reach for each, numbered by generation |
| The org's keys and relay, as L trusts them | L's org link (`organization.link`, the same link P has) | L verifies statements and dials the relay from it, never from what a caller sends |
| The guest key | L's guest key store: one Ed25519 key made on first ask, never the native or peer key | `guests.getKey` answers its public half |
| The statement presented to the relay and to P | L's dial for (person, gateway): the newest statement handed to it | The window hands each new one to L and keeps none; it never sends a statement to P |
| The one bridge to P for a person | L's dial | A second window of the same person replaces it |
| Whether P is connected to the relay | The relay's live table | The bridge passes its answer on as `gateway_away`; nobody keeps it |
| What Kai may read or do on P | P (shares + statement) | The window shows what P's `shares.listReceived` answered |

```mermaid
stateDiagram-v2
    [*] --> Signing: an offers read reaches P
    Signing --> Opening: O signs and L takes it (guests.dial)
    Opening --> Live: P admits the bridged session
    Opening --> Away: the relay says P is not connected
    Opening --> Signing: L refused the bridge, or the relay refused
    Away --> Signing: after a pause
    Live --> Live: refresh halfway to the statement's end
    Live --> Signing: the bridge closed
    Live --> Ended: replaced by another window, or P ended the person's reach
    Signing --> [*]: no_offer, or a read without P
    Live --> [*]: a read without P hangs up
```

## L: the guest key, dials and the bridge

L must be linked to the organization (`organization.link`, as P is). L's guest methods and bridges are for the one principal of L that made the link (`linked_by` of the link row; the decision is the Cedar policy `guest_bridge.linker` in `nessa-auth` `adapters/cedar/guest_bridge`, given the caller and the link's `linkedBy`): a call from any other credential, even one that may manage credentials, is refused `not_allowed` (journaled as a denied call), a bridge it opens is closed `guest_ended` after a denied `guests.dial` record, and a link made by another principal drops every dial as an unlink does. Every guest method refuses `organization_not_linked` otherwise. Linking takes the gateway's possession proof: `organization.proveGateway {organizationId, person}` on the gateway (owner only) signs, at its own clock's now, that this person of the organization may register it (once linked, only for the same organization, `organization_mismatch`, and the person its registration names, `person_mismatch`; `organization.link` refuses a registration for another person the same way, deciding against the held link under the same lock as its write, so two concurrent links cannot both pass), and answers `{gatewayKey, proof, provedAtMs}` for `organization.attestGateway` at O, whose registration `organization.link` then holds.

- `guests.getKey {}` answers `{guestKey}`. The key is made once, when native pairing starts, and kept in its own private directory beside native pairing's. L never presents its native key as a guest.
- The guest methods need `sharing.manage`, and `organization.link` needs `organization.manage`: L's owner, whose org person L's link registration names. That person is the only one L's guest key stands for, and every window of theirs shares one dial per gateway.
- `guests.dial {gatewayKey, statement}` keeps the dial for that gateway. L accepts only a statement that verifies against its link's keys, names its link's organization, the person its link registration names, L's own guest key and `gatewayKey`, and has not expired by L's clock (`statement_*` refusals). An older statement than the held one (registry revision, then signing time) is not an error: L keeps the newer and answers `{path}` all the same. `path` is `/guest/<gatewayKey>/connection`. When L takes a newer statement and a bridge is open, L sends `guests.refresh` with it on the bridge; when P refuses it, L closes the bridge with `guest_retry`. Dials are held under the link's organization and person: when L is unlinked, or linked again for another person, every dial is dropped and its bridge ends (`guest_ended`); L checks this on every guest method, on `organization.link` and `organization.unlink`, and on each bridge recheck. A dial ends at `guests.hangUp {gatewayKey}`, and L drops a dial whose statement has expired by its clock and that has no bridge. L holds at most `MAX_GUEST_DIALS` dials (`guest_limit_reached` past that).
- `GET /guest/<gatewayKey>/connection` is a product session on L first: L sends its own challenge, and the window authenticates with its own L credential, exactly as on `/connection` (the Origin is checked the same way). L refuses it with `guest_retry` unless that credential may manage credentials and L holds a dial for the gateway with a statement that is live by L's clock. Then L joins the relay from its link (`Connect{K}`, the dial's statement as `Credential`, the guest key's proof over the challenge), opens TLS pinned to K with the guest key, selects `openGuest`, and sends P the window's own `connection.authenticate` with its `nonce` replaced by P's challenge and its `credential` by the dial's statement. P's refusal of it is not passed on: L closes the window with the rewritten close. P's answer goes back to the window as it is: its `credentialId`, audience and methods are P's, and the bridged client does not compare them with its L credential. From then on L copies product frames both ways, at most `MAX_PAYLOAD_BYTES` each. L's own requests on the bridge use ids starting `nessa-l:`; L keeps their answers, and answers `invalid_request` itself to any window frame whose id starts so or whose method is `connection.*` or `guests.*`, so only L presents a statement. Attachment uploads are not bridged: guest sessions do not offer them.
- A new bridge to the same gateway closes the older one with `guest_ended`, also while the older one is still dialing or authenticating: L races the whole setup against the lease, so a replaced bridge never reaches P. Every write to P is bounded by the gateway's write timeout (`guest_retry` past it). L re-checks the credential that opened a bridge with its registry every 30 seconds and closes the bridge with `credential_revoked` once it is revoked.
- L's clock only refuses new bridges. A live bridge ends when P ends the session (P's clock, P's rules), when the dial ends, or when either side closes.
- The bridge's L socket is journaled like every socket (entered, each denied call, ended), and each of its records names the gateway it bridges. A refused admission is a denied `guests.dial`. Its end record carries why the lease ended: `hung_up` with the person who called `guests.hangUp` as initiator, `replaced` by a newer bridge, `unlinked` when L's link stopped holding the dial, `refresh_refused` when P refused a newer statement (P's refusal of `guests.refresh` ends the lease with that cause, and the lease end closes the bridge `guest_retry`), otherwise `closed`.

Every close the window sees on a bridged session says whose it is. L's own credential keeps the codes it has on `/connection` (4001 to 4004). Three new reasons are the bridge's:

| Reason | Code | Retryable | When |
| --- | --- | --- | --- |
| `guest_away` | 4011 | yes | the org relay answered `Offline`: P is not connected to it |
| `guest_retry` | 4012 | yes | L holds no live dial for the person, the relay answered `NoAnswer` (the org relay also says that for a statement it refused), the join or TLS failed, P closed without a termination (also when it serves no guests), P closed with `credential_expired`, a retryable code or `server_shutdown`, or P refused a refresh |
| `guest_ended` | 4013 | no | P refused or ended the guest otherwise (`authentication_failed`, `credential_revoked`, `authorization_lost`, `protocol_incompatible`; P closes a live guest with `authorization_lost` at once when its owner unlinks it or a newer session of the person replaces it), the person hung the dial up, or another window of the person took the bridge |

L rewrites every close P sends into one of these, so a P code never reads as L's. The bridged client runs without the managed session's own reconnect: `guestReach` alone decides when to try again.

## The window: one reach per gateway

`guestReaches` in `@nessa/client/internal` is the one owner of this loop; the stress step and the desktop both use it. It opens bridged sessions with the window's bearer credential only: a browser-cookie window has no guest route yet, and `guestReaches` refuses it. A reach lives from the offers read that first reaches the gateway until one that no longer does; that span is its generation.

| Event | Reach | What happens |
| --- | --- | --- |
| offers read reaches K, no reach | none | start a reach (new generation): sign |
| offers read does not reach K | any | `guests.hangUp`, end the reach, drop its chats |
| the window stops its reaches | any | every reach ends the same way: `guests.hangUp`, after a dial still answering has settled |
| offers read reaches K again while the old reach is still ending | ending | the new reach starts only after the old one's `guests.hangUp` settled, so that hang-up can never end the new dial |
| O answers an older generation | any | dropped |
| O answers | signing | `guests.dial`, then open the bridged session |
| O refuses `no_offer` or `not_a_member`; `guests.dial` refuses `organization_not_linked` or `guest_limit_reached` | any | ended for this generation |
| `guests.dial` refuses `statement_expired`, `statement_not_yet_valid` or `statement_unknown_signer` | signing | sign again once; a second refusal ends it for this generation |
| O answers `unavailable`, L `unavailable`, or the connect failed in a way the client calls retryable | any | sign again with bounded backoff |
| any other refusal or close the client does not call retryable | any | ended for this generation |
| P admits the bridged session | opening | live: `shares.listReceived` on it is what Kai sees from P |
| `guest_away` | opening | away; sign again after a pause |
| `guest_retry` or a retryable close | opening, live | sign again at once, then with bounded backoff |
| `guest_ended` | any | ended for this generation: a later offers read that still reaches K does not restart it, so two windows do not take turns |
| refresh tick, half of `untilMs - serverNowMs` from O's answer (O's own clock; at least 1 s) | live | sign, `guests.dial` (L refreshes P) |

One window per person is the case this serves. A second window of the same person takes the bridge and the first ends; a hang-up from either ends the person's dial, and the other's reach signs again.

## Rules

- `NoBridgeWithoutDial`: a bridge exists only under a held dial, and presents the dial's statement (L closes it when P refuses a refresh).
- `BridgeOpenedLive`: a bridge is opened only with a statement L's clock held live.
- `HangUpSticks`: after a read that no longer reaches P, L holds nothing for it, and no answer of an earlier reach brings it back.
- `NewestStatement`: L holds the newest statement handed to it.
- `ShownHonest`: the window shows live only with a bridge, anything only while its newest read reaches P, and away only when the relay said P is off it while L held a live statement.
- `NotStuck`: the window is never left opening with nothing in flight for its reach.

## Model coverage

One gateway P, one person with one window, two reaches, three statements. Two windows of a person, the close-code rewriting, reserved request ids and the credential checks are Rust tests. P's own checks (expiry, newest, shares) are [guest session](auth-guest-session.md)'s; the relay's admission is [org attest](auth-org-attest.md)'s. Deadlock checking is off.

## Negative controls

`scripts/state-docs/probes/guest-bridge.mjs` removes one check at a time; each must break a rule:

- apply O's answer to an older reach (`HangUpSticks`)
- keep the dial when an offers read no longer reaches P (`HangUpSticks`)
- keep the bridge open when the dial ends (`NoBridgeWithoutDial`)
- do not refresh an open bridge with a newer statement (`NoBridgeWithoutDial`)
- let L take an older statement (`NewestStatement`)
- show away when L refuses the bridge (`ShownHonest`)
- open a bridge with a statement L's clock says expired (`BridgeOpenedLive`)
- leave the window opening when L refuses the bridge (`NotStuck`)
