---
id: gateway-account-device-trust
title: Which of your devices the others trust
kind: statechart
status: proposed
parent: gateway
summary: A device trusts the devices whose number the person compared on it, and
  whoever those introduced, one after the other; removing a device makes a new
  account key locked only for the devices the remover still trusts without it.
sources:
  - crates/nessa-account-key-core/src/trust.rs
  - crates/nessa-account-key/src/domain/devices.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AccountDeviceTrust.tla
  config: tla/services/gateway/AccountDeviceTrust.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T14:22:14.608Z
  config: tla/services/gateway/AccountDeviceTrust.cfg
  modelDigest: 7d18548be652d6d95d72c3b32b158659f90b77882427b0298561e446dd3b4250
  states: 598
  held:
    - TypeOK
    - ThiefIsOut
    - TheirOwnStay
    - NobodyHides
  broke: []
  unchecked: []
---
# Which of your devices the others trust

Every device that is in holds the account secret, and whoever holds it can
write a lock for any device into the account key record. So the record alone
does not say that a device is the person's. Someone with a stolen laptop could
add a device of their own, and it would get the next account key too when the
laptop is removed.

Each device therefore has a signing key that never leaves it. The six digits
cover it, so two devices know each other's after the person compared them.

## One device, as another one sees it

```mermaid
stateDiagram-v2
    [*] --> Unknown: a lock with its name is in the record
    Unknown --> Compared: the person compared the number on both
    Unknown --> Introduced: a trusted device introduced this lock
    Compared --> Unknown: its lock has another signing key now
    Introduced --> Unknown: whoever introduced it was removed
    Compared --> Removed: the person removes it
    Unknown --> Removed: any device is removed
    Removed --> [*]
```

An introduction is signed with the introducing device's own key. It covers the
name, the signing key and the key the account secret is locked for, so a lock
with one of them changed is a stranger's.

A device introduces itself and the devices the person compared with it. It does
not pass on what it only heard: otherwise a stolen device's introduction would
live on in the names of others after it was removed. Going from one
introduction to the next still reaches every device.

A record that names one device twice is refused, so nobody can add a second lock
under the name of a device that is trusted.

## Removing a device

The new account key is locked for the remover and for the devices it trusts
without the removed one. A device that nobody trusted introduced has to be let
in again. That is also so for one that got in with only the recovery code.

A device leaves only with a new account key. So when a lock disappears and the
version stays the same, somebody hid it: the device is still listed and can
still be removed.

A new recovery code makes a new account key too, and keeps every device: it is
not about a lost one. Turning server access off keeps the account key.

## Rules the model checks

Four of the person's devices, one of them stolen, and a thief who holds the
account secret and the stolen device's signing key.

| Rule | Meaning |
|---|---|
| `ThiefIsOut` | After the removal, the account key is locked for none of the thief's keys. |
| `NobodyHides` | A stolen device can be removed also after the thief took its lock out of the record. |
| `TheirOwnStay` | When nobody changed the record, a device stays when comparisons lead to it without the removed one. |

Each control in
[account-device-trust.mjs](../../../../scripts/state-docs/probes/account-device-trust.mjs)
takes one of these away and breaks a rule. One more shows that a removal can
follow a changed record.

## Left out

- A thief who acts again after the removal. The new account key is not locked
  for them.
- The recovery code's lock. A thief can write one of their own into the record
  until replacing a key needs the person's code.
- That a comparison ends when the device is gone from the record. A test holds
  it.
- What a thief can break: with the account secret they can take locks and
  introductions out of the record, and the person lets those devices in again.

## Further reading

- [Let a new device into the account key](account-device-approval.md)
- [Keep and replace the account key](account-key-keeping.md)
