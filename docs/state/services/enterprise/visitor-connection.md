---
id: enterprise-visitor-connection
title: "Connect a visitor's window to a sibling organization"
kind: statechart
status: implemented
parent: enterprise
summary: "A visitor's window holds its own key and dials resource org B
  directly. It carries a statement from its home org A that binds the person to
  that key. B opens the connection only while its own offer to that person is
  live and names the revision the window dialed for, and only for the key the
  window proved. A withdrawal closes the person's connections, an expired
  statement closes its connection, and a closed connection opens again only
  through a new dial."
sources:
  - crates/nessa-gateway/src/product/visitor.rs
  - crates/nessa-enterprise/src/link/visitor/roster.rs
  - packages/nessa-client/src/presentation/visitor-reach.ts
  - packages/nessa-client/src/transport/dialed-wire.ts
  - docs/state/tla/services/enterprise/VisitorConnection.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/visitor-sessions.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/VisitorConnection.tla
  config: tla/services/enterprise/VisitorConnection.cfg
  steps:
    Init: "B's offer to p is live at revision 1, and no window has dialed."
    Withdraw: "B withdraws its offer and closes every open connection of p in the
      same step."
    Remake: "B makes the offer again under a new revision."
    DialB: "A window of p that sees a live offer asks A for a statement and dials B,
      naming the offer revision it read. w1 may carry the statement signed for
      w2's key instead."
    DialX: "The window of r, to whom B offered nothing, dials B and is decided at
      once."
    Decide: "B decides a dial: its offer is live, for that person, at the revision
      the dial names, and the statement names the proved key and has not
      expired."
    Refresh: "On an open connection the window presents a fresh statement for its
      own key before the old one expires."
    Close: "B closes a connection for a reason of its own."
    Tick: "Time passes. A statement ages; a connection whose statement expires
      closes, and a dial still on its way may arrive too late."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-07T01:43:14.674Z
  config: tla/services/enterprise/VisitorConnection.cfg
  modelDigest: 08fc733ff7c07475bb07f3124e6ad79ddb93e822ce0fc9c0ac7d507662040272
  states: 868
  held:
    - TypeOK
    - SessionNeedsLiveOffer
    - KeyBoundToPerson
    - StaleDialDropped
    - NoConnectionPastStatement
    - ClosedStaysClosed
    - Witness
  broke: []
  unchecked: []
---
# Connect a visitor's window to a sibling organization

Person p belongs to org A. Org B shared something with p. B records that as
an offer: a pointer that says "B shared something with p". An offer is
identified by (resource org, person, offer revision). The enterprise carries
the offer to p's orgs, so p's window learns of it from A. The window then
connects to B directly. A never relays the traffic.

When B withdraws an offer and makes it again, the new offer gets a new
revision, and it may point at different work. That is why B drops a dial
that names an older revision: it was made for work the person may no longer
be offered.

This is the window's side of [visitor session](visitor-session.md), which
owns whether B accepts the statement's signer and person at all. It follows
the same shape as [guest bridge](../auth/auth-guest-bridge.md): a statement
bound to a key, a dial, and answers of an older reach dropped by number. The
difference is that the window holds the key itself and dials B with no
gateway of its own in between.

## Who owns what

| Fact | Owner | Everyone else |
| --- | --- | --- |
| The offer to p, live or withdrawn, and its revision (an offer is resource org, person and revision) | B | A keeps a carried copy; the window reads that copy and names its revision when it dials |
| Each connection and the statement it rests on | B | The window learns of a close when B closes it |
| Who is signed in to the window that asks for a statement | A | A binds the statement to that person and that window's key |
| The window's key | The window | B sees only the proof of it |

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Dialing: sees a live offer, gets a statement, dials B
    Dialing --> Open: B accepts the dial
    Dialing --> Idle: B refuses (no live offer, older revision, other key, expired)
    Open --> Open: refreshed with a fresh statement before expiry
    Open --> Closed: B withdraws the offer
    Open --> Closed: the statement expires
    Open --> Closed: B closes it
    Closed --> Dialing: a new dial with a fresh statement
```

## The connection

```mermaid
sequenceDiagram
    participant W as p's window
    participant A as home organization A
    participant B as organization B
    W->>A: visitors.listOffers
    A-->>W: B, whom it offered (p or p's team), the offer's revision
    W->>A: visitors.attest (toward B, the window's key)
    A-->>W: statement, B's address
    W->>B: open /visitor/session at B's address
    B-->>W: visitor.challenge (nonce)
    W->>B: visitor.prove (key, whom, revision, signature)
    B-->>W: ok
    Note over W,B: from here on the ordinary product connection
    B-->>W: connection.challenged
    W->>B: connection.authenticate (the statement as credential)
    B-->>W: connection ready
    W->>B: guests.refresh (a fresh statement, before the old one expires)
```

B publishes its address to the enterprise, and A hands it out with the
statement. The window signs that address with the nonce, so a proof made for
one organization is worth nothing at another. After the proof nothing is
special to a visitor: the same handshake, the same serving loop and the same
follows, with fewer methods and each call decided by the share.

## What B checks

At a dial, all against B's own facts and the proof the window gave:

1. B's offer to the statement's person is live. A withdrawal B has already
   processed refuses the dial, even one that left the window before it.
2. The offer's revision is the one the dial names. A dial made for an offer
   that was withdrawn and made again is dropped, not opened.
3. The statement names the key the window proved. A statement signed for
   another window's key is refused, even another window of the same person.
4. The statement has not expired by the time the dial arrives.

At a refresh, B checks the fresh statement the same way and that the offer
is still live. A refresh only extends an open connection. It never opens a
closed one: that takes a new dial.

Only the home org can bind a key to a person. B cannot tell whose window a
key belongs to; only A knows who is signed in to the window that asked. B
trusts that binding through A's signed statement, and nothing else.

Two windows of one person may both be connected. Each has its own key and
its own statement, and B keeps both connections. A statement for one
window's key never opens the other.

## Rules

- `SessionNeedsLiveOffer`: after B has processed a withdrawal, no connection
  is open for a person with no live offer from B.
- `KeyBoundToPerson`: a connection is open only for the key the statement
  names, and that key is held by a window of the statement's person.
- `StaleDialDropped`: a dial for an older offer revision never opens a connection.
- `NoConnectionPastStatement`: an open connection always rests on a statement
  that has not expired. A window keeps it open past that only by refreshing first.
- `ClosedStaysClosed`: a connection B closed is not opened again without a new dial.

## What is dropped as stale

- A dial that names an older offer revision, by B's own offer revision.
- A dial whose statement expired on the way.
- A statement on an open connection, at its expiry, unless a fresh one
  replaced it first.

## Bounded rule model

One resource org B, one offer to p, made at most twice. Windows w1 and w2
belong to p; wx belongs to r, another member of A, to whom B offered
nothing. w1 may dial with the statement A signed for w2's key. Each window
asks for its statement as it dials or refreshes, so the statement is folded
into the dial. A statement lives two ticks; a dial in flight either arrives
in time or too late. wx's dial is decided as it arrives, since its timing
matters to no rule. Both of p's windows may be connected at once, each on
its own key and statement. Deadlock checking is off.

The statement's signer, target org and B's view are
[visitor session](visitor-session.md)'s. The network path to B's address and
the key proof itself are not modelled.

## Model coverage

Disposition: direct model. The bounded rule model section names the modelled
owner slice and finite abstraction.

Excluded: all exclusions stated in the Bounded rule model section remain
outside verification.

## Negative controls and witnesses

`scripts/state-docs/probes/visitor-connection.mjs` turns off one check at a time.

| Probe | Expected to break |
| --- | --- |
| Open a dial that arrives after the offer was withdrawn | `SessionNeedsLiveOffer` |
| Open a connection for a person B made no offer to | `SessionNeedsLiveOffer` |
| Keep connections open when B withdraws the offer | `SessionNeedsLiveOffer` |
| Open a connection on a statement that names another window's key | `KeyBoundToPerson` |
| The home org binds a window's key to a person not signed in to it | `KeyBoundToPerson` |
| Open a dial that names an older offer revision | `StaleDialDropped` |
| Open a dial whose statement expired on the way | `NoConnectionPastStatement` |
| Keep a connection open after its statement expires | `NoConnectionPastStatement` |
| A refresh reopens a connection B closed | `ClosedStaysClosed` |
| Witness: a visitor's window connects | `Witness` |
| Witness: two windows of the same person are connected | `Witness` |
| Witness: an open connection is refreshed with a fresh statement | `Witness` |
| Witness: a window reconnects after its statement expired | `Witness` |
| Witness: the offer is withdrawn while a window is dialing | `Witness` |
| Witness: a dial for an older offer revision is in flight after the offer was made again | `Witness` |
| Witness: a withdrawal closes an open connection | `Witness` |
