---
id: gateway-cloud-call
title: One call to Nessa Cloud
kind: statechart
status: implemented
parent: gateway
summary: A device signs each try of a call again, sends the same change, sets
  its clock once, stops when its sign-in ends, and says "not done" only when
  that can't turn out wrong later.
sources:
  - crates/nessa-cloud-client-core/src/call.rs
  - crates/nessa-cloud-client/src/application/signed_in.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CloudCall.tla
  config: tla/services/gateway/CloudCall.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T09:48:20.886Z
  config: tla/services/gateway/CloudCall.cfg
  modelDigest: a9b95255c022d7464650ff202ecd8b16a8540060fb03e51c2209a4eeadb3f2ba
  states: 1688
  held:
    - TypeOK
    - NotDoneIsTrue
    - DoneIsTrue
    - MadeOnce
    - OnlyForItsSignIn
    - FewTries
  broke: []
  unchecked: []
---
# One call to Nessa Cloud

A gateway and a phone ask [Nessa Cloud](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/devices/devices.md)
with requests that the device signs. This page follows one such call from its
first try to what the caller is told.

## The call

```mermaid
stateDiagram-v2
    [*] --> Ready
    Ready --> Sending: the sign-in still counts, sign with the time of now
    Ready --> Ready: never left, wait
    Sending --> Over: an answer, or a refusal
    Sending --> Ready: clock_off for the first time, set the difference
    Sending --> Ready: slow_down, wait as long as it says
    Sending --> Ready: no answer, or temporarily_unavailable, wait
    Ready --> Over: the sign-in ended, or no try is left
    Sending --> Over: the sign-in ended, or no try is left
    Over --> [*]
```

A call belongs to one sign-in from its start. When that ends, the call ends at
once, also while it waits or listens. Another sign-in on the same device never
takes it over.

## What the caller is told

| End | May the change have happened? |
|---|---|
| An answer | Yes, it did |
| A refusal, and every try before it was answered | No |
| A refusal after a try that got no answer | Unknown. That try can still arrive |
| No answer, or `temporarily_unavailable`, at the last try | Unknown |
| The sign-in ended while a try was under way or after a lost one | Unknown |
| Nothing ever left the device | No |

"Unknown" is safe to repeat with the same request id. The service gives the
first answer again.

## Rules the model checks

Two sign-ins, three tries, a clock that can go wrong at any time, and tries that
arrive after they were given up on.

| Rule | Meaning |
|---|---|
| `NotDoneIsTrue` | "Not done" is said only when the change isn't made and no try is on its way. |
| `DoneIsTrue` | "Done" is said only when it is made. |
| `MadeOnce` | However often it is sent, and however late a try arrives, it is made once. |
| `OnlyForItsSignIn` | Nothing is sent or told for a sign-in after it ended, or by another one. |
| `FewTries` | It is sent at most three times, and once more after setting the clock. |

Each control in
[cloud-call.mjs](../../../../scripts/state-docs/probes/cloud-call.mjs) takes one
of these away and breaks a rule.

## Left out

- How long the waits are. The proofs in `nessa-cloud-client-core` bound them.
- Renewing the token. Both tokens count and other calls don't wait for it, so its
  order doesn't matter.
- The moment between a sign-in ending and this device hearing of it. The service
  refuses what arrives then.

## Further reading

- [One client for Nessa Cloud](../../../../design/features/gateway/cloud-client.md), the rules and their tests
- [When the gateway works on the account key](account-key-upkeep.md)
