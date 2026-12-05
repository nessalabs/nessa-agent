---
id: gateway-model-account-keys
title: "A model key change is in force once it is answered"
kind: statechart
status: proposed
parent: gateway
summary: "modelAccount.setKey and clearKey change two stores, the key file the
  egress reads and the account flags the leader reads at turn admission. One
  change of an organization runs at a time, and each writes or deletes the key
  before it records its request, so an answered change is the key in use and a
  retry never answers for a key that was not written."
sources:
  - crates/nessa-conversation/src/application/model_accounts.rs
  - crates/nessa-conversation/src/infrastructure/model_accounts.rs
  - crates/nessa-gateway/src/product/model_accounts.rs
  - crates/nessa-model-egress/src/infrastructure/keys_file.rs
  - docs/design/logical-gateway/enterprise-contracts.md
diagramLinks: {}
model:
  spec: tla/services/gateway/ModelAccountKeys.tla
  config: tla/services/gateway/ModelAccountKeys.cfg
  steps:
    Begin: "An admin's change reads the account revision (modelAccount.get); a set
      probes the provider with the key."
    Replay: "A retry of a request already recorded answers its first result."
    Stale: "The revision moved since the change read it: revision_conflict."
    Go: "The change takes the organization's key lock at the revision it read."
    Write: "The change writes the key (set) or deletes it (clear)."
    Commit: "The change records its request and the account flag at the next
      revision, checking the revision in the same transaction."
    Reply: "The answer reaches the admin and the lock is released."
    Crash: "The leader dies; every change in flight is lost and its lock with it."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-05T21:00:05.596Z
  config: tla/services/gateway/ModelAccountKeys.cfg
  modelDigest: 38677f389c690b78c157c548815d25b82579ca28615f8aa6fbe0359cb97ff843
  states: 1114
  held:
    - TypeOK
    - KeyIsLastAnswer
    - FlagMeansKey
    - Witness
  broke: []
  unchecked: []
---
# A model key change is in force once it is answered

A team or the organization pays for its chats' model requests with its own
provider key. The leader keeps which providers each group has a key for in
the `model_accounts` table (read at turn admission to fix the payer), and the
key itself in the key store the egress reads (until P2-3's `SecretStore`, the
private file `<namespace>/egress/model-keys.json`). A change writes both, and
the two writes are not one transaction.

```mermaid
stateDiagram-v2
    [*] --> Begun: Begin (read revision, probe the key)
    Begun --> Done: Replay (request recorded) / Stale (revision moved)
    Begun --> Locked: Go (organization key lock)
    Locked --> Wrote: Write (key written or deleted)
    Wrote --> Committed: Commit (request + flag at revision + 1)
    Wrote --> Done: Commit finds the revision moved
    Committed --> Done: Reply
    Begun --> [*]: Crash
    Locked --> [*]: Crash
    Wrote --> [*]: Crash
```

## Rules

- `KeyIsLastAnswer`: once a change is answered `applied` and no later change
  is writing, the key store holds what that change asked for: the set key, or
  no key after a clear.
- `FlagMeansKey`: when no change is in flight, a group's flag says it has a
  key exactly when the key store holds one.

Both rules hold except after a crash between `Write` and `Commit` (the
`leftover` state): the key store then holds a change nobody was answered for
(a set key is used from the next request, a cleared key is gone), until the
admin's retry or the next change completes. Nothing was answered for it, so
no admin was told something false.

## Scenario

Two sets with different keys and one clear of the same group's provider, each
starting from the revision it read, with at most one crash and two committed
revisions.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Go`: two changes of one organization enter together | `Locking` | Run two key changes of one organization at once | `FlagMeansKey` |
| `Crash`: the leader dies between the request record and the key write | `SecretFirst` | Record the request and the flag before writing the key | `FlagMeansKey` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/model-account-keys.mjs` edits the
spec in memory.

| Probe | Expected to break |
| --- | --- |
| Run two key changes of one organization at once | `FlagMeansKey` |
| Record the request and the flag before writing the key | `FlagMeansKey` |
| Witness: a set, then a clear, both answered | `Witness` |
| Witness: a crash leaves a written key unanswered, and a later change is answered | `Witness` |
