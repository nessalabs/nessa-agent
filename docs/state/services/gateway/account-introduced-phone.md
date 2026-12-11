---
id: gateway-account-introduced-phone
title: Pair a phone introduced by its Nessa Cloud account
kind: statechart
status: implemented
parent: gateway
summary: A phone of the signed-in Nessa Cloud account claims a pairing record for
  its TLS-proved key; the owner still approves that exact key.
sourceRevision: "f21be2f3f1a1443a26116f4e42ad68da2f16e7c4"
sources:
  - crates/nessa-auth/src/domain/pairing/aggregates/invitation.rs
  - crates/nessa-auth/src/application/pairing/introductions.rs
  - crates/nessa-auth/src/adapters/local/registry/pairing/introductions.rs
  - crates/nessa-device-pairing/src/application/introduction.rs
  - crates/nessa-device-pairing/src/infrastructure/connection.rs
  - crates/nessa-gateway/src/nessa_cloud/infrastructure/phone_introduction.rs
  - crates/nessa-gateway/src/nessa_cloud/directory/application/directory.rs
  - crates/nessa-gateway/src/product/socket.rs
  - crates/nessa-server/tests/device_pairing/account_introduction.rs
diagramLinks: {}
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

```mermaid
stateDiagram-v2
    [*] --> Refused: token, account or signature check fails
    [*] --> Refused: busy, recently declined or more than one person
    [*] --> Claimed: verified introduction for the proved key
    Claimed --> Claimed: same phone and key again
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
with the device key as initiator and the short fingerprint the owner and the
phone show, before the record is written; the registry then admits it again
under its mutation lock. If that audit cannot be written, or the registry
changed so the same record is no longer admitted, nothing is committed, the
phone is answered `unavailable`, and a written `phone-introduced` is followed
by `phone-introduction-refused`. Each committed introduce, approve and deny bumps the introductions
changed signal, and every product socket admitted to `pairing.pending` receives a
`pairing.waiting` snapshot. Expiry is not announced on that signal; each
forwarder wakes at the earliest open expiry instead. A snapshot read that fails
for a passing reason (a busy registry or a stale revision while two phones ask
at once) is read again after a second or on the next change; the forwarder
stops only when the session is refused or the connection closes. An owner-phone
session is refused `pairing.pending` by the default Cedar deny and so never
receives it.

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

## Evidence and exclusions

The `spec_ndev_015` to `spec_ndev_055` tests listed in
[the feature file](../../../../design/features/gateway/nessa-cloud-devices.md)
enforce each transition above, including the real native TLS end-to-end tests
`spec_ndev_053` and `spec_ndev_054`.

The TLA+ extension of `DevicePairing.tla` with an `Introduce` action and a
negative control (an introduction that claims a key other than the proved one,
which must break `ExactApprovedKey`) is deferred: this checkout had no Java
runtime and no Nessa Docs renderer, so the model could not be checked and a
result cannot be recorded. Until then this page has no model, and the
introduction's exact-key property rests on the domain and registry tests.
