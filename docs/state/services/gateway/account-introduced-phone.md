---
id: gateway-account-introduced-phone
title: Pair a phone introduced by its Nessa Cloud account
kind: statechart
status: implemented
parent: gateway
summary: A phone of the signed-in Nessa Cloud account claims a pairing record
  for its TLS-proved key; the owner still approves that exact key.
sourceRevision: "d5ae75551c3a2b56088962f72755f8206e89602e"
sources:
  - crates/nessa-auth-pairing/src/domain/pairing/aggregates/invitation.rs
  - crates/nessa-auth-pairing/src/application/pairing/introductions.rs
  - crates/nessa-auth-adapters/src/local/registry/pairing/introductions.rs
  - crates/nessa-device-pairing/src/application/introduction.rs
  - crates/nessa-device-pairing/src/infrastructure/connection.rs
  - crates/nessa-gateway-cloud/src/nessa_cloud/infrastructure/phone_introduction.rs
  - crates/nessa-gateway-cloud/src/nessa_cloud/directory/application/directory.rs
  - crates/nessa-server/src/composition/linking_reserve.rs
  - crates/nessa-server/src/composition/native_linking.rs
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
  sourceRevision: "f053b64d96dcf045234c07151de98e6cc51ce211"
  checker: tlc-1.7.4
  date: 2026-12-27T19:30:57.966Z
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

A computer that is signed in to Nessa Cloud says on the account's device list
where it is reached, while native linking is on and a relay is served. A phone of
the same account finds it there, dials it over the relay and sends
`IntroduceDevice` as the first envelope on native TLS. It names its account, its
device and its sign-in, signs that with its own key over the computer's native key
and the key the TLS handshake proved, and sends no token.

The computer reads the account's device list from Nessa Cloud with its own sign-in
for each introduction, and never uses a kept copy. The phone must be on that list,
as a phone, and the signature must be by the key the list names. Only then does the
registry commit a record, and that record is Claimed for the proved key. The
existing owner commands approve or deny it; approval names that exact key and the
existing activation makes the phone Active ([device pairing](device-pairing.md)).

| The computer finds | Answer |
|---|---|
| Nobody is signed in here, another account, or no such sign-in on the list | `notThisAccount` |
| A computer or browser, another key, other words, or a request sent more than 5 minutes from now, by the Nessa Cloud service's clock | `invalid` |
| The list can't be read within 12 seconds | `unavailable` |

```mermaid
stateDiagram-v2
    [*] --> Refused: the account or the signature check fails
    [*] --> Refused: busy, recently declined or more than one person
    [*] --> Claimed: verified introduction for the proved key
    Claimed --> Claimed: same phone and key again, also while racing
    Claimed --> Approved: owner approves the introduced key, or chose always and is connected
    Claimed --> Denied: owner denies
    Claimed --> Expired: 900 s pass unanswered
    Claimed --> SignedOut: the computer's sign-in ends
    Approved --> Active: existing stage and activation
    Denied --> [*]: 10 minute cool-down for the phone
    Expired --> [*]
    SignedOut --> [*]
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
signal, and every owner socket hears it through its `pairings.waitingChanged`
forwarder ([who hears about waiting phones](pairing-waiting.md)). The
owner's phone is an owner socket too, so a paired phone hears of another one that
waits and may answer it.

The owner may choose `always` for the account's devices
(`native.accountDevices`). An owner socket's forwarder then approves each phone
that waits before it builds the snapshot, with that socket's own session and the
same approval as a pressed Allow. `phone-allowed-by-choice` is written first and
names the owner; when it or the approval fails, the phone stays Claimed and is
in the snapshot. The choice is read again before each phone and right before its
approval commits, so `ask` saved meanwhile leaves the rest waiting. With no owner
socket the phone waits for one. Saving the choice
bumps the same signal, so a phone that already waits is allowed too.

When the computer's sign-in ends, whatever the owner has not answered ends with
it ([how, also while a phone is asking](introduced-phone-sign-out.md)).

Every refusal is worded so it says nothing about whether, or to whom, the Mac
is signed in. `IntroducePhone` is synchronous against the registry, so the
connection drives it from a blocking worker, as the native exchange does. The
registry marks an introduced enrollment with a stored `introduced` marker whose
first history step must be its `Introduce`; enrollments made before
introductions carry no marker and are code or signed-original pairings.

## Where this computer is reached

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> Listed: the row is written, signed and audited
    Pending --> LinkingOff: a person turned linking off, or it could not start
    LinkingOff --> Listed: linking starts in the running gateway
    Pending --> NoRelay: no relay served
    Pending --> Failed: refused or offline, or the audit failed
    Failed --> Listed: retry after 10 minutes succeeds
    Listed --> Listed: the list still says the same
    Listed --> Pending: the sign-in ends
    Failed --> Pending: the sign-in ends
```

A signed-in computer where nobody chose turns linking on by itself. The listener is
prepared when the gateway starts and held closed in `LinkingReserve`; turning
linking on binds it, and only then do the pairing methods, the relay's name and the
list say that linking is on.

```mermaid
stateDiagram-v2
    [*] --> Composing: linking is off, no tunnel saved
    Composing --> Held: the gateway is composed
    Held --> Running: linking is turned on with the settings it was prepared for
    Held --> Failed: the listener did not start, the gateway restarts
    Held --> Closed: the gateway closes
    Running --> Closed: the gateway closes
    Failed --> Closed: the gateway closes
```

The list is the list of sign-ins, so ending the sign-in ends the listing too, and
nothing has to be removed. Signed out, nothing is sent.

## Rollback

An introduced record is stored with an `introduced` marker and an `Introduce`
history event, and the registry's stored records deny unknown fields. A build
from before introductions therefore refuses to load a registry that holds one,
whatever its phase. Rolling back after any phone has been introduced on a Mac
needs those records removed from the credential registry first, or a release
that reads them.

A build from before the choice also refuses a `config.json` that holds
`native.accountDevices`, whichever choice it names. Remove that field before
starting such a build.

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
`spec_ndev_053`, `spec_ndev_054` and `spec_ndev_067`; `spec_ndev_064` to
`spec_ndev_066` cover the statement and its check. For two identical asks at once the
registry test `spec_ndev_059` makes the race happen on purpose; the end-to-end
`spec_ndev_059` sends both asks at once over native TLS and checks the end
state (one record, both answered with it, no refusal) whether or not the two
happened to interleave.
