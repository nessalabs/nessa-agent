---
id: gateway-account-device-approval
title: Let a new device into the account key
kind: statechart
status: proposed
parent: gateway
summary: A new device asks to be let in, one of the person's devices answers,
  both show the same six digits, the person confirms on both, and only then is
  the account secret locked for the new device; what a device read first is
  saved before it speaks, and answers are counted, so a dishonest service can
  neither aim for a matching number nor try many times.
sources:
  - crates/nessa-account-key-core/src/joining.rs
  - crates/nessa-account-key-core/src/letting_in.rs
  - crates/nessa-cloud-sealing/src/approval.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AccountDeviceApproval.tla
  config: tla/services/gateway/AccountDeviceApproval.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T10:06:52.005Z
  config: tla/services/gateway/AccountDeviceApproval.cfg
  modelDigest: 480951d02b2d04c1a4916d58544e8ebe70050f589ef937c129b01667d4bcd899
  states: 392
  held:
    - TypeOK
    - OnlyTheNewDeviceIsLetIn
    - NeverInAStrangersAccount
    - InMeansLetIn
    - FewGuesses
  broke: []
  unchecked: []
---
# Let a new device into the account key

A person's account secret opens everything of theirs in Nessa Cloud. A new
computer, browser or server gets it only from a device that already has it (or
from the recovery code). Our service carries the messages, so the design
assumes the service may lie.

```mermaid
sequenceDiagram
  participant N as New device
  participant S as Nessa Cloud
  participant O as Your other device
  N->>S: asks, with a promise of its public key and nonce
  O->>O: saves the promise
  O->>S: answers with its nonce and the account's public key
  N->>N: saves the answer
  N->>S: shows its public key and nonce
  O->>O: checks them against the saved promise
  Note over N,O: Both show six digits. The person confirms on both.
  O->>S: locks the account secret for the new device
  N->>N: opens it and checks it is the account it was answered for
```

Each device also has a signing key of its own. The promise and the digits cover
both, so each side knows the other's afterwards. What that is for is in
[Which of your devices the others trust](account-device-trust.md).

## The new device

```mermaid
stateDiagram-v2
    [*] --> Asked: ask, promise saved
    Asked --> Answered: first answer read and saved
    Answered --> Answered: any later answer is ignored
    Answered --> Confirmed: the person says the numbers match
    Confirmed --> In: a lock opens to the answered account
    Asked --> Over: cancelled or expired
    Answered --> Over: cancelled or expired
    In --> [*]
    Over --> [*]
```

It shows its nonce only once the answer is saved. A lock counts, not the
approval, so a device the person confirmed can finish after the ten minutes are
over. If what it saved is lost, it asks again with a new nonce.

## The device that lets it in

```mermaid
stateDiagram-v2
    [*] --> Kept: first promise read and saved
    Kept --> Shown: key and nonce fit the promise
    Kept --> Kept: they do not fit, ignored
    Shown --> LetIn: the person enters the same number in time
    Kept --> Over: denied or expired
    Shown --> Over: denied or expired
    LetIn --> [*]
    Over --> [*]
```

Each answer gives the service one guess, so this device keeps its own count: at
most eight answers in its own ten minutes. An approval that was answered counts
for the whole ten minutes, also when the service says it is over.

```mermaid
stateDiagram-v2
    [*] --> Counted: answered
    Counted --> Counted: over, says the service or the person
    Counted --> Free: ten minutes on this device's own clock
    Free --> [*]
```

## Rules the model checks

The service can pass on the real value, put its own in its place, or search for
one of its own that gives the same number. It can search only after it knows
every other value in that number.

| Rule | Meaning |
|---|---|
| `OnlyTheNewDeviceIsLetIn` | The account secret is never locked for the service. |
| `NeverInAStrangersAccount` | The new device never joins an account the service made for it. |
| `InMeansLetIn` | A device counts as in only after another device let it in and the person confirmed on it. |
| `FewGuesses` | This device never gives more answers than it allows, whatever the service says about them. |

Each control in
[account-device-approval.mjs](../../../../scripts/state-docs/probes/account-device-approval.mjs)
takes one check away and breaks a rule: speaking before saving, taking a second
value, not checking the promise, showing the nonce early, asking the person on
one screen only, not counting an answer once its approval is over, and trusting whatever the lock holds. One more shows that an
honest approval succeeds.

## Left out

A blind guess of the number (one in a million for each answer, eight answers in
ten minutes, and the person still has to confirm it) and a service
that stops carrying messages: the approval then ends after ten minutes.
Joining with the recovery code is not an approval. Its limit is in the
[keys contract](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/keys/keys.md#known-limits).

## Further reading

- [Keep and replace the account key](account-key-keeping.md)
