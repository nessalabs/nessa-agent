---
id: gateway-account-key-people
title: Whose key an artifact key is locked for
kind: statechart
status: proposed
parent: gateway
summary: A device keeps the key it was first told for a person until the codes
  are compared; the owner's signed list says which key each person's entry was
  locked for, so another device never asks the service for it, never works from
  a list older than one it has seen, and never puts back a person it took off.
sources:
  - crates/nessa-account-key/src/application/artifact_keys.rs
  - crates/nessa-account-key/src/application/lock_again.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AccountKeyPeople.tla
  config: tla/services/gateway/AccountKeyPeople.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T10:53:05.853Z
  config: tla/services/gateway/AccountKeyPeople.cfg
  modelDigest: 7d4a6ec5fd3d4e68daf60ddc3ce291169ddc3c9b7116d9e6639efed74de73371
  states: 1408
  held:
    - TypeOK
    - ComparedStays
    - NothingInvented
    - TakenOffStaysOff
    - SharedMeansLocked
  broke: []
  unchecked: []
---
# Whose key an artifact key is locked for

Sharing locks an artifact key for another person's account key. The service
tells which key that is, and it can lie. The first time, on the first device,
there is nothing to check its word against.

## One person, on one device

```mermaid
stateDiagram-v2
    [*] --> Told: the first time, the service's word is kept
    Told --> Told: a next key that the kept one signed
    Told --> Refused: any other key
    Refused --> Compared: the person enters the code the other one read out
    Told --> Compared: the same
    Compared --> Compared: a next key that the kept one signed
```

A key is kept only when nothing else was kept since the question was asked. A
late answer never replaces a key the person compared meanwhile. The typed code
is checked also when the device already keeps a key.

## The list goes on

The owner signs the list of people, and each entry says which key it was
locked for. A device that replaces an artifact key, or shares it with somebody
else, takes each person from that list, and follows signed keys from there.
When the device itself keeps another key for a person, it leaves that person
out and records it. The person here then compares codes and shares again.

Each device remembers the newest list it has seen of an artifact key, and
works from nothing older. Sharing always writes the entry again, so "shared"
means locked for the key this device keeps.

## Rules the model checks

One friend with a real key, a service that can tell a fake one, two devices of
the owner, and three revisions of one list.

| Rule | Meaning |
|---|---|
| `ComparedStays` | Once codes were compared on a device, it keeps the real key. |
| `NothingInvented` | No device puts a fake key on a list by itself. It can only carry on one that a person's first share put there. |
| `TakenOffStaysOff` | A device never puts back a person it took off. |
| `SharedMeansLocked` | "Shared" means the entry is locked for the key this device keeps. |

Each control in
[account-key-people.mjs](../../../../scripts/state-docs/probes/account-key-people.mjs)
takes one of these away and breaks a rule. Two more show that a first share can
be fooled, and that a friend can be compared with and taken off.

## Left out

- The next keys of a friend. Following the signatures is one check in the
  code, used for the person's own key and for others, and tested there.
- What a fake key could open before the codes were compared. It stays open to
  the service.

## Further reading

- [Turn server access on and off](account-key-choices.md)
- [Keep and replace the account key](account-key-keeping.md)
