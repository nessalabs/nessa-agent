---
id: gateway-account-key-takeover
title: When somebody replaced the account key
kind: statechart
status: proposed
parent: gateway
summary: A device follows a new account key without asking only when the
  person's recovery code signed every step to it; otherwise it keeps what it has
  and asks, and the code can always take the key back from the last version it
  approved.
sources:
  - crates/nessa-account-key-core/src/following.rs
  - crates/nessa-account-key/src/domain/following.rs
  - crates/nessa-account-key/src/application/following.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AccountKeyTakeover.tla
  config: tla/services/gateway/AccountKeyTakeover.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T15:42:51.597Z
  config: tla/services/gateway/AccountKeyTakeover.cfg
  modelDigest: 6c3468dd4d238790b6bc7efcbc22ca7cf10e1e86a5f379e0104d7471d514775a
  states: 566
  held:
    - TypeOK
    - ThiefIsNeverFollowed
    - TheCodeCanTakeItBack
    - ThiefSignsNothing
    - VaultKeepsTheirCode
    - OneLine
  broke: []
  unchecked: []
---
# When somebody replaced the account key

Removing a lost device makes a new version of the account key. A new version
names the one it follows and is signed with that one's key. Someone with a
stolen device holds that key too, so they can go first and replace it
themselves.

They don't have the recovery code. The code gives a second key, the approver.
Its public half is part of every version, and a new version can carry a second
signature made with the approver of the version it follows.

## A new version, as a device sees it

```mermaid
stateDiagram-v2
    [*] --> Current: the newest version this device goes by
    Current --> Current: a newer one, and the code signed every step to it
    Current --> Out: the same, and this device is not in it
    Current --> Replaced: a newer one, and a step without the code
    Replaced --> Current: the person says it was them
    Replaced --> Out: the same, and this device is not in it
    Replaced --> Current: the person types the code and takes the key back
    Replaced --> Current: a still newer one that the code signed
    Replaced --> Out: a still newer one that the code signed, without this device
    Out --> Current: let in again on a device that is in
```

While it says Replaced, a device keeps its secret, also when the new version
leaves it out. It makes and shares nothing, and takes no recovery code from the
new version.

It also says Replaced when the new version doesn't follow from any version it
knows. That happens to a device that was let in with a version that was taken
back later. A yes then lets go of the key, and the device is let in again.
Nothing about such a version is kept, because a service could have made it up.

A thief can also spoil what is stored for one device. When the lock for this
device doesn't open, it asks as well. When only the record of the version it
already holds changed, it goes on with the secrets it has, the earlier ones
too, and puts them back with its next change. The code always works, because
taking the key back uses this device's own copy and nothing the thief locked.

The device keeps the last version it reached by the code alone. Saying yes to a
version doesn't move that mark. So when the yes was a mistake, the code still
takes the key back from there.

## Taking the key back

```mermaid
sequenceDiagram
  participant T as Thief with a stolen device
  participant S as Nessa Cloud
  participant D as Your device
  participant F as A friend
  T->>S: version 2, follows 1, without the code
  D->>S: reads version 2
  D->>D: says that the key was replaced, and keeps version 1
  Note over D: The person types the recovery code
  D->>S: asks for the last version the code approved, which is 1
  D->>S: version 3, follows 1, signed with the code, only for this device
  F->>S: reads version 3
  F->>F: follows it from 1, and never takes anything signed by 2
```

Which versions count is found by going from one to the one it follows, never
by counting down. Version 2 was skipped, so its signatures count for nothing,
and what was locked for it is dropped.

Nobody can tell which other devices the thief holds, or let in. So the key that
was taken back is locked only for the device where the person typed the code.
The others are let in again, with the number. Nessa's servers keep their access
only when it is on in the approved version, in the newest one, and in the last
one this device accepted.

A person who lost the code replaces the key on a device and gets a new code.
Everything stays, and their other devices and friends are asked.

## Rules the model checks

Two of the person's devices and a thief who holds the first secret. The person
may have lost the code and may say yes to the wrong version. The service may
show any version somebody made.

| Rule | Meaning |
|---|---|
| `ThiefIsNeverFollowed` | A device goes by a thief's version only after the person said yes to it there. |
| `TheCodeCanTakeItBack` | The last approved version is always the person's own, and the device still holds its secret. |
| `ThiefSignsNothing` | No signature of a thief's version counts, unless the person said yes. |
| `VaultKeepsTheirCode` | A vault never takes a thief's recovery code for the person's. |
| `OneLine` | The version a device goes by always follows from its last approved one. |

Each control in
[account-key-takeover.mjs](../../../../scripts/state-docs/probes/account-key-takeover.mjs)
takes one of these away and breaks a rule. One more shows that the key can be
taken back and every device follows.

## Left out

- Friends. They follow a person's key by the same rule and hold no secret of it.
- What the service stores. Its side is modelled in the contract, in
  `contract/keys/model/taking-over.test.ts` of nessa-pages.
- A thief who has the recovery code. Nothing here stops that.

## Further reading

- [Keep and replace the account key](account-key-keeping.md)
- [Which of your devices the others trust](account-device-trust.md)
