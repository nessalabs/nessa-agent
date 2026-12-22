---
id: gateway-copy-standing
title: Turning copies on and off
kind: statechart
status: mixed
parent: gateway
summary: Copies of this computer start with a run the cloud names, and stop with
  that run, so nothing is there after turning them off or signing out.
sourceRevision: "7dbcb566b82a572cab4be77127d1dab70c6aa09a"
sources:
  - design/features/gateway/cloud-copies.md
  - crates/nessa-copies-core/src/standing.rs
  - crates/nessa-copies/src/application/door.rs
  - crates/nessa-copies/src/application/standing.rs
  - crates/nessa-copies/src/application/control.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CopyStanding.tla
  config: tla/services/gateway/CopyStanding.cfg
modelCheck:
  sourceRevision: "6c8717b5b8908326a3b693744520470fcde2e927"
  checker: tlc-1.7.4
  date: 2026-12-22T11:22:55.633Z
  config: tla/services/gateway/CopyStanding.cfg
  modelDigest: 984bb2192825c34a778943a8ed701bf5abbcb3dd9b5d2d2e3b49a4e5a4750edd
  states: 807
  held:
    - NothingAfterOff
    - SignedOutIsOwed
    - LeavingOnlyStops
    - StoppedElsewhereStays
    - OnlyTheSignedIn
    - OwedStopsEnd
  broke: []
  unchecked: []
---
# Turning copies on and off

Each account that signed in here has one standing on disk. It says whether this
computer keeps copies for that account.

```mermaid
stateDiagram-v2
    [*] --> Off
    Off --> Starting: turned on
    Starting --> On: the cloud named the run
    On --> Starting: the cloud has another run
    On --> Off: stopped from another device
    Starting --> Stopping: turned off, signed out or switched account
    On --> Stopping: turned off, signed out or switched account
    Stopping --> Off: the cloud let everything go
```

Turning copies off drops the work in hand and stops the run by its number. The
cloud deletes the run's copies and refuses whatever still arrives for it.

A start can still be on its way when copies are turned off. Its request id is on
disk before it is sent. While its answer is unknown, stopping first sends the
same start again and learns the run. After that, the cloud answers the late one
as before and opens nothing. Without this a sign-out could leave an open shelf
that nobody will close.

Signing out does the same and then finishes. From its first moment only the stop
is left to do: the gateway sends nothing else, and copies can't be turned on until
it is over, also when signing out fails after all. A change to an artifact's key that
had begun ends first, so its record says how it ended. If the cloud can't be reached, the
standing stays `Stopping`. It is done when the same account signs in here again,
before anything else. Another account has its own standing and can't touch it.

Signing in as someone else over an account runs no sign-out. The gateway turns
every standing that isn't the signed-in account's to `Stopping` when the
connection changes and when it starts.

The cloud remembers a request for seven days. A start older than that isn't
repeated: the gateway takes the run from the list of open shelves. If the shelf
is closed, another device may have stopped it, so copies turn off.

When the cloud refuses with `copies_stopped`, or a comparison finds that the
recorded run isn't the open one, the gateway asks which shelves are open. A closed one was stopped from another device, so copies turn off here too.
An open one with another run was started again elsewhere, so this gateway starts
too and compares every copy.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NothingAfterOff` | Once copies are off, no copy is there, whatever arrives late. |
| `SignedOutIsOwed` | A sign-out never leaves an open shelf that nobody will stop. |
| `LeavingOnlyStops` | While signing out, the only work left is the stop. |
| `OnlyTheSignedIn` | The gateway sends nothing for an account that isn't signed in. |
| `OwedStopsEnd` | While the account stays signed in, a stop that is owed gets done. What is on for another account becomes owed. |
| `StoppedElsewhereStays` | Copies stopped from another device don't come back by themselves. |

The model has two accounts that sign in and out in turn. Copying is one request
in it; [one artifact's copy](copy-follower.md) has the rest. Two sign-ins, one
turning on and one stop from another device are recorded. A wider
run by hand on 2026-12-22 with three sign-ins, turning on twice, turning off once,
one failure and one stop held every rule over 111,325 states.
In code, `leaving` is `application/door.rs`: every step of `Work` but the stop,
and every change a person makes, goes through it. A change asked for before the
sign-in changed is refused, so `TurnOn` and `TurnOff` always mean the account that
is signed in.
Repeating a start the cloud has forgotten needs one failure more than the
recorded run; by hand it broke `StoppedElsewhereStays`.

The negative controls are in
[copy-follower.mjs](../../../../scripts/state-docs/probes/copy-follower.mjs).
