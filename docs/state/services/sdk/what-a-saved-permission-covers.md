---
id: sdk-what-a-saved-permission-covers
title: What a saved permission covers
kind: statechart
status: implemented
summary: "Always and never cover one command, one folder, one site, or one
  connected app's tool, as the question said. A push and Nessa's own tools,
  except its shell for one command, are never saved as always. An always from
  before rules were narrow is dropped, so it is asked about once more."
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
  date: 2026-12-30T09:19:49.537Z
  config: tla/services/sdk/NarrowRules.cfg
  modelDigest: 81b6902ada3cb7af5f6845663b01888f57a9120b708381f00dc13bf12cb782f3
  states: 157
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
| a command | that command, letter for letter | the command pushes, is over 1,024 bytes, is a typed line that reads as a list of words, or the call carries an option Nessa doesn't know |
| files | the project folder for a file inside it, and otherwise the file's own folder, with what is below | a file's real place can't be read or depends on how `..` is read, a part of the call Nessa doesn't know could name another file, the folder is as wide as a home folder, or a hidden folder or file is in between |
| a web page | that site | the address has no ordinary host name, or the call carries an option Nessa doesn't know |
| a connected app's tool, or searching the web | that tool | the name is over 256 bytes, two tools could share it, or a web search carries an option Nessa doesn't know |
| a search in files, or a file tool that doesn't say whether it reads or changes | nothing | always |
| another built-in tool | that tool, for "never" only | the choice is "always" |
| one of Nessa's own tools, except its shell | nothing | always |

Nothing is offered once 256 rules are saved, since the next one could not be kept.

"Never" is offered beside "always" and covers the same, and a "never" on a command
holds whatever other options the call carries. It wins over any "always".

An "always" on a folder needs every file of the call to be inside it, and the whole call
to be understood. A "never" needs one place Nessa could read, so a patch that also
touches another folder is still refused, whichever file tool it uses. "Never" on reading
covers a search in that folder or below it. "Never" on changes also covers a change to a
folder above it, such as moving that whole folder. Either kind covers a call that names a
file there without saying whether it reads or changes it. "Never" on a site holds with
any port, user name or closing dot in the address.

## What is asked about, not refused

A call can write a place in endless ways, so a "never" does not promise to refuse them
all. It promises that nothing passes without a person's yes: when any part of a file call
was not understood, no "always" applies, and silence denies it.

| The call | Why |
| --- | --- |
| a path from `~`, or with blanks around it | another program may read it differently |
| a `..` that leads to two places | refused when either is in the folder, else asked about |
| a search pattern with `..`, with a brace that starts a path, or with a wildcard in a folder's name | where it looks is not known, since that folder may be a link; `**` is taken to follow none |
| an argument or a detail Nessa doesn't know, or a file tool it doesn't know | it could name another file |
| a broken link, or a disk that doesn't answer in time | the place is not known |
| a search that starts above the folder | it is about more than the folder |
| a command, or a connected app's tool | only a rule on that command or tool covers it |

A search inside the project that was read whole is the one case above that silence still
allows. An agent that runs with full access doesn't ask Nessa, so no rule applies.

A rule on a command or a folder does not depend on the tool, so it is one rule whichever
tool asked. A later answer replaces it, and taking it back leaves no twin.

An agent program may offer its own "always", which it remembers by itself. Nessa leaves
it out wherever the program also takes an answer for this once, because it can't say
what that choice covers or take it back.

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
| Which tool a call is, in one spelling | `CallReach::tool`, from what the agent program marked, else from the name | saved rules, the entity Cedar decides on |
| What a call is about | `CallReach` in `nessa-conversation`, read from the call by `call_reach` | the entity Cedar decides on; the words of the choice |
| Which files a call names, and where they really are | the ACP adapter, which reads the arguments and reported places, and follows links | `CallPlaces`: `any` for what denies, `every` for what allows. The deadline reads the same one |
| What may be saved | `rules.cedar`, the `rule.grant` policies | a choice Cedar would refuse is not offered, and saving asks again |
| Which answers are the same rule | `RuleReach::saved_under` | the store's key, and the room for one more |
| What is saved | the permission rule store | `permissionRules.list` |

## Rules from before

A rule saved before this covered a whole tool. Each time the store opens, an
"always" the policy would no longer let anyone save is dropped with a line in the
rule audit, and the question comes back once. A "never" stays, because it only ever says no. Browser
rules already name a site, and a connected app's tool is still one tool, so both stay.

## Model coverage

`NarrowRules.tla` starts from each kind of old rule, then runs questions about two
places, one inside the other, a call that touches both, and a push through allow, always, never and revoke in every order.
`UnaskedOnlyWhereChosen`, `PushAlwaysAsks` and `NeverWins` hold.
`scripts/state-docs/probes/narrow-rules.mjs` breaks each guard in turn. The model
takes a call that was not understood, and nobody answering, as steps of their own. Table
tests cross every file tool with each way to write a place and each spot it can be in,
and compare every place with every rule.
