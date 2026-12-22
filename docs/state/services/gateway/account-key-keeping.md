---
id: gateway-account-key-keeping
title: Keep, replace and re-lock the account key
kind: statechart
status: proposed
parent: gateway
summary: The cloud keeps one signed account key record; a device decides on the
  newest record it accepted, saves its change before it sends it and names the
  revision it was decided on; shutting a device out makes a new key, and a
  vault's new recovery code stays marked until the cloud holds its lock and no
  longer the old one.
sources:
  - crates/nessa-account-key-core/src/reading.rs
  - crates/nessa-account-key-core/src/upkeep.rs
  - crates/nessa-account-key-core/src/lock_again.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AccountKeyKeeping.tla
  config: tla/services/gateway/AccountKeyKeeping.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T09:22:06.170Z
  config: tla/services/gateway/AccountKeyKeeping.cfg
  modelDigest: b9a4bb820d5e901d2e90416f3bf3fb86ee9609ce95689b37cae282ddc1d89e5f
  states: 555
  held:
    - TypeOK
    - OneFirstKey
    - SomebodyCanGoOn
    - ShutOutStaysOut
    - NeverDecidesOnOlder
    - UnmarkedMeansStored
    - NewCodeIsKept
  broke: []
  unchecked: []
---
# Keep, replace and re-lock the account key

The cloud holds one account key record for a person: the public key, and the
account secret locked for each device and for the recovery code. Every device
of the person may change it, a device can be offline for weeks, an answer can
be lost, and the service can show an old record.

## One change

```mermaid
stateDiagram-v2
    [*] --> Settled
    Settled --> Saved: decide on the newest accepted record, save the change here
    Saved --> Saved: no answer, send the same change again
    Saved --> Settled: the record holds this change
    Saved --> Settled: another change came first, drop it and decide again
```

The change is saved with everything needed to go on, a new account secret
included, before it is sent. So a crash never leaves a record in the cloud
that nobody can open. A record is accepted only when its signature is right
and it is no older than what this device has seen. A new account key is
accepted only through the signatures that link it to the one before.

## The recovery code

The person has one recovery code. The vault owns it, and keeps a mark when a
new code still has to reach the cloud.

```mermaid
stateDiagram-v2
    [*] --> Agreed: vault and cloud hold the same code
    Agreed --> Marked: a new code is made on this computer
    Marked --> Locked: the cloud stored the lock for it, and dropped the old one
    Locked --> Agreed: read back, mark cleared
    Agreed --> Other: another computer stored a newer code
    Other --> Agreed: this vault takes that code
```

A crash or a lost connection anywhere leaves the mark, and the same steps run
again. A marked vault never takes the older code from the cloud.

## Upkeep

After every read, one step is chosen from what is stored, so it can stop
anywhere and go on: send a saved change, lock for this vault's code, clear the
mark, take the stored code, lock the artifact keys again, or rest. Artifact
keys follow the contract's own order (KEYS-014): a new version, copies sealed
with it, copies signed again, then the old version removed.

## Rules the model checks

Two devices, one record, lost answers, crashes and old reads.

| Rule | Meaning |
|---|---|
| `OneFirstKey` | Two devices that make the first key at once end with one. |
| `SomebodyCanGoOn` | While a key is stored, a device named in it can open it and go on from it. |
| `ShutOutStaysOut` | A device that was shut out is in no later record and knows no later secret, unless it is let in again. |
| `NeverDecidesOnOlder` | A device decides on nothing older than what it accepted. |
| `UnmarkedMeansStored` | A vault without the mark has a code the cloud has held. |
| `NewCodeIsKept` | A marked vault keeps the code the person was just shown. |

Each control in
[account-key-keeping.mjs](../../../../scripts/state-docs/probes/account-key-keeping.mjs)
takes one of these away and breaks a rule. Two more show that a device can be
shut out and that both vaults can end with a second code.

## Left out

- Starting over after every device and the code are lost. The person removes
  their copies first, and the service checks that (KEYS-013).
- Several devices let in at once. Each is its own change to the record.
- Two vaults with new codes that both wait: the later one stored wins, and the
  other vault takes it once its own mark is cleared.
- The artifact keys. Their order is proven for one key, with an old version
  and two copies, in `lock_again_proofs.rs`.

## Further reading

- [Let a new device into the account key](account-device-approval.md)
