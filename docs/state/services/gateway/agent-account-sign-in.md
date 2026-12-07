---
id: gateway-agent-account-sign-in
title: Know which account needs signing in
kind: statechart
status: proposed
parent: gateway
summary: Proposed for phase 1 of several accounts per agent. Readiness is asked
  per account, with that account's own environment, and the newest settled turn
  result is kept per agent and account. A refusal on Work never marks Personal
  signed out, signing in to Personal never clears Work, and a removed account's
  evidence is dropped. Replaces gateway-agent-sign-in-evidence when phase 1
  lands.
sources:
  - docs/design/agent-accounts.md
  - docs/state/tla/services/gateway/AgentAccountSignIn.tla
  - crates/nessa-gateway/src/agents/domain/value_objects/sign_in_evidence.rs
  - crates/nessa-gateway/src/agents/application/sign_in_evidence.rs
  - crates/nessa-gateway/src/agents/application/shared_readiness.rs
  - crates/nessa-gateway/src/agents/infrastructure/local.rs
sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
diagramLinks: {}
model:
  spec: tla/services/gateway/AgentAccountSignIn.tla
  config: tla/services/gateway/AgentAccountSignIn.cfg
  steps:
    Init: Two accounts of one agent, Personal signed in and Work not yet signed in,
      with no evidence kept.
    Settle: A turn on one account settles. It worked, or the agent refused it for
      sign-in, depending on whether that account's login still works.
    SettleSameMoment: Another turn on one account settles in the same millisecond as
      the last one, as two chats can.
    ObserveOne: The gateway reads one settled turn. A refusal also reads that
      account's sign-in version. Only a turn newer than the one kept for that
      account replaces it, and a turn for a removed account is ignored.
    Expire: One account's login stops working without changing, as an expired login
      that cannot be refreshed does.
    SignIn: The person signs one account in with the agent's own login, which writes
      a new version for that account only.
    Remove: The person removes one account, and its evidence is dropped.
work:
  - id: probe-per-account
    title: Ask readiness per account, with that account's environment
    anchor: { diagram: 0, node: none }
  - id: key-evidence-by-account
    title: Keep the newest settled turn per agent and account
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: worked,
            to: refused,
            label: a newer turn on this account was refused for sign-in
          }
      }
    dependsOn: [ probe-per-account ]
  - id: version-per-account
    title: Read the sign-in version from the account's own folder or key
    anchor:
      {
        diagram: 0,
        edge: { from: refused, to: worked, label: a newer turn on this account worked }
      }
    dependsOn: [ probe-per-account ]
  - id: drop-on-remove
    title: Drop a removed account's evidence and ignore late turn results for it
    anchor: { diagram: 0, node: removed }
    dependsOn: [ key-evidence-by-account ]
modelCheck:
  sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
  checker: tlc-1.7.4
  date: 2026-12-07T00:25:27.249Z
  config: tla/services/gateway/AgentAccountSignIn.cfg
  modelDigest: 0f390c3e2b6e4c0cb8fff77584f1999dd23d2b41731a317a2274835d39ad9582
  states: 1032
  held:
    - TypeOK
    - KeepsNewest
    - SameMomentWorkedWins
    - WorkedMeansReady
    - RefusedUnchangedMeansNeeds
    - SignInClears
    - NoEvidenceIsProbe
    - ProbeReadsOwnAccount
    - RemovedAccountIgnored
    - Witness
    - OtherAccountUnaffected
  broke: []
  unchecked: []
---
# Know which account needs signing in

Proposed for phase 1 of [several accounts per agent](../../../design/agent-accounts.md).
Setup and the account list say, for each account of an agent, whether it can
start a turn or needs signing in. This page owns that answer. When phase 1
lands it replaces [agent sign-in evidence](agent-sign-in-evidence.md), which
answers once per agent.

## Who owns what

| Fact | Owner | Keyed by |
| --- | --- | --- |
| Whether an account has a login | the agent probe, run with that account's environment | agent and account |
| The account's sign-in version | the agent probe, read from that account's folder or key | agent and account |
| The newest settled turn result | the gateway's sign-in evidence | agent and account |
| Which accounts exist | the account registry ([the plan](../../../design/agent-accounts.md#agent-account)) | agent and account |
| What setup shows | readiness, folding the probe and the evidence together | agent and account |

**Asking the probe.** Each account is asked with its own environment, never
the gateway's:

- Claude: `claude auth status` with `CLAUDE_CONFIG_DIR` set to the account's
  folder.
- Codex: `codex login status` with `CODEX_HOME` set to the account's folder.
- An API key account: the key exists in the Nessa keychain.

The `default` account keeps today's inherited environment, so it answers
exactly as setup does now.

**The sign-in version.** The version is opaque, as today: the credential
file's modified time and size, a vendor mark, or a digest of the key Nessa
stores. It is read from the account's own folder or key, so it changes only
when that account signs in again. Signing in runs the agent's own login with
the account's folder, which writes a new version for that account and for no
other.

**The evidence.** The conversation service reports every settled turn with the
agent and account its opening ran on, never the chat's current account, so a
switch cannot carry an old refusal to another account. The gateway keeps one
result per (agent, account). A refusal on Work changes only Work's entry, and
signing in to Personal moves only Personal's version, so Work's card stays
until Work signs in or a Work turn works.

**Removing an account.** When the registry removes an account, its evidence
is dropped with it. A turn result that arrives after that, because the report
was still on its way, is ignored. Account ids are never reused, so a later
account can never inherit it.

## States

One copy of this chart runs for each (agent, account).

| Evidence for an account | What is true | Readiness when the probe says signed in |
| --- | --- | --- |
| none | No turn on this account has settled since the gateway started. | ready |
| worked | The newest settled turn on this account ran. | ready |
| refused at version v | The newest settled turn on this account was refused for sign-in, and the account's version was v when that was seen. | needs sign-in while the version is still v, ready once it moves |
| removed | The account no longer exists. | not shown |

When the probe says the account has no login, readiness is needs sign-in
whatever the evidence says.

```mermaid card=lifecycle title="Sign-in evidence for one account"
stateDiagram-v2
  [*] --> none
  none --> worked: a newer turn on this account worked
  none --> refused: a newer turn on this account was refused for sign-in
  worked --> refused: a newer turn on this account was refused for sign-in
  refused --> worked: a newer turn on this account worked
  refused --> refused: a newer refusal, read at this account's version
  none --> removed: the account is removed
  worked --> removed: the account is removed
  refused --> removed: the account is removed
  removed --> removed: a late turn result for it is ignored
  class none start
  class worked done
  class refused refused
  class removed ended
```

## Rules

These are the rules of [agent sign-in evidence](agent-sign-in-evidence.md),
held for each account, plus three about accounts.

- **KeepsNewest**: an account's kept turn is its newest observed one, whatever
  order the reports arrived in.
- **SameMomentWorkedWins**: of an account's turns settled in the same
  millisecond, one that worked outranks a refusal.
- **WorkedMeansReady**: after a turn on an account ran, that account never
  says sign in.
- **RefusedUnchangedMeansNeeds**: after a sign-in refusal, that account says
  sign in until its version changes.
- **SignInClears**: once an account's version has changed since its refusal
  was seen, it goes back to its own probe's answer.
- **NoEvidenceIsProbe**: with no settled turn, an account shows its own
  probe's answer.
- **ProbeReadsOwnAccount**: an account with no login says sign in, even when
  another account of the same agent is signed in.
- **OtherAccountUnaffected**: a turn result, a sign-in, an expiry or a
  removal on one account never changes another account's readiness.
- **RemovedAccountIgnored**: a removed account keeps no evidence, even when a
  turn result for it arrives late.

As today, the version is read when a refusal is observed, not when the turn
ran, and nothing is kept across a gateway restart.

## The model

The model has two accounts of one agent. Personal starts signed in and its
login can expire; Work starts with no login and can be removed. So one account
can need signing in while the other is ready, and a removed account can still
have a turn result on its way. The model allows two settled turns on a shared
clock and one sign-in per account. Every step acts on one account and notes if
any other account's readiness moved, which is how `OtherAccountUnaffected` is
checked. It leaves out the `default`
account, a version that cannot be read, and how a turn is refused before
launch when an account is signed out, which
[the plan](../../../design/agent-accounts.md#a-chats-account) gives to the
conversation. Negative controls are in
`scripts/state-docs/probes/agent-account-sign-in.mjs`.
