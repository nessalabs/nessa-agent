---
id: gateway-pairing-waiting
title: Tell the owner which phones are waiting
kind: statechart
status: implemented
parent: gateway
summary: Each owner connection's pairing.waiting forwarder sends the open
  introductions whenever they change, retries a read that can pass with a
  growing wait, and stops only on a standing refusal or a closed connection.
sourceRevision: "6c8d311f2396da86aee1edb60705f4e12b32b28c"
sources:
  - crates/nessa-gateway/src/product/pairing_waiting.rs
  - crates/nessa-gateway/src/product/pairing.rs
  - crates/nessa-gateway/src/product/socket.rs
  - crates/nessa-gateway/src/product/socket/forwarding.rs
  - crates/nessa-gateway/src/product/owner_phone.rs
  - docs/state/tla/services/gateway/PairingWaiting.tla
model:
  spec: tla/services/gateway/PairingWaiting.tla
  config: tla/services/gateway/PairingWaiting.cfg
  steps:
    Read: The forwarder reads the open introductions; it sends them, schedules a
      retry after a failure that can pass, or stops on a standing refusal.
    Wake: A change, the earliest expiry or the retry timer wakes the forwarder.
    Close: The owner's connection closes.
diagramLinks: {}
modelCheck:
  sourceRevision: "6c8d311f2396da86aee1edb60705f4e12b32b28c"
  checker: tlc-1.7.4
  date: 2026-12-17T21:30:08.028Z
  config: tla/services/gateway/PairingWaiting.cfg
  modelDigest: f0ac0ec68985be4a7e846fb8ab77afd3a8adb82dcdb966825b198efcafc90421
  states: 114
  held:
    - TypeOK
    - StopsOnlyWhenRefused
    - WaitGrows
  broke: []
  unchecked: []
---
# Tell the owner which phones are waiting

Every product socket starts one forwarder, and every read is admitted to
`pairing.pending` as a request is; an owner-phone session is refused there by
the default Cedar deny, so its forwarder stops before it sends anything. It reads
the Claimed introductions ([account-introduced phones](account-introduced-phone.md)),
sends them as a `pairing.waiting` snapshot, and sleeps until the
introductions-changed signal moves or the earliest open record expires. Expiry
is not announced on the signal, so the forwarder wakes for it itself.

```mermaid
stateDiagram-v2
    [*] --> Reading
    Reading --> Waiting: snapshot sent
    Reading --> Retrying: busy registry, stale revision, owner authorization not evaluated, or admission temporarily_unavailable
    Reading --> Stopped: session refused or revoked, admission unauthorized or forbidden, or the gateway is shutting down
    Waiting --> Reading: introductions changed or the earliest expiry passed
    Retrying --> Reading: retry wait passed or introductions changed
    Waiting --> Stopped: connection closed
    Retrying --> Stopped: connection closed
    Stopped --> [*]
```

## Which failures pass

A failed read can pass or it stops the stream, and each half has one owner.
The read's admission answers a code, and the forwarder retries only
`temporarily_unavailable`, the code every subscription retries
(`subscription::target`, `subscription::events`); admission answers it when the
owner-phone check could not verify the phone, and when the session store or
Cedar could not answer. Every other admission
code (`unauthorized`, `forbidden`) stops the stream. The read itself is
classified by `waiting_refusal`: a busy registry, a store's stale revision and
an owner authorization that could not be evaluated (`AccessError::Unavailable`
or `StaleRevision`, the errors `AccessError::refusal` lets pass) are retried; a policy
decision that refuses the session, a revoked, expired or mismatched
credential, an inactive membership and a gateway that is shutting
down stop the stream. Before #2159 an owner authorization that could not be
evaluated stopped the stream as if the owner had lost access, and the window
heard nothing more until it connected again.

Since #2295 admission answers `temporarily_unavailable` when Cedar or the
session store cannot answer, so the forwarder waits that out too; which
failures pass is owned by `AccessError::refusal`
([answer a store outage as a wait](admission-answers.md)).

## The retry wait

The first retry waits one second; each failure in a row doubles the wait, to
2, 4, 8 and 16 seconds, and then holds at 30 seconds. A good read starts the
count again. A change on the signal still wakes the forwarder at once while it
waits out a retry, because a change is new work rather than a repeat of the
failure. Before #2159 a failure that never cleared was read again every second.

## Model

`PairingWaiting.tla` checks that the forwarder stops only on a standing refusal
or a closed connection (`StopsOnlyWhenRefused`), and that failures in a row
wait longer up to the cap while a good read resets the count (`WaitGrows`).
Two negative controls break them: stopping on a policy store that could not
answer, and a fixed one-second wait. The model abstracts the seconds to a cap
of four units and bounds a run at four reads.

## Evidence

`spec_ndev_057` (retries go on, a refusal stops, a closed connection stops),
`spec_ndev_060` (which read and admission failures pass) and `spec_ndev_061` (the wait grows,
caps and resets), in
[the feature file](../../../../design/features/gateway/nessa-cloud-devices.md).
