---
id: gateway-account-key-upkeep
title: When the gateway works on the account key
kind: statechart
status: proposed
parent: gateway
summary: The gateway holds who is signed in beside the vault and drops it when
  that can have changed, runs what a change left to do on a signal or after a
  pause, and waits longer after each failure and as long as the service asks.
sources:
  - crates/nessa-account-key-core/src/pace.rs
  - crates/nessa-account-key/src/application/keeper.rs
  - crates/nessa-account-key/src/application/signed_in.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AccountKeyUpkeep.tla
  config: tla/services/gateway/AccountKeyUpkeep.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T13:30:22.293Z
  config: tla/services/gateway/AccountKeyUpkeep.cfg
  modelDigest: 941f034c6f81486f2043de8404a74301920046880f7e34046bf006dd1f08efd2
  states: 1423
  held:
    - TypeOK
    - WorksOnlyForThePresent
    - ChangesTheAskersOnly
    - KnownWorkIsPickedUp
    - NeverRushed
    - PauseIsForThePresent
  broke: []
  unchecked: []
---
# When the gateway works on the account key

The [account key](account-key-keeping.md) needs work now and then that nobody
asks for: finish a removal, lock keys again, follow what another device did.
One loop in the gateway does it, for the person who is signed in.

## Whom it works for

```mermaid
stateDiagram-v2
    [*] --> Unknown
    Unknown --> Reading: the vault is open
    Reading --> Held: the vault named someone, and nothing changed since
    Reading --> Unknown: the sign-in changed meanwhile
    Held --> Unknown: someone signs in or out
    Held --> Unknown: the vault was locked, or opened again
```

Every call asks who is signed in, before it and after it, so the answer is kept
beside the vault. It holds for one opening of the vault only. A read that
started before the sign-in changed is dropped.

A change can wait for another call to end. It carries who asked and in which
opening of the vault. If either is another when its turn comes, it is refused.

## When it runs

```mermaid
stateDiagram-v2
    [*] --> Due
    Due --> Running: the signal is taken first
    Running --> Resting: nothing left
    Running --> Failed: no answer, or a refusal
    Resting --> Due: 5 minutes, or a signal
    Failed --> Due: 5 seconds, doubled up to 5 minutes, or a signal
```

A pause the service names comes on top. It can be named in any answer, also in
the answer to what a person did here. It is kept with the account and lasts its
time: a run under way ends there, no signal shortens it, and neither does signing in again, opening the
vault again, or a sign-in that can't be read for a moment.

A signal is a sign-in, an opened vault, or a change the person made here. The
loop takes it before it starts, so one that comes during a run starts the next.
When someone else signs in, their first run starts at once, and the end of a
run for the person before changes nothing.

The loop also tells work that waits for the key, such as the
[copies](../../../../design/features/gateway/cloud-copies.md). It looks at the vault every 5 seconds. When the vault
is locked, or someone else is there, it says that nobody has the key. The next
run says again which version is here.

## Rules the model checks

Two people, a vault opened three times, one run at a time. Each run of the
model looks at one half: whom it works for, or when.

| Rule | Meaning |
|---|---|
| `WorksOnlyForThePresent` | A call is made only for the person who is signed in now. |
| `ChangesTheAskersOnly` | A change that waited is made for the person who asked, in the opening of the vault they asked in, or not at all. |
| `KnownWorkIsPickedUp` | Work this gateway knows of is under way, or has a time it is tried. |
| `NeverRushed` | After a failure the loop waits or was told to look, and a pause the service named for the account always passes. |
| `PauseIsForThePresent` | One person's failures never hold up the next. |

Each control in
[account-key-upkeep.mjs](../../../../scripts/state-docs/probes/account-key-upkeep.mjs)
takes one of these away and breaks a rule.

## Left out

- What a run does. That is in the pages below.
- The moment between a sign-out and its signal. The vault's entry goes first,
  and the calls of a run still under way can reach the service in between.
- Work another device left. The loop finds it at its next run.

## Further reading

- [The account key in the app](../../../../design/features/gateway/account-key-connection.md), the rules and their tests
- [Keep and replace the account key](account-key-keeping.md)
- [Turn server access on and off](account-key-choices.md)
