---
id: gateway-account-introduced-phone
title: Pair a phone introduced by its Nessa Cloud account
kind: statechart
status: implemented
parent: gateway
summary: A phone of the signed-in Nessa Cloud account claims a pairing record
  for its TLS-proved key; the owner still approves that exact key.
sourceRevision: "d18e81afd6d5cf0bba52a8ff31890868b3c8832d"
sources:
  - crates/nessa-auth/src/domain/pairing/aggregates/invitation.rs
  - crates/nessa-auth/src/application/pairing/introductions.rs
  - crates/nessa-auth/src/adapters/local/registry/pairing/introductions.rs
  - crates/nessa-device-pairing/src/application/introduction.rs
  - crates/nessa-device-pairing/src/infrastructure/connection.rs
  - crates/nessa-gateway/src/nessa_cloud/infrastructure/phone_introduction.rs
  - crates/nessa-gateway/src/nessa_cloud/directory/application/directory.rs
  - crates/nessa-gateway/src/product/socket.rs
  - crates/nessa-gateway/src/product/socket/standing.rs
  - crates/nessa-server/tests/device_pairing/account_introduction.rs
  - crates/nessa-server/tests/device_pairing/device_introduction.rs
  - docs/state/tla/services/gateway/AccountIntroducedPhone.tla
model:
  spec: tla/services/gateway/AccountIntroducedPhone.tla
  config: tla/services/gateway/AccountIntroducedPhone.cfg
  steps:
    Admit: The registry decides the ask under its lock; the same phone and key is
      answered with its record, a busy or declined phone is refused.
    Audit: phone-introduced is written for the ask's invitation id, or the ask is
      answered unavailable when the audit file cannot take it.
    Commit: The registry decides the ask again under its lock and commits the
      record, answers the record a racing ask committed, or refuses.
    OwnerDenies: The owner denies an open record, which starts the cool-down.
    Lapses: An open record expires unanswered.
    AuditLost: The audit file stops taking writes.
    AuditBack: The audit file takes writes again.
diagramLinks: {}
modelCheck:
  sourceRevision: "1088ac9ce7e3ca326e71c7b57861a98ea5c6351b"
  checker: tlc-1.7.4
  date: 2026-12-17T06:43:59.981Z
  config: tla/services/gateway/AccountIntroducedPhone.cfg
  modelDigest: 07688cf5ed96f267e602db8dc6bdf8a811aeb13f2b71cdf9e7f4830aa9f98e6a
  states: 344
  held:
    - TypeOK
    - OneOpenPerPhone
    - CommitAudited
    - ExistingMatches
    - UnavailableOnlyWhenUnaudited
    - IntroducedAccounted
  broke: []
  unchecked: []
---
# Pair a phone introduced by its Nessa Cloud account

The Mac lists itself in the account device directory while it is signed in to
Nessa Cloud, native linking is on and a relay is served. A phone of the same
account finds it there, dials it over the relay and sends `Introduce` as the
first envelope on native TLS. The Mac checks the phone's issuer token, that the
token's account is the one it is signed in to, and the phone's signature over
the Mac's native key and the key the TLS handshake proved. Only then does the
registry commit a record, and that record is Claimed for the proved key. The
existing owner commands approve or deny it; approval names that exact key and
the existing activation makes the phone Active
([device pairing](device-pairing.md)).

A phone that is signed in with its own device token
([a phone's sign-in](phone-cloud-account.md)) sends `IntroduceDevice` instead. It
names its account, device and sign-in, and holds no token. The computer reads the
account's device list from Nessa Cloud for each such introduction, and never uses
a kept copy. The phone must be on that list, as a phone, and the signature must be
by the key the list names. What happens after that is the same for both.
The app doesn't give this check its own sign-in yet, so today it answers each one
`unavailable`.

| The computer finds | Answer |
|---|---|
| Nobody is signed in here, another account, or no such sign-in on the list | `notThisAccount` |
| A computer or browser, another key, other words, or a clock more than 5 minutes off | `invalid` |
| The list can't be read within 12 seconds | `unavailable` |

```mermaid
stateDiagram-v2
    [*] --> Refused: the account or the signature check fails
    [*] --> Refused: busy, recently declined or more than one person
    [*] --> Claimed: verified introduction for the proved key
    Claimed --> Claimed: same phone and key again, also while racing
    Claimed --> Approved: owner approves the introduced key
    Claimed --> Denied: owner denies
    Claimed --> Expired: 900 s pass unanswered
    Approved --> Active: existing stage and activation
    Denied --> [*]: 10 minute cool-down for the phone
    Expired --> [*]
    Refused --> [*]
```

Refused leaves no record; it is answered with its cause and audited
`phone-introduction-refused`. A new introduction is audited `phone-introduced`,
with the device key as initiator, the short fingerprint the owner and the
phone show and the ask's invitation id, before the record is written; the
registry then decides the ask again under its mutation lock. That second
decision is the same `admit_introduction` as the first, so whatever changed in
between is answered as if the ask had come a moment later:

| Found at the second decision | Answer | Audit after `phone-introduced` |
|---|---|---|
| Nothing in the way | Claimed, the record is committed | none |
| The same phone and key committed meanwhile (two identical asks at once) | Claimed, the record the other ask committed | none |
| The phone became busy, was declined, or the open cap was reached | that refusal (`busy`, `recentlyDeclined`) | `phone-introduction-refused` |
| The gateway now serves more than one person, or the invitation expired while it was audited | `unavailable` | `phone-introduction-refused` |

If the `phone-introduced` audit itself cannot be written, or the registry
cannot be written after the second decision, nothing is committed and the
phone is answered `unavailable`. A refusal whose own audit cannot be written
is answered `unavailable` too.

A `phone-introduced` entry is the promise to try, not the commit: the record
with its invitation id is the commit. Readers pair audits with records by that
id. A `phone-introduced` whose invitation has no record is a refusal (followed
by `phone-introduction-refused` for the same device, or by nothing when that
audit could not be written) or an identical ask that lost a race and was
answered with the winner's record.

Each committed introduce, approve and deny bumps the introductions changed
signal, and every owner socket hears it through its `pairing.waiting`
forwarder ([who hears about waiting phones](pairing-waiting.md)). An
owner-phone session is refused `pairing.pending` by the default Cedar deny and
so never receives it.

Every refusal is worded so it says nothing about whether, or to whom, the Mac
is signed in. `IntroducePhone` is synchronous against the registry, so the
connection drives it from a blocking worker, as the native exchange does. The
registry marks an introduced enrollment with a stored `introduced` marker whose
first history step must be its `Introduce`; enrollments made before
introductions carry no marker and are code or signed-original pairings.

## Directory listing

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> Listed: signed PUT accepted, audited, saved
    Pending --> LinkingOff: native linking not composed
    Pending --> NoRelay: no relay served
    Pending --> Failed: PUT refused or offline, or audit or save failed
    Failed --> Listed: retry after 10 minutes succeeds
    Listed --> Listed: unchanged and younger than 24 hours
    Listed --> Pending: sign-out removes the record
    Failed --> Pending: sign-out removes the record
```

Signed out, the directory sends nothing. Sign-out removes the listing (three
tries within 10 seconds) before the vault forgets the connection; a failed
removal is audited `directory-remove-failed` and sign-out completes. The
[Nessa Cloud design](../../../design/nessa-cloud.md) has the full ordering
tables.

## Rollback

An introduced record is stored with an `introduced` marker and an `Introduce`
history event, and the registry's stored records deny unknown fields. A build
from before introductions therefore refuses to load a registry that holds one,
whatever its phase. Rolling back after any phone has been introduced on a Mac
needs those records removed from the credential registry first, or a release
that reads them.

## Model

`AccountIntroducedPhone.tla` races two asks from one phone, with the same or
another proved key, against an owner who denies or lets records lapse and an
audit file that goes away and comes back. It checks that the phone never has
two open records (`OneOpenPerPhone`), that every record was audited before it
was committed (`CommitAudited`), that an ask is answered with an existing
record only when that record is for its own key (`ExistingMatches`), that,
within what the model holds, `unavailable` means an audit could not be
written (`UnavailableOnlyWhenUnaudited`; the model leaves out a second person,
an invitation expiring during the audit and a failed registry write, which
are answered `unavailable` too),
and that every finished `phone-introduced` pairs with a record, a refusal or an
existing record (`IntroducedAccounted`). Its negative controls commit without
the second decision (breaks `OneOpenPerPhone`) and answer a racing identical
ask `unavailable`, as the code did before #2159 (breaks
`UnavailableOnlyWhenUnaudited`). The decline cool-down is held for the whole
run and the open cap is never reached by two asks; both are the domain's and
tested there. The exact-key approval stays `DevicePairing.tla`'s.

## Evidence and exclusions

The `spec_ndev_015` to `spec_ndev_059` tests listed in
[the feature file](../../../../design/features/gateway/nessa-cloud-devices.md)
enforce each transition above, including the real native TLS end-to-end tests
`spec_ndev_053` and `spec_ndev_054`, and `spec_ndev_064` to `spec_ndev_067` for a
phone that signs with its own key. For two identical asks at once the
registry test `spec_ndev_059` makes the race happen on purpose; the end-to-end
`spec_ndev_059` sends both asks at once over native TLS and checks the end
state (one record, both answered with it, no refusal) whether or not the two
happened to interleave.
