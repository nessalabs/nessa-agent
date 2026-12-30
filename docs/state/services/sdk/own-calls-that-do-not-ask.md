---
id: sdk-own-calls-that-do-not-ask
title: Nessa's own calls that do not ask
kind: statechart
status: implemented
summary: A harmless call on Nessa's own servers goes through with no question in
  a turn the owner's own message started. A saved "never" comes first, and a
  turn nobody was there to start asks as before.
parent: sdk
sources:
  - crates/nessa-agent-domain/src/agent_execution/permissions/value_objects/standing.rs
  - crates/nessa-agent-ports/src/agent_execution/permissions/rules.rs
  - crates/nessa-conversation/src/application/permission_rules.rs
  - crates/nessa-conversation/src/application/service/sending/submit.rs
  - crates/nessa-conversation/src/application/service/sending/turn_origins.rs
  - crates/nessa-conversation-stores/src/infrastructure/permission_rules/memory.rs
  - crates/nessa-conversation-stores/src/infrastructure/permission_rules/cedar/rules.cedar
  - crates/nessa-acp/src/executions/worker.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/OwnCalls.tla
  config: tla/services/sdk/OwnCalls.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-30T02:32:25.039Z
  config: tla/services/sdk/OwnCalls.cfg
  modelDigest: ea665ef645a76db3de20b375634aca5be0f01a6ea6186da7dc44b251b218562a
  states: 58
  held:
    - TypeOK
    - UnaskedOnlyWhenAttended
    - NeverWins
    - NoChainByItself
    - Witness
  broke: []
  unchecked: []
---
# Nessa's own calls that do not ask

An agent program can ask before every connected tool, Nessa's own included. Nessa
answers for the person when the call is its own, harmless, and part of what the
person has just asked for.

## Who owns what

| Fact | Owner | How others learn it |
| --- | --- | --- |
| What started a turn | `TurnOrigin`, read once when the turn is admitted | the turn is armed with its standing in `PermissionRules::arm` |
| Which server, tool and arguments a call has | the call the agent program sent, read by the ACP worker | `ReviewedMcpCall`; never the title |
| Which of Nessa's own calls need no question | `rules.cedar`, the policies `nessa.own-history` and `nessa.harmless` | the policy that allowed is the rule on the answer's record |
| A person's own "always" and "never" | the saved permission rules | read before Nessa's rule |

```mermaid
stateDiagram-v2
    [*] --> Read: the agent asks about a call
    Read --> Denied: the person saved "never" for this tool
    Read --> Unasked: Nessa's own, harmless, and the owner's message started the turn
    Read --> Unasked: the chat's own history, in any turn
    Read --> Asks: anything else
    Asks --> Allowed: the person says yes
    Asks --> Denied: the person says no, or nobody answers
    Unasked --> [*]: recorded as Nessa's rule
    Allowed --> [*]
    Denied --> [*]
```

## A message for later

A timer is a message to the same chat. When it comes due it starts a turn, and no
person's message started that one. So that turn can say "time's up", but another
message for later asks. Without this, an agent could keep itself going for ever with
nobody having said yes.

## Model coverage

`OwnCalls.tla` runs owner, shared and scheduled turns against single and repeating
messages, with a saved "never" that comes and goes. `UnaskedOnlyWhenAttended`,
`NeverWins` and `NoChainByItself` hold. `scripts/state-docs/probes/own-calls.mjs`
breaks each guard in turn and finds two runs that must exist. The model takes the
policy's reading of a call as given; the policy table test covers every tool and
argument, and removes each policy to see a row fail.
