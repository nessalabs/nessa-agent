---
id: gateway-agent-account-sign-in
title: Know which account needs signing in
kind: statechart
status: proposed
parent: gateway
summary: Proposed for phase 1 of several accounts per agent. Readiness is asked
  per account, with that account's own environment, and the newest settled turn
  result is kept per agent and account. The sign-in version is the account's own
  credential stamp, so a token refresh never clears a refusal and signing the
  same account in again always does. A folder account never reads Nessa's stored
  credential. A refusal on Work never marks Personal signed out, signing in to
  Personal never clears Work, and a removed account's evidence is dropped.
  Replaces gateway-agent-sign-in-evidence when phase 1 lands.
sources:
  - docs/design/agent-accounts.md
  - docs/state/tla/services/gateway/AgentAccountSignIn.tla
  - crates/nessa-gateway/src/agents/domain/value_objects/sign_in_evidence.rs
  - crates/nessa-gateway/src/agents/application/sign_in_evidence.rs
  - crates/nessa-gateway/src/agents/application/shared_readiness.rs
  - crates/nessa-gateway/src/agents/infrastructure/local.rs
  - crates/nessa-gateway/src/agents/infrastructure/claude.rs
  - crates/nessa-gateway/src/agents/infrastructure/credentialed_claude.rs
  - crates/nessa-gateway/src/agents/infrastructure/agent_credentials.rs
sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
diagramLinks: {}
model:
  spec: tla/services/gateway/AgentAccountSignIn.tla
  config: tla/services/gateway/AgentAccountSignIn.cfg
  steps:
    Init: Two accounts of one agent. Personal is the default account and is signed
      in; Work is a folder account not yet signed in. Nessa holds a stored
      credential for the agent. No evidence is kept.
    Settle: A turn on one account settles. It worked, or the agent refused it for
      sign-in, depending on whether the login that account launched with is
      still accepted.
    SettleSameMoment: Another turn on Personal settles in the same millisecond as
      the last one, as two chats can.
    ObserveOne: The gateway reads one settled turn. A refusal also reads that
      account's credential stamp. Only a turn newer than the one kept for that
      account replaces it, and a turn for a removed account is ignored.
    Revoke: Personal's login stops being accepted without the account signing in
      again, as a revoked login or a lapsed plan does. The agent still says it
      is signed in.
    Refresh: The agent renews Personal's short-lived token. Its status answer shows
      a new expiry, but the account's credential stamp does not move and the
      login is still refused.
    SignIn: The person signs one account in with the agent's own login, which moves
      that account's credential stamp, even when the same account signs in again
      and no credentials file is written.
    Remove: The person removes Work, and its evidence is dropped.
work:
  - id: probe-per-account
    title: Ask readiness per account, with that account's environment, in the
      existing probe slot
    anchor: { diagram: 0, node: none }
  - id: stored-credential-per-account
    title: Read Nessa's stored credential per account, and none for a folder account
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
  - id: version-from-stamp
    title: Take the version from the account's own credential stamp, not from the
      status answer
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: refused,
            to: refused,
            label: "a token refresh, which leaves the stamp and the card alone"
          }
      }
    dependsOn: [ probe-per-account ]
  - id: drop-on-remove
    title: Drop a removed account's evidence and ignore late turn results for it
    anchor: { diagram: 0, node: removed }
    dependsOn: [ key-evidence-by-account ]
modelCheck:
  sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
  checker: tlc-1.7.4
  date: 2026-12-07T00:43:52.793Z
  config: tla/services/gateway/AgentAccountSignIn.cfg
  modelDigest: dd480a4dd9c1f80518c38d8b554744f920385e3ec3e66d3d75406c464af2c0e7
  states: 1940
  held:
    - TypeOK
    - KeepsNewest
    - SameMomentWorkedWins
    - WorkedMeansReady
    - RefusedUnchangedMeansNeeds
    - SignInClears
    - NoEvidenceIsProbe
    - ProbeReadsOwnAccount
    - FolderUsesOwnLogin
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
| Whether an account has a login, and when it expires | the agent probe, run with that account's environment | agent and account |
| The account's sign-in version | the account's own credential stamp | agent and account |
| Which stored credential an account reads | Nessa's credential source, read per account | agent and account |
| The newest settled turn result | the gateway's sign-in evidence | agent and account |
| Which accounts exist | the account registry ([the plan](../../../design/agent-accounts.md#agent-account)) | agent and account |
| What setup shows | readiness, folding the probe and the evidence together | agent and account |

**Asking the probe.** Each account is asked with its own environment, never
the gateway's:

- Claude: `claude auth status` with `CLAUDE_CONFIG_DIR` set to the account's
  folder. It gives only yes or no and `loginExpiresAt`. Phase 1 first checks
  that the CLI the harness ships has it.
- Codex: `codex login status` with `CODEX_HOME` set to the account's folder.
- An API key account: the key exists in the Nessa keychain.

The `default` account keeps today's inherited environment, so it answers
exactly as setup does now. Status checks of several accounts share the
existing single probe slot and its 5 second deadline; there is no separate
limit.

**The sign-in version.** The version is the account's own credential stamp:
the modified time of `.credentials.json` in the account's folder, or on macOS
the modified date of the Keychain item keyed to that folder, the way
`keychain_version` reads it today. An `apiKey` account uses its own keychain
item, and `default` keeps today's `sign_in_version`. Signing in runs the
agent's own login with the account's folder, which moves that account's stamp
and no other.

The status answer is never the version. A digest of it moves on every token
refresh, which would clear a refusal the account still has, and it does not
move when the same account signs in again with no credentials file, so the
card would never clear.

**Nessa's stored credential.** Today `CredentialedClaudeProvider` injects
Nessa's stored key or token at every open, read by agent, and the probe counts
it as a sign-in. Keyed by agent, the default account's credential would reach
every Work open and outrank Work's own login, and Work would look signed in
with no login of its own. So it is read per account: `default` reads today's
items, `apiKey` reads its own item, and a `folder` account reads none.

**The evidence.** The conversation service reports every settled turn with the
agent and account its opening ran on, never the chat's current account, so a
switch cannot carry an old refusal to another account. The gateway keeps one
result per (agent, account). A refusal on Work changes only Work's entry, and
signing in to Personal moves only Personal's stamp, so Work's card stays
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
| refused at stamp v | The newest settled turn on this account was refused for sign-in, and the account's credential stamp was v when that was seen. | needs sign-in while the stamp is still v, even after a token refresh; ready once it moves |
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
  refused --> refused: a newer refusal, read at this account's stamp
  refused --> refused: a token refresh, which leaves the stamp and the card alone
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
held for each account, plus four about accounts.

- **KeepsNewest**: an account's kept turn is its newest observed one, whatever
  order the reports arrived in.
- **SameMomentWorkedWins**: of an account's turns settled in the same
  millisecond, one that worked outranks a refusal.
- **WorkedMeansReady**: after a turn on an account ran, that account never
  says sign in.
- **RefusedUnchangedMeansNeeds**: after a sign-in refusal, that account says
  sign in until it signs in again. A token refresh is not a sign-in.
- **SignInClears**: once an account has signed in again since its refusal was
  seen, it goes back to its own probe's answer, even when no credentials file
  was written.
- **NoEvidenceIsProbe**: with no settled turn, an account shows its own
  probe's answer.
- **ProbeReadsOwnAccount**: an account with no login and no key of its own
  says sign in, even when another account of the same agent is signed in.
- **FolderUsesOwnLogin**: a folder account's readiness, and the login its
  turns launch with, never depend on Nessa's stored credential.
- **OtherAccountUnaffected**: a turn result, a sign-in, a revoke, a refresh
  or a removal on one account never changes another account's readiness.
- **RemovedAccountIgnored**: a removed account keeps no evidence, even when a
  turn result for it arrives late.

As today, the stamp is read when a refusal is observed, not when the turn
ran, and nothing is kept across a gateway restart.

## The model

The model has two accounts of one agent. Personal is the `default` account:
it starts signed in, reads Nessa's stored credential as part of its login,
and its login can be revoked and its token refreshed. Work is a `folder`
account: it starts with no login, can sign in, and can be removed. Nessa holds
a stored credential throughout, so the model can check that Work never reads
it. An `apiKey` account reads only its own item; the model spells that out but
has no such account. Readiness and launch read the credential through one
definition, so the control that keys it by agent changes both.

The model allows two settled turns on a shared clock, one sign-in per account
and one refresh. A refresh is taken only while Personal's login is refused,
the window where it could wrongly clear a refusal. Under the stamp design a
refresh changes nothing the gateway reads, so leaving out other refreshes
keeps the state count down and hides nothing. Every step acts on one account and notes if
any other account's readiness moved, which is how `OtherAccountUnaffected` is
checked. The rules about refreshes and sign-ins read the account's stamp
itself, never the version readiness compares, so a control that changes
where the version comes from cannot hide its own break. It
leaves out a version that cannot be read, how a turn is refused before launch
when an account is signed out, which
[the plan](../../../design/agent-accounts.md#a-chats-account) gives to the
conversation, and the probe slot, which the status checks share as today.

It assumes, as the plan's review does, that a token refresh does not move the
credential stamp. Phase 1 must confirm the agent does not rewrite
`.credentials.json` or its Keychain item on a refresh; if it does, a refresh
would clear a standing refusal and the stamp needs another source.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Settle`: a Work turn is refused while Personal's last turn worked | `KeyByAccount` | Keep sign-in evidence per agent, not per account | `OtherAccountUnaffected` |
| `SignIn`: Work signs in while Personal's refusal stands | `VersionByAccount` | Let signing in to one account move every account's version | `OtherAccountUnaffected` |
| `Refresh`: the agent renews a refused account's token | `VersionFromStamp` | Take the version from a digest of the agent's status answer | `RefusedUnchangedMeansNeeds` |
| `SignIn`: the same account signs in again and no credentials file is written | `VersionFromStamp` | Take the version from a digest of the agent's status answer | `SignInClears` |
| `Settle`: a Work turn opens while Nessa holds a stored credential for the agent | `StoredByAccount` | Read Nessa's stored credential by agent for every account | `FolderUsesOwnLogin` |
| `SignIn`: Personal is signed in while Work has no login | `ProbeByAccount` | Ask readiness with one account's environment for every account | `ProbeReadsOwnAccount` |
| `SettleSameMoment`: a worked turn and a refusal settle in the same millisecond | `WorkedWinsTie` | Let whichever same-moment report arrives first stand | `SameMomentWorkedWins` |
| `ObserveOne`: an older turn's report arrives after a newer one | `NewerOnly` | Let an older turn's report replace a newer one | `KeepsNewest` |
| `Remove`: Work is removed while it has evidence | `DropOnRemove` | Keep a removed account's evidence | `RemovedAccountIgnored` |
| `ObserveOne`: a Work turn result arrives after Work was removed | `IgnoreRemoved` | Take a turn result that arrives after its account was removed | `RemovedAccountIgnored` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/agent-account-sign-in.mjs` edits the
spec in memory. A weakened model reaches more states, so the controls that
turn off a defence also stop exploring after a token refresh, which keeps the
run under the checker's state limit. Each still reaches its window: the
refresh control's break is the refresh step itself, and the others need no
refresh. Some controls also break rules that follow from the one they target.

| Probe | Expected to break |
| --- | --- |
| Keep sign-in evidence per agent, not per account | `OtherAccountUnaffected` |
| Let signing in to one account move every account's version | `OtherAccountUnaffected` |
| Take the version from a digest of the agent's status answer | `RefusedUnchangedMeansNeeds`, `SignInClears` |
| Ask readiness with one account's environment for every account | `ProbeReadsOwnAccount` |
| Read Nessa's stored credential by agent for every account | `FolderUsesOwnLogin` |
| Keep a removed account's evidence | `RemovedAccountIgnored` |
| Take a turn result that arrives after its account was removed | `RemovedAccountIgnored` |
| Let whichever same-moment report arrives first stand | `SameMomentWorkedWins` |
| Let an older turn's report replace a newer one | `KeepsNewest` |
| Keep saying sign in after the account signed in again | `SignInClears` |
| Ignore sign-in refusals | `RefusedUnchangedMeansNeeds` |
| Witness: one account needs signing in while the other is ready | `Witness` |
| Witness: a token refresh leaves a standing refusal in place | `Witness` |
| Witness: signing the same account in again clears its card | `Witness` |
| Witness: a turn result arrives after its account was removed | `Witness` |
