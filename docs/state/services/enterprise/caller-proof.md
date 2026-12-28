---
id: enterprise-caller-proof
title: "Accept a call to the served authority only from who it proves to be"
kind: statechart
status: proposed
parent: enterprise
summary: "Every call to a served authority carries one proof: an organization
  key's signature over a claim that names the client certificate of the
  connection, this authority's origin, the organization, the exact request, a
  fresh nonce and, for an enterprise admin, the change at its revision. The
  authority rebuilds the claim from what it observed and checks, in one order,
  the channel, the statement, a key the store already holds for that
  organization (for a join, its enterprise of one's; an organization it does not
  hold joins with an issued invite and the keys it brings), the claim, the nonce
  and the admin's ID token, whose nonce is that change's intent and whose person
  is a member of the relaying organization."
sources:
  - docs/state/tla/services/enterprise/CallerProof.tla
  - docs/design/enterprise-layer/contracts.md
  - crates/nessa-enterprise/src/domain/caller_proof.rs
  - crates/nessa-enterprise/src/application/caller.rs
  - crates/nessa-enterprise/src/infrastructure/caller_proof.rs
  - crates/nessa-enterprise/src/infrastructure/served/caller.rs
  - crates/nessa-auth/src/domain/org_statement.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/CallerProof.tla
  config: tla/services/enterprise/CallerProof.cfg
  steps:
    Init: "No call has been made; the store holds A's key and B's key; A and B share
      one deployment's connection. The run follows A, or N, which the store does
      not hold."
    MakeCall: "A signs a proof over its channel, an authority, a request and a fresh
      nonce, and sends the call to that authority."
    MakeAdminCall: "A's admin asks for a change and an ID token whose nonce is its
      intent; A relays it under a proof naming the same change."
    Join: "A signs a join with the key its enterprise of one holds, naming its keys
      in the acceptance."
    RelayForOtherChange: "A's gateway relays its admin's token with another change,
      under a fresh proof of its own over that change."
    Accept: "The authority runs the check on a frame A sent, a frame the hostile
      party altered or resent, one it built and signed itself, or the join of an
      organization the store does not hold."
    NewTerm: "A new leader starts with an empty seen set."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-28T03:49:42.475Z
  config: tla/services/enterprise/CallerProof.cfg
  modelDigest: 126f465d390299fdd19aed97b84a800c4ca094d3d8e11c217b6ae5adfe6e430c
  states: 266
  held:
    - TypeOK
    - ChannelBound
    - OrganizationBound
    - AdminIntentBound
    - AdminRelayedByOwnOrg
    - NewcomerInvited
    - NewcomerKeysProven
    - OnceWithinTerm
    - Witness
  broke: []
  unchecked: []
---
# Accept a call to the served authority only from who it proves to be

A served authority answers organization gateways over mutual TLS. It accepts
any client certificate: the handshake proves only that the caller holds that
certificate's key, which gives the connection an identity the proof can name.
It says nothing about which organization acts, and one deployment can host many
organizations. This page
owns how the authority decides who a call is from: the claim an organization
signs, and the order in which the authority checks it.

Whether a proven caller may then do what it asks is Cedar's, decided in the
authority calls of [the store write](authority-store-write.md) and the
organization set. Which keys an organization's row holds is
[the organization set](org-set.md)'s; this page only reads them.

## The claim

The organization signs one claim per call with one of its statement keys, in
its existing statement envelope (`StatementKind::EnterpriseCall`, at most 60
seconds). The claim is the SHA-256 of the canonical bytes of:

| Field | What it names | Where the authority takes it at the check |
|---|---|---|
| channel | the client certificate of this TLS connection (SHA-256 of its public key) | the connection the call came on |
| audience | this authority's origin | its own setting |
| organization | who acts | the statement envelope |
| request | the call's id, method and parameters | the decoded frame |
| issued at | the statement's issue time | the statement envelope |
| nonce | 16 random bytes, new per call | the frame |
| intent | for an admin change only: the change at its revision, in this enterprise, at this authority | the decoded admin parameters |

The authority never trusts the claim's fields. It builds the claim it expects
from what it saw and compares the hash, so a proof is good only for that
connection, authority, organization, request and change.

## The check

```mermaid
stateDiagram-v2
    [*] --> Channel
    Channel --> Statement: any client certificate whose key the handshake proves
    Statement --> Key: envelope opens, kind EnterpriseCall, current, at most 60 s
    Key --> Claim: signer in the keys the store holds for the organization, or an unknown one joins with an issued invite and its own keys
    Claim --> Nonce: expected claim matches
    Nonce --> Session: (organization, nonce) not seen this term
    Session --> Accepted: admin token checks, or not an admin call
    Channel --> Refused: no certificate, no handshake
    Statement --> Refused: unauthenticated
    Key --> Refused: unauthenticated, or unavailable if the store cannot be read
    Claim --> Refused: unauthenticated
    Nonce --> Refused: unauthenticated
    Session --> Refused: session_invalid, or unavailable if the verifier cannot be reached
    Accepted --> [*]
    Refused --> [*]
```

- **Key.** For any call but a join, the keys of the row of the record that
  holds the organization, Joined or Leaving. For a join, the keys of the
  enterprise of one that holds the joining organization now, which must be the
  one the acceptance names. Never the keys the acceptance brings: those are
  what the join installs.
- **An organization nobody holds.** It may only join, only the enterprise its
  acceptance names, and only when that enterprise's record has the invite it
  brings. Its proof is then checked against the keys it brings, so it installs
  only keys it can sign with. The invite is what lets it in: whoever holds one
  chooses which unknown organization to join as, and cannot touch one the
  store already holds. A used, withdrawn or expired invite passes this check
  and is refused by the join itself, which leaves that refusal in the audit. A
  caller with no invite writes nothing.
- **Nonce.** The seen set is in memory, one per term, and drops an entry once
  its statement has expired. A new leader starts empty. Within the statement's
  60 seconds a replay to the new leader can only come over the same
  connection. The stores, not this check, keep it from writing twice: a
  repeated publish, leave, bind or offer answers Unchanged, an admin change
  carries its expected revision, and a join finds its organization already
  taken. The model assumes this and does not check it.
- **Session.** The admin's ID token comes from the enterprise's sign-in source.
  Its nonce must be the intent the authority computes from the frame, and the
  person it names must be an Active member of the organization that signed the
  proof, so a token relayed for one change, or by another organization, is
  refused.

## Rules

The rules are stated over what A sent and what A's admin asked for, not over
the check's own inputs, so each one says what the check is for.

- `ChannelBound`: every accepted call came over the connection of whoever
  signed its proof.
- `OrganizationBound`: every accepted frame acting for A is one A sent to this
  authority, with the request and change A sent it with. Audience, key, join
  key and claim comparison all serve this one rule.
- `AdminIntentBound`: every accepted admin change is one the admin named in its
  ID token asked for.
- `AdminRelayedByOwnOrg`: every accepted admin change was relayed by an
  organization the admin is a member of.
- `NewcomerInvited`: an organization the store does not hold is accepted only to
  join, and only with an invite the authority issued.
- `NewcomerKeysProven`: such a join is signed by one of the keys it brings.
- `OnceWithinTerm`: no (organization, nonce) is accepted twice in one term.

## What the model shows

- **The channel stops a captured proof.** Without it, the hostile workload
  resends A's call over its own connection and it is accepted.
- **The audience stops a call meant for another authority.** A call A sent to
  the other authority that reaches this one is accepted without it.
- **The claim binds the request.** B shares A's connection, so the channel
  cannot tell them apart. Without comparing the frame with the claim, B takes
  A's proof and sends it with another request or change.
- **The key comes from the organization the call names.** Looked up among
  every organization's keys, B signs a call naming A.
- **A known organization's join is checked against the store, not the
  acceptance.** Checked against the keys the acceptance brings, the hostile
  workload joins as A with a key it made, even though its own invite is good.
- **An unknown organization needs an invite.** Without that, anyone who can
  reach the authority joins.
- **An unknown organization signs with the keys it brings.** Without that, the
  hostile workload installs N's key in a join N never made.
- **The token's nonce binds the change.** Without the comparison, A's gateway
  relays its admin's token for another change.
- **The admin must be a member of the relaying organization.** Without it, B
  relays a token of A's admin that it saw.
- **The seen set stops a replay in the same term.** Without it, A's own frame
  resent over A's connection is accepted twice.

## Bounded rule model

Organizations A (honest) and B, and a workload M; B and M are one hostile
party, which sees every frame A sends. A draws two nonces in a fixed order and
sends calls to either authority, one admin change and one join to this one.
A and B are hosted on one deployment and share its connection; M has its own.
The hostile party sends A's frames unchanged (a call meant for the other
authority reaching this one) over the shared connection or M's, A's proofs
with another request over the shared connection (a changed nonce or change is
also refused by the seen set or the ID token, so another request is the case
only the claim stops), calls it signs itself naming A, joins M signs as A
listing its own key in the acceptance, and
admin frames carrying any token it saw, relayed by B for either organization.
A third organization N is honest and unknown to the store: it brings an issued
invite and signs its join with the key it brings, over its own connection. The
hostile party resends that join over M's connection, and signs joins of its own
as N, with its own key or N's in the acceptance and with its own issued invite
or one nobody issued. The store stays fixed, so N does not become known here;
what a join writes is the organization set's. A run follows A or N, never both,
because the check keeps nothing that two organizations share.
B acting as itself is B's own business and is not followed. Each frame's
request, parameters and intent are abstract values. The store's keys are
fixed: A's row holds A's key, B's holds B's. Two terms. Statement expiry and
the clock are not modeled: the envelope check is nessa-auth's, and a replay
past the 60 seconds fails it. Which enterprise and revision an intent names is
shown by the shared vectors in Rust and Node, not here; the enterprise the
authority holds the organization in is the organization set's.

## Negative controls and witnesses

`scripts/state-docs/probes/caller-proof.mjs` turns off one guard at a time.
Each control breaks only its own rule.

| Probe | Expected to break |
| --- | --- |
| Do not compare the proof's channel with the connection's client certificate | `ChannelBound` |
| Do not compare the proof's audience with this authority | `OrganizationBound` |
| Look the signer up among every organization's keys | `OrganizationBound` |
| Do not compare the ID token's nonce with the change's intent | `AdminIntentBound` |
| Accept an admin relayed by an organization they are not a member of | `AdminRelayedByOwnOrg` |
| Check a join against the keys its acceptance brings | `OrganizationBound` |
| Let an organization the store does not hold join without an issued invite | `NewcomerInvited` |
| Do not compare an unknown organization's signer with the keys it brings | `NewcomerKeysProven` |
| Keep no seen set of (organization, nonce) | `OnceWithinTerm` |
| Do not compare the frame's request, nonce and change with the claim | `OrganizationBound` |
| Witness: an honest call is accepted | `Witness` |
| Witness: an honest join is accepted | `Witness` |
| Witness: an organization the store does not hold joins with an invite | `Witness` |
| Witness: an admin change is accepted | `Witness` |
| Witness: a call accepted in one term is accepted again after a new leader | `Witness` |
