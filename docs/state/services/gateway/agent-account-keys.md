---
id: gateway-agent-account-keys
title: "An account's API key is the one last answered, and leaves with the account"
kind: statechart
status: proposed
parent: gateway
summary: "agentAccount.setKey keeps a Claude API key account's key in the Nessa
  keychain item and records the change on the account row. The registry is the
  only writer of that key. A key change and a removal of the same account take
  the registry's one change lock, a key change is refused once the account is
  being removed, and each change writes the key before it records its request,
  so an answered change is the key in use and no key outlives its account."
sources:
  - docs/design/agent-accounts.md
  - crates/nessa-gateway-machines/src/agents/application/accounts.rs
  - crates/nessa-gateway-machines/src/agents/application/accounts/keys.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/accounts/keys.rs
  - crates/nessa-gateway-machines/src/agent_accounts/mod.rs
sourceRevision: "e38a864af7bafd94689440e854a0f1c926b5e0e4"
diagramLinks: {}
model:
  spec: tla/services/gateway/AgentAccountKeys.tla
  config: tla/services/gateway/AgentAccountKeys.cfg
  steps:
    Begin: "The person's key change reads the account revision (agentAccount.list)."
    Replay: "A retry of a request already recorded answers its first result."
    Refuse: "The account is being removed: account_removing."
    Stale: "The revision moved since the change read it: revision_conflict."
    Go: "The change takes the registry's change lock at the revision it read, on an
      active account."
    Write: "The change writes the key into the account's keychain item."
    Commit: "The change records its request, the key flag and the next revision, or
      puts back the key it found if the revision moved. When that write fails, it
      answers unavailable."
    Fail: "The commit fails, so the change puts back the key it found (or, if that
      write fails too, leaves it) and answers unavailable."
    Reply: "The answer reaches the person and the lock is released."
    Mark: "A removal marks the row removing under the lock; the revision moves."
    ClearKey: "The removal deletes the account's keychain item under the lock."
    DeleteRow: "The removal deletes the row under the lock."
    LaunchRead: "A chat's agent starts on the account and reads its key, waiting on
      the change lock for a change in flight."
    Crash: "The gateway dies; changes in flight are lost with the lock, and a
      removing row carries on after the restart."
modelCheck:
  sourceRevision: "e38a864af7bafd94689440e854a0f1c926b5e0e4"
  checker: tlc-1.7.4
  date: 2026-12-07T23:41:12.969Z
  config: tla/services/gateway/AgentAccountKeys.cfg
  modelDigest: d9605ebd0d95baa73505fa85b31a75f4d6f3b720feeaa644877a39ab8f0f25d7
  states: 1265
  held:
    - TypeOK
    - KeyIsLastAnswer
    - FlagMeansKey
    - RunsOnAnsweredKey
    - NoKeyWithoutRow
    - Witness
  broke: []
  unchecked: []
---
# An account's API key is the one last answered, and leaves with the account

A Claude `apiKey` account is launched with its own key, read at each start
from a Nessa keychain item named for the account, beside the agent's own
stored key item. The account row only says whether a key is set. A change
writes both, and the two writes are not one transaction. A removal deletes
the item and then the row.

```mermaid
stateDiagram-v2
    [*] --> Begun: Begin (read revision)
    Begun --> Done: Replay (request recorded) / Refuse (removing) / Stale (revision moved)
    Begun --> Locked: Go (change lock, account active)
    Locked --> Wrote: Write (keychain item written)
    Wrote --> Committed: Commit (request + flag at revision + 1)
    Wrote --> Done: Commit finds the revision moved (key put back)
    Wrote --> Done: Fail (key put back)
    Committed --> Done: Reply
    Begun --> [*]: Crash
    Locked --> [*]: Crash
    Wrote --> [*]: Crash
```

## Rules

- `KeyIsLastAnswer`: while the account is active, once a change is answered
  `applied` and no later change is writing, the keychain item holds that change's key.
- `FlagMeansKey`: while the account is active and no change is in flight, the
  row says a key is set exactly when the keychain holds one.
- `RunsOnAnsweredKey`: a key a launch reads is one a committed change wrote:
  never a key written by a change that is then refused and put back.
- `NoKeyWithoutRow`: once the account's row is gone, its keychain item is gone.

The first two hold except after a crash between `Write` and `Commit` (the
`leftover` state): the keychain then holds a key nobody was answered for, used
from the next start, until the person's retry or the next change completes.
Nothing was answered for it, so nobody was told something false.
`NoKeyWithoutRow` has no such exception: a removal deletes the entry whatever
it holds, and a removal a crash stopped carries on after the restart. `Fail`
and `Crash` share the one-fault scope.

## Scenario

Two key changes with different keys on one active account, each starting from
the revision it read, and one removal of that account, with at most one crash
and three revisions. One launch reads the key, before any crash: the change
lock lives in one process, and what a crash leaves is the `leftover` case.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Go`: a key change and a removal of one account interleave | `Locking` | Run a key change and a removal of one account at once | `NoKeyWithoutRow` |
| `Go`: a key change starts after the removal marked the row | `ActiveOnly` | Set a key without looking whether the account is being removed | `NoKeyWithoutRow` |
| `Crash`: the gateway dies between the request record and the key write | `SecretFirst` | Record the request and the flag before writing the key | `FlagMeansKey` |
| `Fail`: the store refuses the commit after the key was written | `Restore` | Leave the written key when the commit fails | `FlagMeansKey` |
| `LaunchRead`: a chat starts between a change's key write and its commit | `ReadLocked` | Read the key at a launch without waiting for a change in flight | `RunsOnAnsweredKey` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/agent-account-keys.mjs` edits the
spec in memory.

| Probe | Expected to break |
| --- | --- |
| Run a key change and a removal of one account at once | `NoKeyWithoutRow` |
| Set a key without looking whether the account is being removed | `NoKeyWithoutRow` |
| Record the request and the flag before writing the key | `FlagMeansKey` |
| Leave the written key when the commit fails | `FlagMeansKey` |
| Read the key at a launch without waiting for a change in flight | `RunsOnAnsweredKey` |
| Witness: a launch reads an answered key | `Witness` |
| Witness: a key is answered, then the account is removed | `Witness` |
| Witness: a key change on an account being removed is refused | `Witness` |
| Witness: a removal a crash stopped finishes after the restart | `Witness` |
