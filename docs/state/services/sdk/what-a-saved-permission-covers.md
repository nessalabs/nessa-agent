---
id: sdk-what-a-saved-permission-covers
title: What a saved permission covers
kind: statechart
status: implemented
summary: "Always and never cover one command, one folder, one site, or one
  connected app's tool, as the question said. A push and Nessa's most
  consequential tools are never saved as always. An always from before rules
  were narrow is dropped, so it is asked about once more."
parent: sdk
sources:
  - crates/nessa-agent-ports/src/agent_execution/permissions/rules.rs
  - crates/nessa-acp/src/executions/worker.rs
  - crates/nessa-acp/src/permissions/workspace.rs
  - crates/nessa-conversation/src/application/permission_rules.rs
  - crates/nessa-conversation-stores/src/infrastructure/permission_rules/memory.rs
  - crates/nessa-conversation-stores/src/infrastructure/permission_rules/store.rs
  - crates/nessa-conversation-stores/src/infrastructure/permission_rules/cedar/rules.cedar
diagramLinks: {}
model:
  spec: tla/services/sdk/NarrowRules.tla
  config: tla/services/sdk/NarrowRules.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-30T04:28:13.320Z
  config: tla/services/sdk/NarrowRules.cfg
  modelDigest: 2816b3aa6855ce5c8155f4392f2a8d1f796f8e8850d073ba5e34e66c0d8348bc
  states: 79
  held:
    - TypeOK
    - UnaskedOnlyWhereChosen
    - PushAlwaysAsks
    - NeverWins
    - Witness
  broke: []
  unchecked: []
---
# What a saved permission covers

"Always allow" used to save the tool. Pressing it on one command allowed every
command in the project. A saved rule now covers what the question named.

## What each question can save

| The question is about | A saved rule covers | It is not offered when |
| --- | --- | --- |
| a command | that command, letter for letter | the command pushes, or the call carries an option Nessa doesn't know |
| files | the project folder for a file inside it, and otherwise the file's own folder, with what is below | the files' real place can't be read, the folder is as wide as a home folder, or a hidden folder or file is in between |
| a web page | that site | the address has no ordinary host name |
| a connected app's tool | that tool on that app | |
| using a secret, running on a cloud machine, publishing, more access | nothing | always |

"Never" is offered beside "always" and covers the same, and a "never" on a command
holds whatever other options the call carries. It wins over any "always".

```mermaid
stateDiagram-v2
    [*] --> Read: the agent asks about a call
    Read --> Denied: a saved never covers it
    Read --> Allowed: a saved always covers it
    Read --> Asks: no rule covers it
    Asks --> Allowed: Allow, for this once
    Asks --> Denied: Not now, or nobody answers
    Asks --> Saved: Always or Never, where the question offers it
    Saved --> Allowed: always, for exactly what the question named
    Saved --> Denied: never, for exactly what the question named
    Allowed --> [*]
    Denied --> [*]
```

## Who owns what

| Fact | Owner | How others learn it |
| --- | --- | --- |
| What a call is about | `CallReach` in `nessa-conversation`, read from the call by `call_reach` | the entity Cedar decides on; the words of the choice |
| Which files a call names, and where they really are | the ACP adapter, which reads the arguments and follows links | `ReviewedCall::files` and `ReviewedCall::places` |
| What may be saved | `rules.cedar`, the `rule.grant` policies | a choice Cedar would refuse is not offered, and saving asks again |
| What is saved | the permission rule store | `permissionRules.list` |

## Rules from before

A rule saved before this covered a whole tool. Each time the store opens, an
"always" the policy would no longer let anyone save is dropped with a line in the
rule audit, and the question comes back once. A "never" stays, because it only ever says no. Browser
rules already name a site, and a connected app's tool is still one tool, so both stay.

## Model coverage

`NarrowRules.tla` starts from each kind of old rule, then runs questions about two
places, one inside the other, and a push through allow, always, never and revoke in every order.
`UnaskedOnlyWhereChosen`, `PushAlwaysAsks` and `NeverWins` hold.
`scripts/state-docs/probes/narrow-rules.mjs` breaks each guard in turn. The model
takes the reading of a call as given; table tests cover it for each kind of tool.
