---
id: gateway-cloud-area
title: Answer a call about Nessa Cloud
kind: statechart
status: implemented
sourceRevision: "a7c61d14adbd5598bbd6859c92c3ec2b7197b5a4"
parent: gateway
summary: The gateway's cloud area lets a person use only their own Nessa Cloud
  account, stops at the end of the sign-in it began with, and says "not done"
  only when that is certain.
sources:
  - crates/nessa-gateway-cloud/src/methods/mod.rs
  - crates/nessa-gateway-cloud/src/methods/its_person.rs
  - crates/nessa-gateway-cloud/src/methods/refusal.rs
  - crates/nessa-server/src/composition/cloud_area.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CloudArea.tla
  config: tla/services/gateway/CloudArea.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-24T02:01:20.230Z
  config: tla/services/gateway/CloudArea.cfg
  modelDigest: e2eeb76edb3a663b9fee8e328782c2e8611e4c0ee535e7981e4e7e5e944f5cce
  states: 784
  held:
    - TypeOK
    - OnlyTheirOwn
    - NothingAfterItsEnd
    - NoIsTrue
    - DoneIsTrue
    - ReadyOnceOpen
  broke: []
  unchecked: []
---
# Answer a call about Nessa Cloud

An app asks the gateway for 67 things about Nessa Cloud, from who is signed in to
publishing a page. One area answers them all. This page follows one of those
calls, and what the area holds of the vault while calls come and go.

## The call

```mermaid
stateDiagram-v2
    [*] --> Asked
    Asked --> Held: the account signed in is theirs / keep its sign-in
    Asked --> Over: vault locked, nobody signed in, or somebody else's
    Held --> Held: ask Nessa Cloud [the sign-in still counts]
    Held --> Over: an answer, shown only while the sign-in counts
    Held --> Over: the sign-in ended or the vault locked
    Over --> [*]
```

Cedar decides whether the account is theirs, with the grant that the method is
listed with. The call then holds that sign-in. A later sign-in on the same
computer never takes the call over.

## The vault's codes

```mermaid
stateDiagram-v2
    [*] --> Locked
    Locked --> Opened: set up, unlocked or recovered
    Opened --> Ready: the area is lent the codes / look soon
    Opened --> Locked: lock
    Ready --> Locked: lock / the lent codes stop working
```

Three requests can open the vault, and each tells the same listener. Without
that, the account key would wait for its next timed look.

## What the caller is told

| End | Answer |
|---|---|
| Refused before Nessa Cloud was asked | The reason. Nothing changed |
| Nessa Cloud refused the one step there is | The reason. Nothing changed |
| Nessa Cloud refused a step of several, as when publishing | The reason, and unknown |
| No answer, or one that can't be read | Unknown |
| The sign-in ended after it was asked | Unknown |
| A step on this computer failed after the change was made | Unknown |

## Who owns what

| Fact | Owner |
|---|---|
| Who is signed in, and when that ends | [The sign-in](cloud-sign-in.md) and [its door](sign-in-door.md) |
| Whether the account is this person's | Cedar |
| Trying again, and whether a lost try can still arrive | [One call to Nessa Cloud](cloud-call.md) |
| What an open document tells one window | [The connection](connection-work.md) |
| When the account key is looked at | [Its upkeep](account-key-upkeep.md) |
| What each end means to the person who asked | The area |

## Rules the model checks

Two accounts, two vault openings, one call, and a change that can happen after
its call was answered.

| Rule | Meaning |
|---|---|
| `OnlyTheirOwn` | A call works for the account of the person who asked |
| `NothingAfterItsEnd` | Nothing is asked, shown or read for a sign-in or a vault opening that ended |
| `NoIsTrue` | "Not done" is said only when the change isn't made and won't be |
| `DoneIsTrue` | "Done" is said only when it is made |
| `ReadyOnceOpen` | While the vault is open, the area has its codes or is about to get them |

Each control in
[cloud-area.mjs](../../../../scripts/state-docs/probes/cloud-area.mjs) takes one
guard away and breaks a rule.

## Left out

- The moment between the last look at the sign-in and the answer reaching the
  app. A sign-out in that moment comes after the answer.
- Which ends of each method are certain. Tests hold them, one table for each
  group of methods.

## Further reading

- [Answer the Nessa Cloud methods](../../../../design/features/gateway/cloud-area.md),
  the rules and their tests
