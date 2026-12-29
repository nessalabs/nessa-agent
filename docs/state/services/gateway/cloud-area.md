---
id: gateway-cloud-area
title: Answer a call about Nessa Cloud
kind: statechart
status: implemented
sourceRevision: "6248ec19aad901c4f14e85afd119dfbdc595021d"
parent: gateway
summary: The gateway's cloud area lets a person use only their own Nessa Cloud
  account, stops at the end of the sign-in it began with, and says "not done"
  only when the work never began.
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
  sourceRevision: "6248ec19aad901c4f14e85afd119dfbdc595021d"
  checker: tlc-1.7.4
  date: 2026-12-29T12:06:20.507Z
  config: tla/services/gateway/CloudArea.cfg
  modelDigest: a13ffcee97a72e4dbe2a26f468d579afedd89e53aac05f1c5263d55fd7466413
  states: 744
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

An app asks the gateway for about fifty things about Nessa Cloud, from who is signed in to
publishing a page. One area answers them all. This page follows one of those
calls, and what the area hears of the vault while calls come and go.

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

## When the vault opens

```mermaid
stateDiagram-v2
    [*] --> Locked
    Locked --> Opened: set up, unlocked or recovered
    Opened --> Ready: the area hears of it / look at the account soon
    Opened --> Locked: lock
    Ready --> Locked: lock
```

Three requests can open the vault, and each tells the same listener. Without
that, copies would wait for their next timed look.

## What the caller is told

| End | Answer |
|---|---|
| Refused before the work began | The reason. Nothing changed |
| Refused by Nessa Cloud, or by a step on this computer | The reason. It may have happened |
| No answer, or one that can't be read | It may have happened |
| The sign-in ended after it was asked | It may have happened |

## Who owns what

| Fact | Owner |
|---|---|
| Who is signed in, and when that ends | [The sign-in](cloud-sign-in.md) and [its door](sign-in-door.md) |
| Whether the account is this person's | Cedar |
| Trying again, and whether a lost try can still arrive | [One call to Nessa Cloud](cloud-call.md) |
| What an open document tells one window | [The connection](connection-work.md) |
| What each end means to the person who asked | The area |

## Rules the model checks

Two accounts, two vault openings, one call, and a change that can happen after
its call was answered.

| Rule | Meaning |
|---|---|
| `OnlyTheirOwn` | A call works for the account of the person who asked |
| `NothingAfterItsEnd` | Nothing is asked, shown or read for a sign-in or a vault opening that ended |
| `NoIsTrue` | "Not done" is said only when nothing was asked of Nessa Cloud |
| `DoneIsTrue` | "Done" is said only when it is made |
| `ReadyOnceOpen` | While the vault is open, the area looked at the account or is about to |

Each control in
[cloud-area.mjs](../../../../scripts/state-docs/probes/cloud-area.mjs) takes one
guard away and breaks a rule.

## Left out

- The moment between the last look at the sign-in and the answer reaching the
  app. A sign-out in that moment comes after the answer.

## Further reading

- [Answer the Nessa Cloud methods](../../../../design/features/gateway/cloud-area.md),
  the rules and their tests
