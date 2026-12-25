---
id: gateway-account-key-choices
title: Turn server access on and off
kind: statechart
status: proposed
parent: gateway
summary: A choice about the account key that failed on any device can still be
  stored later, so every choice is written, also when the record already says
  it, and turning server access off makes a new account key; the artifact keys
  then follow, and a device says it finished only for the record it holds.
sources:
  - crates/nessa-account-key-core/src/reading.rs
  - crates/nessa-account-key-core/src/lock_again.rs
  - crates/nessa-account-key/src/application/keys.rs
  - crates/nessa-account-key/src/application/lock_again.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AccountKeyChoices.tla
  config: tla/services/gateway/AccountKeyChoices.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T15:14:11.853Z
  config: tla/services/gateway/AccountKeyChoices.cfg
  modelDigest: 9fdad59f1be2a870c121c270ffd6219557e963431123b80599119841bb60a8e6
  states: 1075
  held:
    - TypeOK
    - ChoiceStays
    - NothingSentAfterOff
    - ServersCannotOpenNewThings
    - SettledMeansLocked
  broke: []
  unchecked: []
---
# Turn server access on and off

A person can let Nessa's servers open their things, and take that back. The
same shape holds for letting a device in and then turning it away. Both are
changes to the signed account key record, and both can fail and still be
stored later, because the service may keep a change it was sent.

## One choice

```mermaid
stateDiagram-v2
    [*] --> Done: the record says so
    Done --> Asked: any choice, also the one the record already shows
    Asked --> Done: the record holds this change
    Asked --> Asked: something else changed first
    Asked --> Unsure: no answer, or no
    Unsure --> Asked: any choice
```

A device can't know what the person tried on another one, or whether a change
that failed there may still land. So every choice is written, even when the
record already says it, letting a device in included. It takes the revision the failed change needed, so
only one of the two can be stored. When the service says that something else
changed first, the device reads the record and writes the choice again, until
its own change is stored or the person is told that it failed. A device refuses
a second record with a revision it already accepted.

Turning access off keeps the account key and gives each artifact key the
servers were given a new version with a new secret. A new account key would
need the recovery code, and the servers never had the account key.

## The artifact keys follow

```mermaid
stateDiagram-v2
    [*] --> Unsettled: just let in
    Unsettled --> Running: start for the newest accepted record
    Running --> Running: ask again, then lock one key
    Running --> Unsettled: the record wants something else now
    Running --> Settled: every key listed is locked for that record
    Settled --> Unsettled: a new account key, a change of access, or a doubt
```

A run asks for the record before every step. A key goes to the servers only
while no choice can be made on this device, in one step with looking whether
they may have it. So nothing more goes there once access is off. A key made while the record changed may be missing
from the list a run works from. The device that made it raises a doubt. So does a device whose
record changed the choice, or skipped a revision: a key may have been made for
what was wanted in between, by a device that is gone. A run
settles only the doubts it knew when it started, and only while the record
still wants the same.

## Rules the model checks

One device, another one whose changes only fail, three revisions, and a service
that keeps every change it was sent and shows it whenever it likes. Each run
looks at one half: how a choice is stored, or how the keys follow.

| Rule | Meaning |
|---|---|
| `ChoiceStays` | Once the person was told a choice is done, this device never sees it undone, and no failed change can still undo it. |
| `NothingSentAfterOff` | No key goes to the servers after "off" was done. |
| `ServersCannotOpenNewThings` | With access off and the keys settled, the device uses no key version the servers were given. |
| `SettledMeansLocked` | A device says it finished only when every artifact key is locked for the newest record it accepted. |

Each control in
[account-key-choices.mjs](../../../../scripts/state-docs/probes/account-key-choices.mjs)
takes one of these away and breaks a rule. Two more show that access can go on
and off again, and that a key can be made too late.

## Left out

- A new device and an old list. A device keeps the newest list it saw of each
  key. One that was let in after access went off has seen none, and takes an
  older list of its person when the service shows it.
- A service that shows two devices two different records with the same
  revision. Each device keeps to the one it accepted.
- The order of steps for one key. It is proven, with an old version and two
  copies, in `lock_again_proofs.rs`.

## Further reading

- [Keep and replace the account key](account-key-keeping.md)
- [Whose key an artifact key is locked for](account-key-people.md)
- [Let a new device into the account key](account-device-approval.md)
