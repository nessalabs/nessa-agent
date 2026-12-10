---
id: gateway-retired-agent-data
title: "Keeping what belongs to an agent that is not listed"
kind: statechart
status: proposed
parent: gateway
summary: "An agent can leave the registry (a snapshot retires it, its digest
  changes before re-enablement, an admin disables it, an update removes it)
  while account rows, folders, sign-ins in progress, conversation records and
  owed erasures still name it. The gateway starts and serves regardless, keeps
  every row and folder, adds no account for an unlisted agent, and finishes owed
  erasures when the agent is listed again."
sources:
  - crates/nessa-gateway/src/agents/application/accounts.rs
  - crates/nessa-gateway/src/agents/infrastructure/accounts/registry.rs
  - crates/nessa-server/src/composition/local_auth.rs
  - crates/nessa-conversation/src/infrastructure/store/acquisition.rs
  - crates/nessa-conversation/src/application/provider_sessions.rs
  - crates/nessa-conversation/src/domain/value_objects/conversation_deletion.rs
sourceRevision: "bf1b0eef2b54638931526c2df41238fc7a115a48"
model:
  spec: tla/services/gateway/RetiredAgentData.tla
  config: tla/services/gateway/RetiredAgentData.cfg
  steps:
    Init: Both agents are listed; no account or conversation exists.
    SignInBegin: A person starts signing in to a listed agent.
    SignInFinish: The sign-in finishes under the catalog read guard and adds the
      account if the agent is still listed.
    SignInRefused: The sign-in finishes after the agent left the registry and is refused.
    CreateConversation: A person creates a conversation on a listed agent.
    Delete: The person deletes the conversation.
    EraseOwed: The gateway erases the agent's own copy once the agent is listed again.
    Swap: A publish or an update retires or re-lists an agent.
    Restart: The gateway stops; sign-ins in progress end.
    Start: The gateway starts and sweeps account folders.
diagramLinks: {}
modelCheck:
  sourceRevision: "bf1b0eef2b54638931526c2df41238fc7a115a48"
  checker: tlc-1.7.4
  date: 2026-12-10T05:17:55.143Z
  config: tla/services/gateway/RetiredAgentData.cfg
  modelDigest: 9541d6387aa7af2500514dc9459a9f28aeabc4d317b9ae64036232bc999a7609
  states: 682
  held:
    - TypeOK
    - StartupNeverFails
    - RetiredAccountKept
    - NoAccountForUnlisted
    - FinalMeansErased
    - RowsSurviveStart
  broke: []
  unchecked: []
---
# Keeping what belongs to an agent that is not listed

Related: [Which agents this gateway can run, snapshot by snapshot](agent-registry.md).

"Not listed" is a fact about one snapshot, not about the record: a later
snapshot can list the agent again, and its accounts and conversations must
still be there.

```mermaid card=lifecycle title="Data that names an agent (owners: account registry, conversation store)"
stateDiagram-v2
    [*] --> SigningIn: sign-in starts [agent listed]
    SigningIn --> InUse: sign-in finishes under the read guard [agent listed] / add row and folder
    SigningIn --> [*]: sign-in finishes [agent not listed] / agent_unavailable, nothing written
    [*] --> InUse: conversation created [agent listed]
    InUse --> Kept: snapshot stops listing the agent
    Kept --> InUse: snapshot lists the agent again
    Kept --> Kept: gateway start [any snapshot] / serve, keep rows, sweep skips its folders
    InUse --> Deleted: person deletes [agent listed] / erase agent's copy
    Kept --> Owed: person deletes [agent not listed] / tombstone, erasure owed
    Owed --> Deleted: agent listed again / erase agent's copy
    class SigningIn waiting
    class InUse working
    class Kept waiting
    class Owed waiting
    class Deleted done
```

## Kept, not deleted

Starting never fails because a row, folder, record, agent switch, profile,
channel or saved usage limit names an unlisted agent. Latent on main today
(reached only by a build that lacks a compiled agent a row names, such as a
fixture dev build or a downgrade): `registry.rs:727-729` returns
`AccountStoreFailed` and composition stops at `local_auth.rs:2730-2732`
(control `TolerantStart`). The start sweep keeps every row (control
`KeepRetiredRows`, rule RowsSurviveStart) and deletes only folders without a
row (control `KeepRetiredFolders`). A record keeps its agent's name as stored;
the store reads names up to `AgentId::MAX_BYTES` (latent on main:
`acquisition.rs:27-46` reads at most 22 bytes); checked by store tests, not
the model.

## A sign-in never adds an account to an unlisted agent

A sign-in can take minutes. Its last step (the registry check and the
account write) runs under the catalog read guard, taken for that step only
and dropped right after it, so a publish that retired the agent while the person was signing in makes it
finish as `agent_unavailable` with nothing written (control
`SignInChecksRegistry`).

## An erasure waits for the agent

Deleting a conversation of an unlisted agent removes it for the person and
records that the agent's copy is owed, unlike today's final `NoHandler`
(`provider_sessions.rs:48-62`, latent on main), which was right only while
"unknown" meant "this build has no adapter" (control `OweErasure`).

## Rules

| Rule | Kind | Meaning |
|---|---|---|
| StartupNeverFails | invariant | The gateway always starts serving. |
| RetiredAccountKept | invariant | Every account row has its folder. |
| NoAccountForUnlisted | invariant | No account is added for an agent the snapshot does not list. |
| FinalMeansErased | invariant | A deletion is final only after the agent's copy is erased. |
| RowsSurviveStart | step | A start never changes the account rows. |

A step rule compares each step with the one before it. The model checks it as
an invariant: every action adds the rule's name to `slips` when its step
breaks the rule, so the checker reports the break by name.
