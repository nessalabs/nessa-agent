---
id: gateway-account-key-people
title: Whose key an artifact key is locked for
kind: statechart
status: proposed
parent: gateway
summary: A device keeps the key it was first told for a person until the codes
  are compared; the owner's signed list says which key each person's entry was
  locked for, so another device never asks the service for it, and one place
  decides which signed list counts, so nobody who was taken off comes back.
sources:
  - crates/nessa-account-key/src/application/artifact_keys.rs
  - crates/nessa-account-key/src/application/lists.rs
  - crates/nessa-account-key/src/application/lock_again.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AccountKeyPeople.tla
  config: tla/services/gateway/AccountKeyPeople.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T11:43:56.173Z
  config: tla/services/gateway/AccountKeyPeople.cfg
  modelDigest: a18bb8c9f8e033d6eac0acc15a3c16dc2718b3e8c02e3f355bbad95d780d3879
  states: 1455
  held:
    - TypeOK
    - ComparedStays
    - NothingInvented
    - TakenOffStaysOff
    - SharedMeansLocked
    - NeverGoesBack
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
When it keeps an older or a next key of the same person, it goes on from the
newer of the two, so nobody is taken back to a key they left behind.
When the device itself keeps another key for a person, it leaves that person
out and records it. The person here then compares codes and shares again.

Sharing here again goes on from the list in the same way. When the entry is for
somebody else, the key this device keeps goes first, but only when it is no
older than the one on the list. Otherwise the person has to compare codes.

One person's trouble never stops a key from being replaced for the others. A
key nothing can be locked for counts as a changed one.

## Which list counts

Each device remembers the newest list it has seen of an artifact key, with its
signature and the version of the account key that signed it.

```mermaid
stateDiagram-v2
    [*] --> Read: the service shows a list
    Read --> Refused: older than the newest seen, or another one in its place
    Read --> Refused: signed with an older account key than one seen before
    Read --> Refused: not signed by the owner
    Read --> LockAgain: signed with an account key from before the last finished run
    Read --> Accepted: anything else
    LockAgain --> Accepted: a new version for the owner alone
```

Only an accepted list can be changed or replaced, and the change starts from
exactly that list. A device changes one list at a time: from reading it until
its own next one is noted, no other change of its own can start. An answer
counts only when it is exactly what the device signed. A list signed with an earlier account key is never
remembered as the newest, so a removed device can't push the real one out.
After its removal is finished, nobody it names gets the key.

Sharing always writes the entry again, so "shared" means locked for the key
this device keeps. Taking somebody off is always written too, also when the
list does not name them. A share that failed can then no longer be stored.

## Rules the model checks

One friend with a real key and a next one, a service that can tell a fake one,
two devices of the owner, and three revisions of one list. Each run looks at
one half: whose key a device takes, or which list counts, while a removed
computer still signs lists with the old account key.

| Rule | Meaning |
|---|---|
| `ComparedStays` | Once codes were compared on a device, it keeps the real key. |
| `NothingInvented` | No device puts a fake key on a list by itself. It can only carry on one that a person's first share put there. |
| `TakenOffStaysOff` | A device never puts back a person it took off. |
| `NeverGoesBack` | A friend's entry never goes back from their next key to the one before. |
| `SharedMeansLocked` | "Shared" means the entry is locked for the key this device keeps. |

Each control in
[account-key-people.mjs](../../../../scripts/state-docs/probes/account-key-people.mjs)
takes one of these away and breaks a rule. Two more show that a first share can
be fooled, and that a friend can be taken off.

## Left out

- Following the signatures from one key of a friend to the next. That is one
  check in the code, used for the person's own key and for others, and tested
  there.
- When the old account key stops counting. That is in
  [Turn server access on and off](account-key-choices.md) and in the tests.
- What a fake key could open before the codes were compared. It stays open to
  the service.

## Further reading

- [Turn server access on and off](account-key-choices.md)
- [Keep and replace the account key](account-key-keeping.md)
