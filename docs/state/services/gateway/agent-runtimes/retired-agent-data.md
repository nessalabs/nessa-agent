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
  - crates/nessa-gateway-machines/src/agents/application/accounts.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/accounts/registry.rs
  - crates/nessa-server/src/composition/local_auth.rs
  - crates/nessa-conversation-stores/src/infrastructure/store/acquisition.rs
  - crates/nessa-conversation/src/application/provider_sessions.rs
  - crates/nessa-server/src/composition/current_agent.rs
  - crates/nessa-conversation/src/domain/value_objects/conversation_deletion.rs
sourceRevision: "758807c08f6cefc1723e90392b54fbfa5690793c"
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
  sourceRevision: "758807c08f6cefc1723e90392b54fbfa5690793c"
  checker: tlc-1.7.4
  date: 2026-12-11T06:21:14.944Z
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
channel or saved usage limit names an unlisted agent. An account row names
its agent by slug, so a row of an agent no snapshot lists still reads; a row
whose agent or id cannot be read at all is skipped with a warning and kept in
the store (control `TolerantStart`; test
`spec_agent_034_a_start_keeps_rows_and_folders_naming_an_unlisted_or_unreadable_agent`,
eval `registry-restart-with-retired-agent`). The start seeds defaults and
lists accounts only for listed agents. The start sweep keeps every row (control
`KeepRetiredRows`, rule RowsSurviveStart) and deletes only folders without a
row (control `KeepRetiredFolders`). A record keeps its agent's name as stored;
the store reads names up to `AgentId::MAX_BYTES` (32 bytes); checked by the
store test `spec_agent_034_long_name_round_trips`, not the model.

## A sign-in never adds an account to an unlisted agent

A sign-in can take minutes. Its last step (the registry check and the
account write) runs under the catalog read guard, taken for that step only
and dropped right after it, so a publish that retired the agent while the person was signing in makes it
finish as `agent_unavailable` with nothing written (control
`SignInChecksRegistry`).

## An erasure waits for the agent

Deleting a conversation of an unlisted agent removes it for the person and
records that the agent's copy is owed: a record names its agent by slug, and
the provider-session lookup answers `AgentNotConfigured` for a named agent
nothing here can ask, which keeps the erasure pending (control `OweErasure`;
test `spec_agent_035_erasure_of_an_unlisted_agent_stays_owed`). Only a record
whose agent field is not a name at all is answered the final `NoHandler`: no
snapshot can ever list it.

Who is asked is decided at the moment of the ask, not at start. An agent with a
compiled driver configured here has its eraser registered when the gateway
starts. An agent the current catalog snapshot lists as a catalog agent is asked
through one eraser made for it on its first ask; any other agent is decided
again on its next ask, with no agent slot taken (`ProviderSessionErasers::register_others`,
test `spec_agent_035_a_catalog_agent_is_asked_through_the_one_eraser_made_for_it`).
That eraser reads the current catalog snapshot each time: a catalog agent that
is listed and enabled for its current launch, with its program installed, is
asked through the same binding a chat on it would use. One that is listed but
not enabled, whose launch changed, or whose program is missing answers
`agent_unavailable` before anything is started; one no longer listed answers
`agent_not_configured`. Either way the erasure stays owed and finishes once the agent is
offered again (eval `registry-delete-owed`). Made erasers are waited for at
retirement like registered ones.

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
