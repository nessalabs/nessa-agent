---
id: gateway-pairing-waiting
title: Tell the owner which phones are waiting
kind: statechart
status: implemented
parent: gateway
summary: Each owner connection's pairing.waiting forwarder sends the open
  introductions whenever they change, retries a read that can pass with a
  growing wait, and stops only on a standing refusal or a closed connection.
sourceRevision: "6ca9605a9de3e370b05491a29e1a739321519d0d"
sources:
  - crates/nessa-gateway/src/product/pairing_waiting.rs
  - crates/nessa-gateway/src/product/pairing.rs
  - crates/nessa-gateway/src/product/socket.rs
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
---
# Tell the owner which phones are waiting

Every product socket admitted to `pairing.pending` runs one forwarder. It reads
the Claimed introductions ([account-introduced phones](account-introduced-phone.md)),
sends them as a `pairing.waiting` snapshot, and sleeps until the
introductions-changed signal moves or the earliest open record expires. Expiry
is not announced on the signal, so the forwarder wakes for it itself.

```mermaid
stateDiagram-v2
    [*] --> Reading
    Reading --> Waiting: snapshot sent
    Reading --> Retrying: busy registry, stale revision, or a policy or session store that could not answer
    Reading --> Stopped: session refused or revoked, or the gateway is shutting down
    Waiting --> Reading: introductions changed or the earliest expiry passed
    Retrying --> Reading: retry wait passed or introductions changed
    Waiting --> Stopped: connection closed
    Retrying --> Stopped: connection closed
    Stopped --> [*]
```

## Which failures pass

`waiting_refusal` is the one classifier for a failed read, and the admission
check (`admit_action_refusal`) keeps the same distinction: an access error of
`Unavailable` or `StaleRevision` (Cedar, the session store or the browser
session store could not answer now), an owner-phone check that could not be
verified, a busy registry and a store's stale revision are retried. A policy
decision that refuses the session, a revoked, expired or mismatched credential,
an inactive membership and a gateway that is shutting down stop the stream.
Before #2159 a policy or session store that could not answer stopped the stream
as if the owner had lost access, and the window heard nothing more until it
connected again.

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
`spec_ndev_060` (which failures pass) and `spec_ndev_061` (the wait grows,
caps and resets), in
[the feature file](../../../../design/features/gateway/nessa-cloud-devices.md).
