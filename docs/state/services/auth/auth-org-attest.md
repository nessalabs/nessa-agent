---
id: auth-org-attest
title: Vouch for a guest and admit them at the org relay
kind: statechart
status: proposed
summary: The org's gateway O registers a member's own gateway P only after P's
  key vouches for that member, keeps share offers only from P's registered
  owner, and signs a guest-session statement for P only for an active member
  such an offer reaches. The org relay serves P only with a registration O
  signed and a proof by P's key, and joins a reader only with a statement naming
  the key it proves.
parent: auth
sources:
  - docs/state/tla/services/auth/OrgAttest.tla
diagramLinks: {}
model:
  spec: tla/services/auth/OrgAttest.tla
  config: tla/services/auth/OrgAttest.cfg
  steps:
    Init: Nothing is registered, offered or signed, and the relay serves no one. Kai
      is in the org and in team T.
    AttestGateway: A member asks O to register K. O does only with a fresh
      possession proof P signed for that member, newer than the proof K is
      registered with, and P signs one only for its owner.
    Tick: Time moves on, and earlier proofs age out.
    Lapse: The registration's thirty days pass without a renewal.
    Offer: A member posts a pointer offer for K. O keeps it only when K's live
      registration names that member.
    Withdraw: The sender withdraws an offer.
    SetKaiActive: An org admin removes Kai from the org or adds Kai back.
    SetKaiInT: An org admin removes Kai from T or adds Kai back.
    SignFor: A member asks O for a guest-session statement for K. O signs only for
      an active member whom a live offer from K's registered owner reaches.
    Expire: A statement's five minutes pass.
    Serve: A machine asks the org relay to serve K, presenting a registration and
      signing the challenge. Only P can sign as K.
    Unserve: The serve connection closes, and the joined readers with it.
    Connect: A reader asks the org relay for K, presenting any statement it holds
      and signing the challenge with its own guest key.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T14:38:54.144Z
  config: tla/services/auth/OrgAttest.cfg
  modelDigest: b77396f7904fa5369f330a20560a78d712438afb6a9e05af9a5cab00cd704161
  states: 480
  held:
    - TypeOK
    - SignsOnlyWhereOwnerOffered
    - RelayServesOnlyRegisteredKey
    - JoinsOnlyWithOwnStatement
    - EveNeverReachesP
  broke: []
  unchecked: []
---
# Vouch for a guest and admit them at the org relay

This is the org half of [reaching a teammate's personal chat as a guest](auth-guest-session.md): what the organization's gateway O signs, and whom the organization's relay lets near someone's own gateway P. P still decides every read and every turn from its own shares and the statement a session carries; nothing here lets anyone past P. What this page bounds is who can make P spend a guest session at all, and that only P can be K at the relay. The plan is `/mnt/project-files/enterprise-track-g/plan.md` (phase G-O).

Authorities, each read where it is used and never copied:

- O's registry: who is in the organization and in which teams (transitive), the live registration of each gateway key, and the offers. Registrations and offers are records in the same registry document as the people and teams they name, so one write sees them together.
- P's native key: only P can sign as K. P signs a possession proof (`nessa-org-gateway-proof-v1`, which names K, the organization, the person and when P signed it) only for its own owner, so a member cannot register someone else's gateway. O takes a proof only within five minutes of when it was made and only when it is newer than the proof K is registered with, so a proof P once made for an earlier holder cannot take K back.
- Each guest key: only its holder can sign as it.
- The relay's live table: who serves K and which readers are joined. It stores nothing else.

```mermaid
stateDiagram-v2
    [*] --> Unregistered
    Unregistered --> Registered: organization.attestGateway with P's proof for the caller
    Registered --> Registered: renewal, or shareOffers.create from the registered owner
    Registered --> Unregistered: thirty days pass
    Registered --> Signed: organization.attestGuest by an active member an offer reaches
    Signed --> Registered: five minutes pass
```

At the relay, `Serve{K}` is followed by the relay's challenge, the registration as a `Credential` and a proof by K. `Connect{K}` is followed by the challenge, the guest-session statement as a `Credential` and a proof by the statement's guest key over `nessa-relay-guest-v1`, a context no TLS handshake or serve proof can be. P never trusts the relay's check: it checks the same statement against the key its own TLS handshake proved.

## Rules

- `SignsOnlyWhereOwnerOffered`: O signs a guest-session statement for K only for an active member reached by an offer that K's holder, Saurav, made.
- `RelayServesOnlyRegisteredKey`: the org relay serves K only for the machine that holds K, and only while it presents a registration O signed.
- `JoinsOnlyWithOwnStatement`: the org relay joins a reader to K only when it holds a statement naming its own guest key.
- `EveNeverReachesP`: Eve, offered nothing and in no team, is never joined to P, whatever she asks O for or presents.

## Model coverage

One gateway key, two readers, three possible offers, statements and registrations that end by an explicit step rather than by a clock. Pool limits (four relayed guest sessions, eight in all, one per person) and the statement checks the relay shares with P (gateway, kind, expiry, signer) are Rust tests. Deadlock checking is off.

## Offer history

O keeps each registration and offer change as evidence in the registry document. A change's cause fixes what it carries: `registered` holds the new registration and who registered it, `offered` and `withdrawn` hold the offer and its sender, `replaced` holds what a newer registration of the same key displaced, and `lapsed` holds what expired and names no actor. The writer and a reopen check the same rule (`fits` in `registry/offers.rs`). A reopen also refuses an actor the registry does not know, a removed offer that is still live or removed twice, and a replacement with no registration of that key in the same revision.

Every guest-session decision O makes for a member is decided and kept in one save (`admit_guest`): the reader, their own key, the gateway, the decision (`issued` or `noOffer`), the offers that reached them, the registry revision and the statement's lapse time. O seals the statement inside that save, from the facts the save decided (`GuestStatementSeal`), and keeps `issued` only beside a sealed statement: if sealing fails (a group whose org-qualified name is too long, a signing fault), nothing is saved and the answer is `unavailable`. It answers `no_offer` only after the refusal is saved. So every statement it hands out has its record, and no `issued` record exists without a statement (`an_admission_whose_statement_cannot_be_sealed_keeps_no_issued_evidence`). A reopen refuses a record by an unknown principal, an issue with no offer behind it, a refusal that names offers, one longer than five minutes, or a malformed key.

## Negative controls

`scripts/state-docs/probes/org-attest.mjs` removes one check at a time; each must break a rule:

- register a gateway without its possession proof
- register a gateway with a proof made long ago for its previous holder
- sign for a member no offer reaches
- sign for someone who left the organization
- keep and honour an offer from someone who does not hold K's registration
- serve without proving K
- serve without a registration
- join a reader whose own key the statement does not name
