---
id: auth-guest-enroll
title: Enroll a guest on someone's own gateway
kind: statechart
status: proposed
summary: A teammate's own gateway enrolls its guest key on someone's personal
  gateway with a statement the org's gateway signed for the person signed in to
  it, naming that key and the personal gateway. The personal gateway admits it
  only while linked to the org and only while a share might reach that person,
  and links the key to that person once. The org's relay serves a personal
  gateway only with a registration the org signed while it is linked.
parent: auth
sources:
  - docs/state/tla/services/auth/GuestEnroll.tla
diagramLinks: {}
model:
  spec: tla/services/auth/GuestEnroll.tla
  config: tla/services/auth/GuestEnroll.cfg
  steps:
    Init: P is not linked to the org, nothing is shared and no guest is enrolled.
    Link: P's owner links P to the org with a registration the org signed for P's
      key.
    Unlink: P's owner unlinks P; the relay drops it and every guest of the org goes.
    Serve: P registers with the org's relay, presenting its registration.
    Drop: The relay drops P (asleep or offline).
    SetShareK: Someone in the owner shares with Kai, or stops.
    SetShareT: Someone in the owner shares with team T, or stops.
    Enroll: A key's holder enrolls through the relay with the statement the org
      signed for their own person and key.
    RemoveGuest: P's owner removes a guest key.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T10:22:22.855Z
  config: tla/services/auth/GuestEnroll.cfg
  modelDigest: 5e05c06836dd4a9b90ce1aad38e47d67f99af48a241b1eada19637c8010d7d03
  states: 36
  held:
    - TypeOK
    - RelayServesOnlyRegistered
    - NoGuestWithoutLink
    - LinkMatchesStatement
    - EveReachesNothing
    - NoGuestUnlinked
  broke: []
  unchecked: []
---
# Enroll a guest on someone's own gateway

This is how a teammate's key comes to be a guest on P, someone's own gateway, in [reach a teammate's personal chat as a guest](auth-guest-reach.md).

1. **Link.** P's owner asks the org's gateway O, where they are signed in, to sign a registration of P's key, and hands it with O's public key to P (`org.link`, owner only). P writes the org link: which organization, O's key, the owner's person there. Only the owner's own surface writes it; nothing else tells P which key to trust.
2. **Serve.** P registers with the org's relay with that registration. A relay started for an organization serves only keys it can verify a registration for.
3. **Enroll.** The teammate's window asks their own gateway L for its guest key, asks O to sign an enrollment statement (`org.attestGuest`: the signed-in person, L's key, P's key, ten minutes), and hands it to L, which dials P (direct, then the relay) with that key and sends `enrollGuest`. P checks the signature with the org link's key, that the statement names the key the TLS handshake proved and P's own key, that it has not expired, and that a share on P names that person or any team (O proves the team later, per statement). It then publishes a credential `guest:<key>` (kind guest, member of P's organization) and, in the same write, the link row to the person O signed for. A second enrollment of the same key answers the first.
4. **Remove.** P's owner removes a guest, or unlinks P, which removes every guest of the org.

```mermaid
stateDiagram-v2
    [*] --> NotLinked
    NotLinked --> Linked: owner links P
    Linked --> NotLinked: owner unlinks, every guest goes
    state Linked {
        [*] --> Away
        Away --> Serving: registers with the org relay
        Serving --> Away: relay drops P
        Serving --> Serving: a guest enrolls with O's statement
    }
```

## Rules

- `RelayServesOnlyRegistered`: the org relay serves P only while P is linked.
- `NoGuestWithoutLink`: every guest credential carries the link its enrollment wrote, written in the same transaction.
- `LinkMatchesStatement`: a key is linked to the person O signed for, never anyone else.
- `EveReachesNothing`: a key whose person nothing names reads nothing.
- `NoGuestUnlinked`: a guest exists only on a linked gateway.

## Model coverage

Two keys (Kai's, Eve's), one share naming Kai and one naming team T. What an enrolled guest reaches over time is [reach as a guest](auth-guest-reach.md). Deadlock checking is off.

## Negative controls

`scripts/state-docs/probes/guest-reach.mjs` removes one guard at a time, and each must break a rule:

- enroll a key no share might reach
- let the relay serve an unlinked gateway
- link a key to a person other than the one O signed for
- keep guests when the owner unlinks
