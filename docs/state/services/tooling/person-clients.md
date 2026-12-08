---
id: tooling-person-clients
title: Eval person clients
kind: statechart
status: proposed
sourceRevision: "b6f7b30e499ee0a5402c8647754136e7a31048c6"
summary: "Each person in an eval world holds at most one cached gateway client per credential (its own, and the owner's app)
  per gateway run (connections the check opens itself are its own); a gateway exit closes every client, a connect that lands after an
  exit or after the stop is closed and never handed out, and a stopped world
  leaves no client open."
parent: tooling
sources:
  - docs/design/eval-suite.md
  - verification/eval/src/people.ts
  - verification/eval/src/person.ts
  - verification/eval/src/world.ts
diagramLinks: {}
model:
  spec: tla/services/tooling/PersonClients.tla
  config: tla/services/tooling/PersonClients.cfg
modelCheck:
  sourceRevision: "b6f7b30e499ee0a5402c8647754136e7a31048c6"
  checker: tlc-1.7.4
  date: 2026-12-08T05:11:11.582Z
  config: tla/services/tooling/PersonClients.cfg
  modelDigest: a04c3ac4e50a6396fb613597bb3aada98b4a0f3634dfdaa7fbe9ae0d5e1b4453
  states: 409
  held:
    - TypeOK
    - NoStaleHandout
    - OldClientsClosed
    - OneClientPerPerson
    - OpenOnlyWhileRunning
    - NothingOpenAtDone
    - NoDeadEnd
  broke: []
  unchecked: []
---
# Eval person clients

A check reaches the gateway as a person: `person.client()` gives it a product
client signed in as that person. The world keeps one client per person and
hands the same one to every caller until the gateway exits. The owner's
`app()` is a second cached client, signed in as the app rather than with the
owner credential; it is kept by a holder of its own that follows the same
machine below, so the model of one person's client covers each. A gateway exits
when a check restarts it, when a fault kills it, or when it crashes; the world
learns of each exit from the supervisor. The contract is in the
[evaluation suite design](../../../design/eval-suite.md).

## One person's client

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Connecting: client() asked, no client for this gateway run
    Connecting --> Connecting: client() asked again / join the same connect
    Connecting --> Open: connect lands, same gateway run, world running
    Connecting --> Closed: connect lands after a gateway exit or the stop / close it
    Connecting --> Closed: connect fails
    Open --> Closed: gateway exits / close it, forget it
    Open --> Closed: world stops / close it
    Closed --> Connecting: client() asked again after a gateway exit
    Closed --> [*]
```

The version of a client is the gateway run it was started in: the count of
gateway exits the world had seen when the connect began. A connect whose
version is older than the current run when it lands is stale. It is closed
and never handed out, and the caller asks again, which connects to the new
run. A connect that lands after the world began to stop is closed too, and so is a connect that fails after a gateway exit: the
caller asks again rather than seeing the error. The world finishes its stop
only once no connect is in flight and no client is open; it closes the open
clients first and waits for connects in flight after the gateway has stopped,
so they end quickly.

The model covers the cached client, `person.client()`. A second connection
a check asks for with `person.connect()` (`another` in `people.ts`) is not in
the model: it shares the cached client's open set, in-flight count, run
check and stop, so a gateway exit or the stop closes it and a connect that
lands after either is closed, but it is never cached, so `OneClientPerPerson`
does not count it. Its evidence is the `another` test in `people.test.ts`.

## Rules the model checks

[`PersonClients.tla`](../../tla/services/tooling/PersonClients.tla) lets any
person ask for a client at any time, lets the gateway exit and come back, lets
connects land or fail in any order, and lets the world stop at any point.

| Rule | Meaning |
|---|---|
| `NoStaleHandout` | A client is handed out only when its connect began in the current gateway run. |
| `OldClientsClosed` | Every open client belongs to the current gateway run. |
| `OneClientPerPerson` | A person has at most one live client (open or connecting) in a gateway run. |
| `OpenOnlyWhileRunning` | No client is open once the world begins to stop. |
| `NothingOpenAtDone` | A stopped world has no client open and no connect in flight. |
| `NoDeadEnd` | Until the world is done, some step is always possible. |
| `AlwaysEnds` | Every world that stops reaches done (deep run only). |

`NoStaleHandout` is a rule about one step. The model keeps the names of the
step rules a step broke in `slipped`, so the checker reports them as
invariants with a path.

## Two checks

The page's own check runs through the state-docs checker, which stops at 2,000
distinct states. It uses two people, three connection slots and one gateway
exit. [`PersonClients.cfg`](../../tla/services/tooling/PersonClients.cfg)
holds every rule but `AlwaysEnds`, which the checker cannot report broken.

The deep run uses four slots and two gateway exits and checks `AlwaysEnds`
too: 112,003 distinct states, depth 15, no error, in 6 seconds on four
workers (TLC 1.7.4). From `docs/state/tla/services/tooling`:

```sh
java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -workers 2 -config PersonClientsDeep.cfg PersonClients.tla
```

## Controls

Each control weakens one guard in the model, and each breaks the rule named
under the page's own bounded check.

| Control | Breaks |
|---|---|
| A connect that lands after a gateway exit is handed out | `NoStaleHandout` |
| A gateway exit leaves the old clients open | `OldClientsClosed` |
| A second ask starts a second connect | `OneClientPerPerson` |
| A connect that lands during the stop is kept | `OpenOnlyWhileRunning` |
| The stop leaves the open clients open | `OpenOnlyWhileRunning` |
| The stop finishes with a connect in flight | `NothingOpenAtDone` |

The controls are in
[`scripts/state-docs/probes/person-clients.mjs`](../../../../scripts/state-docs/probes/person-clients.mjs).

## Model coverage

Direct model: one world's people asking for clients across gateway exits and
the stop, with connects that land late or fail.

Excluded: what a check does with a client, the person's credential (issued
once by the owner and kept for the world's life), browser windows (their
pages reconnect by themselves and close with the browser), and the gateway's
own processes, which [Eval world](eval-world.md) owns.
