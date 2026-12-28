---
id: gateway-introduced-phone-sign-out
title: End what a phone asked when the computer signs out of Nessa Cloud
kind: statechart
status: implemented
parent: gateway
summary: An introduction the owner has not answered ends with the Nessa Cloud
  sign-in it was asked under, also when it is recorded a moment later.
sourceRevision: "f053b64d96dcf045234c07151de98e6cc51ce211"
sources:
  - crates/nessa-auth-pairing/src/domain/pairing/aggregates/invitation.rs
  - crates/nessa-device-pairing/src/infrastructure/runtime.rs
  - crates/nessa-gateway-cloud/src/nessa_cloud/application/connections.rs
  - crates/nessa-gateway-cloud/src/nessa_cloud/infrastructure/phone_introduction.rs
  - crates/nessa-server/tests/device_pairing/account_introduction.rs
  - crates/nessa-server/tests/device_pairing/infrastructure/introduction.rs
  - docs/state/tla/services/gateway/IntroducedPhoneSignOut.tla
model:
  spec: tla/services/gateway/IntroducedPhoneSignOut.tla
  config: tla/services/gateway/IntroducedPhoneSignOut.cfg
  steps:
    StopsChecks: The computer's sign-in ends, so no later check passes.
    FirstEnd: The gateway counts the sign-in that ended.
    SecondEnd: Every introduction still waiting ends with it.
    ReadsCount: An ask reads the count before anything else.
    Checks: The ask is checked with the computer's sign-in, or refused without one.
    Commits: The registry records the checked ask as waiting for the owner.
    Settles: The ask reads the count again, and ends its own record if it moved.
    OwnerApproves: The owner allows the phone.
diagramLinks: {}
modelCheck:
  sourceRevision: "f053b64d96dcf045234c07151de98e6cc51ce211"
  checker: tlc-1.7.4
  date: 2026-12-27T19:30:53.104Z
  config: tla/services/gateway/IntroducedPhoneSignOut.cfg
  modelDigest: 1953c8d5ac280596e3aa49a41528c62a574a840d7dbc02d74666c0cddbec5c04
  states: 37
  held:
    - TypeOK
    - NothingWaitsSignedOut
    - EndedForItsCause
    - ApprovedStays
  broke: []
  unchecked: []
---
# End what a phone asked when the computer signs out of Nessa Cloud

A phone of the account may ask to pair because this computer is signed in to that
account ([how it asks](account-introduced-phone.md)). When the sign-in ends, by
signing out, by Nessa Cloud or by another sign-in in its place, the question ends
with it.

```mermaid
stateDiagram-v2
    [*] --> Waiting: the introduction is recorded, Claimed
    Waiting --> SignedOut: the computer's sign-in ends
    Waiting --> SignedOut: the sign-in ended between the check and the record
    Waiting --> Expired: already past its deadline
    Waiting --> Approved: the owner allows it first
    Approved --> Approved: the sign-in ends
    SignedOut --> [*]
    Expired --> [*]
```

| What the registry holds | When the sign-in ends |
|---|---|
| An introduction still Claimed | Terminal `SignedOut`, by `System` |
| The same, past its deadline | Terminal `Expired`, by `System` |
| An introduction approved, staging or active | Unchanged: the owner answered it |
| A pairing by code, in any phase | Unchanged: it never asked Nessa Cloud |

It is no decline, so no cool-down starts and the phone may ask again at once after
the next sign-in. The owner's window reads the cause `signed_out`. The phone hears
`cancelled`, so the answer does not tell it that the Mac signed out.

## The order that makes it hold

```mermaid
sequenceDiagram
    participant P as Phone's ask
    participant G as GatewayPairing
    participant C as NessaCloudConnections
    participant R as Credential registry
    P->>G: introduce, reads the count
    G->>C: checked with the sign-in
    C->>C: the sign-in ends, no later check passes
    C->>G: end_with_sign_in, the count moves
    G->>R: end every waiting introduction
    G->>R: commit the checked ask
    G->>G: the count moved
    G->>R: end this ask's record too
    G-->>P: cancelled
```

The two sides write before they read. The end of the sign-in moves the count and
then looks for records; an ask commits its record and then looks at the count. So
at least one of them sees the other, whatever the interleaving. An ask that reads
the count after it moved can't pass its check, because the sign-in ended first.

`NessaCloudConnections` waits for this before it forgets the sign-in, so a person
who signed out finds nothing waiting. The introductions-changed signal goes out
after the records ended, and every owner window hears a snapshot without them
([who hears about waiting phones](pairing-waiting.md)).

## When the registry can't be written

The failure is logged and the sign-in ends anyway: signing out must not depend on
it. Such a record waits until it lapses, at most 15 minutes after it was asked. When
saving the change of sign-in itself then fails, on signing out or on signing in as
someone else, the computer stays signed in and the phone has to ask again.

Signing in again ends the waiting requests while the new sign-in is being saved, so
a phone that asked under the new one in those few seconds may be ended with the old
ones. It errs on the side of asking again. A new sign-in that arrives while the
vault is locked is for the same account and is saved without this step, so the
request stays for the owner to answer.

## When the gateway stops in between

The count lives in memory. A gateway that stops after it committed a checked ask and
before it read the count again leaves that one request Claimed. After a restart it
waits like a request made before the sign-out could not be written: at most 15
minutes, and only the owner can allow it.

## Rollback

The stored cause `SignedOut` is one an older build does not know, and it refuses
to load the registry that holds it, as it does for introduced records
([rollback](account-introduced-phone.md#rollback)).

## Model

`IntroducedPhoneSignOut.tla` runs one ask against one end of the sign-in and an
owner who may allow the phone at any point. It checks that nothing waits once both
have finished (`NothingWaitsSignedOut`), that a record ends this way only after
the sign-in did (`EndedForItsCause`) and that an approved phone stays
(`ApprovedStays`). Its negative controls leave out the second read of the count,
move the count after the records end, and read the count for the first time after
the check; each breaks `NothingWaitsSignedOut`. The model leaves out a registry
that can't be written, a second sign-in, and a gateway that stops in between.

## Evidence and exclusions

`spec_ndev_073` is three tests: signing out, an end by Nessa Cloud and another
sign-in each reach a stand-in that counts the waiting requests, through the real
`NessaCloudConnections`, after checks have stopped; an introduction made over native
TLS ends with the cause `signed_out` and leaves the owner's snapshot; and, in the
domain, every other phase and kind is left alone. `spec_ndev_074` ends the sign-in
between the check and the commit on purpose, and its phone hears `cancelled`;
`spec_ndev_075` covers an allowed phone and a pairing by code. Their rules are in
[the feature file](../../../../design/features/gateway/nessa-cloud-devices.md).
