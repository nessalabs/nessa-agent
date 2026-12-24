---
id: gateway-agent-account-sign-in
title: Know which account needs signing in
kind: statechart
status: proposed
parent: gateway
summary: Proposed for phase 1 of several accounts per agent. Readiness is asked
  per account, through an admitted status check with that account's own
  environment, and the newest settled turn result is kept per agent and account.
  The sign-in version is the account's own credential stamp, so signing the same
  account in again always clears its card. Other writes can move the stamp too;
  then the card clears early and comes back on the next refused turn. A folder
  account never reads Nessa's stored credential, and an API key account reads
  only its own item. A refusal on one account never changes another, and a
  removed account's evidence is dropped. Replaces gateway-agent-sign-in-evidence
  when phase 1 lands.
sources:
  - docs/design/agent-accounts.md
  - docs/state/tla/services/gateway/AgentAccountSignIn.tla
  - crates/nessa-gateway-machines/src/agents/domain/value_objects/sign_in_evidence.rs
  - crates/nessa-gateway-machines/src/agents/application/sign_in_evidence.rs
  - crates/nessa-gateway-machines/src/agents/application/readiness_cache.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/local.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/claude.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/credentialed_claude.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/agent_credentials.rs
sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
diagramLinks: {}
model:
  spec: tla/services/gateway/AgentAccountSignIn.tla
  config: tla/services/gateway/AgentAccountSignIn.cfg
  steps:
    Init: Personal is a signed-in default account, Work a folder account with no
      login, Key an API key account whose key works; Nessa holds a stored
      credential for the agent and no evidence is kept.
    Settle: A turn on one account settles. It worked, or the agent refused it for
      sign-in, depending on whether the login or key that account launched with
      is still accepted.
    SettleSameMoment: Another turn on Personal settles in the same millisecond as
      the last one, as two chats can.
    ObserveOne: The gateway reads one settled turn. A refusal also reads that
      account's credential stamp. Only a turn newer than the one kept for that
      account replaces it, and a turn for a removed account is ignored.
    Revoke: One account's login or key stops being accepted without the account
      signing in again, as a revoked login, a lapsed plan or a deleted key does.
      The status check still says it is signed in.
    Refresh: While Personal's login still works, the agent renews its short-lived
      token. Its status answer shows a new expiry, and the write may move the
      account's credential stamp.
    OtherWrite: While Personal's login is revoked, something else writes to the same
      credential store, such as an MCP sign-in, and moves its stamp. The login
      is still refused.
    SignIn: The person signs one account in again, or stores a new key for Key,
      which moves that account's own stamp even when no credentials file is
      written.
    Remove: The person removes Work or Key. Its evidence is dropped, and the
      registry refuses its status checks from then on.
work:
  - id: probe-per-account
    title: Ask readiness per account, as an admitted status process with that
      account's environment, in the existing probe slot
    anchor: { diagram: 0, node: none }
  - id: stored-credential-per-account
    title: Read Nessa's stored credential per account, none for a folder account and
      only its own item for an API key account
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
    title: Take the version from the account's own credential stamp, or for an API
      key account its own keychain item stamp, not from the status answer
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: refused,
            to: refused,
            label: "the stamp moves without a sign-in: the card clears until the next
              refusal"
          }
      }
    dependsOn: [ probe-per-account ]
  - id: drop-on-remove
    title: Drop a removed account's evidence, ignore late turn results for it, and
      refuse its status checks
    anchor: { diagram: 0, node: removed }
    dependsOn: [ key-evidence-by-account ]
modelCheck:
  sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
  checker: tlc-1.7.4
  date: 2026-12-07T04:59:54.641Z
  config: tla/services/gateway/AgentAccountSignIn.cfg
  modelDigest: cdb845c4df56484bfea0c3b5057a6033e55f824e5dd0a8ccbbe08ad4c8204217
  states: 1817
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
    - KeyUsesOwnItem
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
| Whether a status check may run for an account | the account registry's admission, purpose `status` ([the plan](../../../design/agent-accounts.md#admission-leases-and-processes)); the model uses the account view's `Admissible` block it shares word for word with the registry and chat models | agent and account |
| Whether an account has a login, and when it expires | the agent's status check, run with that account's environment | agent and account |
| The account's sign-in version | the account's own credential stamp; for an API key account, its own keychain item's stamp | agent and account |
| Which stored credential an account reads | Nessa's credential source, read per account | agent and account |
| The newest settled turn result | the gateway's sign-in evidence | agent and account |
| Which accounts exist | the account registry ([the plan](../../../design/agent-accounts.md#agent-account)) | agent and account |
| What setup shows | readiness, folding the status answer and the evidence together | agent and account |

**Asking the agent.** A status check is a process like any other that touches
an account: it is admitted through the registry with purpose `status`, which
takes a lease and writes a process record before it starts. The registry
refuses it for an account that is being removed or is gone, so a removed
account never gets a status answer. A status check does not need the account
to be signed in, since finding that out is its job. Each account is asked with
its own environment, never the gateway's:

- Claude: `claude auth status` with `CLAUDE_CONFIG_DIR` set to the account's
  folder. It gives only yes or no and `loginExpiresAtMs`. Phase 1 first checks
  that the CLI the harness ships has it.
- Codex: `codex login status` with `CODEX_HOME` set to the account's folder.
- An API key account: its own key exists in the Nessa keychain.

The `default` account keeps today's inherited environment, so it answers
exactly as setup does now. Status checks of several accounts share the
existing single probe slot and its 5 second deadline; there is no separate
limit.

**The sign-in version.** The version is the account's own credential stamp,
read where that agent keeps the login. For a Claude folder account it is the
modified time of `.credentials.json` in the folder, or on macOS the modified
date of the Keychain item keyed to that folder, the way `keychain_version`
reads it today. For a Codex folder account it is the modified time of
`auth.json` in that `CODEX_HOME`, or the modified date of the `Codex Auth`
keyring item named by the folder's store key, whichever the store mode uses
(the newer of the two in auto mode). An `apiKey` account uses the stamp of its
own keychain item and reads no other, and `default` keeps today's
`sign_in_version`. Signing in runs the agent's own login with the account's
folder, and storing a new key writes the key account's item; either moves that
account's stamp and no other.

The stamp is not specific to signing in. A revoked login cannot refresh, so
its stamp does not move until someone signs in. But other writes can move it:
a successful refresh while the login still works, or an MCP sign-in stored in
the same place while the login is revoked. Then the card clears early, and the
next turn on that account is refused again and brings it back. It never stays
up after a real sign-in.

The status answer is never the version. A digest of it moves on every token
refresh, and it does not move when the same account signs in again with no
credentials file, so the card would never clear.

**Nessa's stored credentials.** Today `CredentialedClaudeProvider` injects
Nessa's stored key or token at every open, read by agent, and the probe counts
it as a sign-in. Keyed by agent, the default account's credential would reach
every Work open and outrank Work's own login, and Work would look signed in
with no login of its own. So it is read per account: `default` reads today's
items, `apiKey` reads only its own item, and a `folder` account reads none.

**The evidence.** The conversation service reports every settled turn with the
agent and account its opening ran on, never the chat's current account, so a
switch cannot carry an old refusal to another account. The gateway keeps one
result per (agent, account). A refusal on Work changes only Work's entry, and
signing in to Personal moves only Personal's stamp, so Work's card stays
until Work's stamp moves or a Work turn works.

**Removing an account.** When the registry removes an account, its evidence
is dropped with it and its status checks are refused. A turn result that
arrives after that, because the report was still on its way, is ignored.
Account ids are never reused, so a later account can never inherit it.

## States

One copy of this chart runs for each (agent, account).

| Evidence for an account | What is true | Readiness when the status check says signed in |
| --- | --- | --- |
| none | No turn on this account has settled since the gateway started. | ready |
| worked | The newest settled turn on this account ran. | ready |
| refused at stamp v | The newest settled turn on this account was refused for sign-in, and the account's credential stamp was v when that was seen. | needs sign-in while the stamp is still v; ready once it moves, for whatever reason |
| removed | The account no longer exists, and no status check runs for it. | not shown |

When the status check says the account has no login or key, readiness is
needs sign-in whatever the evidence says.

```mermaid card=lifecycle title="Sign-in evidence for one account"
stateDiagram-v2
  [*] --> none
  none --> worked: a newer turn on this account worked
  none --> refused: a newer turn on this account was refused for sign-in
  worked --> refused: a newer turn on this account was refused for sign-in
  refused --> worked: a newer turn on this account worked
  refused --> refused: a newer refusal, read at this account's stamp
  refused --> refused: the stamp moves without a sign-in: the card clears until the next refusal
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
held for each account, plus five about accounts.

- **KeepsNewest**: an account's kept turn is its newest observed one, whatever
  order the reports arrived in.
- **SameMomentWorkedWins**: of an account's turns settled in the same
  millisecond, one that worked outranks a refusal.
- **WorkedMeansReady**: after a turn on an account ran, that account never
  says sign in.
- **RefusedUnchangedMeansNeeds**: an account whose newest turn was refused
  says sign in for as long as its stamp is where it was when that turn ran. It
  does not claim more: once the stamp moves for any reason the card may clear,
  and the next refused turn brings it back under this same rule.
- **SignInClears**: once an account has signed in again since its refusal was
  seen, it goes back to its own status answer, even when no credentials file
  was written. For an API key account, storing a new key is the sign-in.
- **NoEvidenceIsProbe**: with no settled turn, an account shows its own
  status answer.
- **ProbeReadsOwnAccount**: an account with no login or key of its own says
  sign in, even when another account of the same agent is signed in.
- **FolderUsesOwnLogin**: a folder account's readiness, and the login its
  turns launch with, never depend on Nessa's stored credential.
- **KeyUsesOwnItem**: an API key account reads only its own keychain item, and
  its readiness and the key its turns launch with never depend on Nessa's
  stored credential for the agent.
- **OtherAccountUnaffected**: a turn result, a sign-in, a revoke, a refresh,
  another write or a removal on one account never changes another account's
  readiness.
- **RemovedAccountIgnored**: a removed account keeps no evidence, even when a
  turn result for it arrives late.

As today, the stamp is read when a refusal is observed, not when the turn
ran, and nothing is kept across a gateway restart.

## The model

The model has three accounts of one agent. Personal is the `default` account:
it starts signed in, reads Nessa's stored credential as part of its login, its
login can be revoked, its token can be refreshed while the login works, and
another write such as an MCP sign-in can move its stamp while the login is
revoked. Work is a `folder` account: it starts with no login, can sign in, and
can be removed. Key is an `apiKey` account: its key starts working, can be
revoked, can be replaced, which is its sign-in, and the account can be
removed. Its version is the stamp of its own keychain item. Nessa holds a
stored credential throughout, so the model can check that Work never reads it
and Key reads only its own item. Readiness and launch read the credential
through one definition, so the control that keys it by agent changes both.

A status check runs only for an account the registry admits, which the model
reduces to "the account is present": a removed account has no status answer
and shows as gone. Removal is one step, so the model has no separate
"removing" state.

The model allows two settled turns on a shared clock, one stamp move per
account and two login events in a run: a revoke, refresh, other write,
sign-in or removal. Every window the rules and witnesses need fits in two such
events, for example a revoke and then an MCP sign-in, or a refresh and then a
revoke. Three accounts do not fit the checker's state limit without that
bound. A refresh that leaves the stamp where it was changes nothing the
gateway reads, so the model's refresh always moves it; the digest control
still sees the status answer change. Every step acts on one account and notes
if any other account's readiness moved, which is how `OtherAccountUnaffected`
is checked. The rules about refreshes and sign-ins read the account's stamp
itself, never the version readiness compares, so a control that changes where
the version comes from cannot hide its own break. `SignInClears` reads which
write last moved the stamp, so it holds only for a real sign-in and makes no
claim about the early clear.

It leaves out a version that cannot be read, how a turn is refused before
launch when an account is signed out, which
[the plan](../../../design/agent-accounts.md#a-chats-account) gives to the
conversation, and the probe slot, which the status checks share as today.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Settle`: a Personal turn is refused while Key is ready | `KeyByAccount` | Keep sign-in evidence per agent, not per account | `OtherAccountUnaffected` |
| `SignIn`: Work signs in while Personal's refusal stands | `VersionByAccount` | Let signing in to one account move every account's version | `OtherAccountUnaffected` |
| `SignIn`: the same account signs in again and no credentials file is written | `VersionFromStamp` | Take the version from a digest of the agent's status answer | `SignInClears` |
| `Refresh`: Personal's refresh moves the agent's stored item while Key's refusal stands | `KeyVersionOwnItem` | Take an API key account's version from the agent's stored item | `OtherAccountUnaffected` |
| `SignIn`: Key's refused key is replaced | `KeyVersionOwnItem` | Take an API key account's version from the agent's stored item | `SignInClears` |
| `Settle`: a Work turn opens while Nessa holds a stored credential for the agent | `StoredByAccount` | Read Nessa's stored credential by agent for every account | `FolderUsesOwnLogin` |
| `Settle`: a Key turn opens while Nessa holds a stored credential for the agent | `StoredByAccount` | Read Nessa's stored credential by agent for every account | `KeyUsesOwnItem` |
| `SignIn`: Personal is signed in while Work has no login | `ProbeByAccount` | Ask readiness with one account's environment for every account | `ProbeReadsOwnAccount` |
| `SettleSameMoment`: a worked turn and a refusal settle in the same millisecond | `WorkedWinsTie` | Let whichever same-moment report arrives first stand | `SameMomentWorkedWins` |
| `ObserveOne`: an older turn's report arrives after a newer one | `NewerOnly` | Let an older turn's report replace a newer one | `KeepsNewest` |
| `Remove`: Work is removed while it has evidence | `DropOnRemove` | Keep a removed account's evidence | `RemovedAccountIgnored` |
| `ObserveOne`: a Work turn result arrives after Work was removed | `IgnoreRemoved` | Take a turn result that arrives after its account was removed | `RemovedAccountIgnored` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/agent-account-sign-in.mjs` edits the
spec in memory. Two weakened models reach more states than the checker
allows, so those two controls also stop exploring after the first login event.
Each still reaches its window: the stored credential control breaks in the
first state, and the per-agent control needs only one revoke. Some controls
also break rules that follow from the one they target.

| Probe | Expected to break |
| --- | --- |
| Keep sign-in evidence per agent, not per account | `OtherAccountUnaffected` |
| Let signing in to one account move every account's version | `OtherAccountUnaffected` |
| Take the version from a digest of the agent's status answer | `SignInClears` |
| Take an API key account's version from the agent's stored item | `SignInClears`, `OtherAccountUnaffected` |
| Ask readiness with one account's environment for every account | `ProbeReadsOwnAccount` |
| Read Nessa's stored credential by agent for every account | `FolderUsesOwnLogin`, `KeyUsesOwnItem` |
| Keep a removed account's evidence | `RemovedAccountIgnored` |
| Take a turn result that arrives after its account was removed | `RemovedAccountIgnored` |
| Let whichever same-moment report arrives first stand | `SameMomentWorkedWins` |
| Let an older turn's report replace a newer one | `KeepsNewest` |
| Keep saying sign in after the account signed in again | `SignInClears` |
| Ignore sign-in refusals | `RefusedUnchangedMeansNeeds` |
| Witness: one account needs signing in while the other is ready | `Witness` |
| Witness: a refresh that moved the stamp leaves a later refusal standing | `Witness` |
| Witness: an MCP sign-in clears the card early while the login is still revoked | `Witness` |
| Witness: the card comes back on the next refused turn after an MCP sign-in | `Witness` |
| Witness: signing the same account in again clears its card | `Witness` |
| Witness: replacing a refused API key clears its card | `Witness` |
| Witness: a turn result arrives after its account was removed | `Witness` |
