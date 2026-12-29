---
id: gateway-account-key-keeping
title: Keep and replace the account key
kind: statechart
status: proposed
parent: gateway
summary: The cloud keeps one signed account key record; a device decides on the
  newest record it accepted and names the revision it was decided on; shutting a
  device out makes a new key, and a vault's new recovery code stays marked until
  the cloud holds its lock and no longer the old one.
sources:
  - crates/nessa-account-key-core/src/reading.rs
  - crates/nessa-account-key-core/src/upkeep.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AccountKeyKeeping.tla
  config: tla/services/gateway/AccountKeyKeeping.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T15:44:24.053Z
  config: tla/services/gateway/AccountKeyKeeping.cfg
  modelDigest: c8005f1ecc458c15a0f56ddbba584bffdc984d2cbed48171ccff25edbfee7b1a
  states: 1322
  held:
    - TypeOK
    - OneFirstKey
    - SomebodyCanGoOn
    - ShutOutStaysOut
    - NeverDecidesOnOlder
    - NeverForgetsHowFar
    - UnmarkedMeansStored
    - NewCodeIsKept
  broke: []
  unchecked: []
---
# Keep and replace the account key

The cloud holds one account key record for a person: the public key, and the
account secret locked for each device and for the recovery code. Every device
of the person may change it, a device can be offline for weeks, an answer can
be lost, and the service can show an old record.

## One change

```mermaid
stateDiagram-v2
    [*] --> Reading
    Reading --> Sent: decide on the newest accepted record, name its revision
    Sent --> Done: the record holds this change
    Sent --> Reading: no answer, or another change came first
    Done --> [*]
```

A change is not saved here. A device that crashed or got no answer reads the
record again, finds its change there or decides anew. It can always open the
new key, because each record carries the older secrets locked for the newest
one, and names the device. Only the very first secret is saved before it is
sent: no earlier key leads to it.

Each attempt to shut a device out makes its own new secret. The service may
have kept an attempt it never stored, and that one still names devices that
are removed later.

A record is accepted only when its signature is right and it is no older than
what this device has seen, also when the device was shut out in between. A new
account key is accepted only through the signatures that link it to the one
before.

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
anywhere and go on: clear the mark, take the stored code, lock the artifact keys
again, or rest. Upkeep never puts a new code into the record: that makes a new
account key, which the person orders with the old code, or without it when they
lost it ([When somebody replaced the account key](account-key-takeover.md)). Artifact keys follow the
contract's own order (KEYS-014): a new version, copies sealed with it, copies
signed again, then the old version removed. The key of a page's link is not
replaced but signed again, and gets no server (ACCTKEY-032). When that counts as finished is in
[Turn server access on and off](account-key-choices.md).

Every device works this out from the record itself, so a device can finish
what a lost one started.

## Rules the model checks

Up to three devices, one record, lost answers, crashes, old reads and changes
the service kept. Each run looks at one part, so all of it stays small enough
to check.

| Rule | Meaning |
|---|---|
| `OneFirstKey` | Two devices that make the first key at once end with one. |
| `SomebodyCanGoOn` | While a key is stored, a device named in it can open it and go on from it. |
| `ShutOutStaysOut` | A device that was shut out never had the secret of the current record in its hands, not even from a change that was never stored. |
| `NeverDecidesOnOlder` | A device decides on nothing older than what it accepted. |
| `NeverForgetsHowFar` | A device that was shut out still knows the newest record it saw. |
| `UnmarkedMeansStored` | A vault without the mark has a code the cloud has held. |
| `NewCodeIsKept` | A marked vault keeps the code the person was just shown. |

Each control in
[account-key-keeping.mjs](../../../../scripts/state-docs/probes/account-key-keeping.mjs)
takes one of these away and breaks a rule. Three more show that a device can be
shut out, that both vaults can end with a second code, and that a device that
was shut out can get back in.

## Left out

- Starting over after every device and the code are lost. The new computer
  deletes what only the old key opens and then stores the next version of the
  key with nothing earlier; the service checks that no key is left (KEYS-013).
  Any other device of the account is told that the key was replaced. The order
  is in [its feature file](../../../../design/features/gateway/account-key.md#starting-over-step-by-step).
- Several devices let in at once. Each is its own change to the record.
- Two vaults with new codes that both wait: the later one stored wins, and the
  other vault takes it once its own mark is cleared.

## Further reading

- [Let a new device into the account key](account-device-approval.md)
- [Turn server access on and off](account-key-choices.md)
- [Which of your devices the others trust](account-device-trust.md)
- [When somebody replaced the account key](account-key-takeover.md)
