---
id: auth-group-access
title: Reach work owned by a group
kind: statechart
status: proposed
parent: auth
summary: A channel, conversation or issue is owned by a person or a group. Every
  tool call and every stream page reads the person's group closure fresh, so
  removing them from a group, disabling them or moving the work away takes
  effect on the very next effect.
sources:
  - docs/state/tla/services/auth/GroupAccess.tla
  - crates/nessa-auth/src/domain/owner.rs
diagramLinks: {}
model:
  spec: tla/services/auth/GroupAccess.tla
  config: tla/services/auth/GroupAccess.cfg
  steps:
    Init: P is in G2, G2 sits under G1 under the root, and G2 owns the channel.
    SetG1: An admin adds P to G1 or removes P from it.
    SetG2: An admin adds P to G2 or removes P from it.
    Disable: P's membership is disabled, which takes P out of every group.
    TransferByP: P moves the channel to another owner. P must be in both.
    AdminReassign: An admin moves a disabled person's channel to a group.
    OthersMove: Someone else moves a channel P cannot reach.
    StartTurn: P starts an agent turn on the channel.
    ToolCall: The turn reads P's closure and Cedar decides on it.
    Subscribe: P starts following G2's catalogue.
    StreamPage: The route reads P's closure and sends a page.
    StreamEnd: The route sees G2 gone from P's closure and ends the stream.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T16:44:08.742Z
  config: tla/services/auth/GroupAccess.cfg
  modelDigest: 561ae1ed09f265b59e94760ad8a15524df43aef58fcaa52770901c00ef0434d2
  states: 150
  held:
    - TypeOK
    - NoAccessAfterRemoval
    - RootAlways
    - TransferByMember
  broke: []
  unchecked: []
---
# Reach work owned by a group

An owner is a person or a group inside one organization. The auth registry owns every group fact: parents, members and the registry revision. Each person's closure is the groups they are in, those groups' ancestors and the org's root group, read at one revision. The conversation store owns the other fact access depends on: who owns each channel, conversation and issue.

Access is decided from both facts at the moment of each effect. An agent turn reads the closure again for every tool call, and a catalogue stream reads it again for every page, so nothing reuses a closure that a later revision or owner change has made wrong.

This is the phase 0 model for [Piece 1: an owner is not a person](https://claude.ai/artifact/T3fmUpDYU12KWpDZ8gRL68). The code it describes lands in phases 1 to 4.

## Planned behavior

```mermaid
stateDiagram-v2
    [*] --> Member
    Member --> Member: tool call or page, closure holds the owner
    Member --> Removed: removed from the group, disabled, or work moved away
    Removed --> Removed: tool call refused, turn stops
    Removed --> Ended: route sees the group gone, stream ends
    Ended --> Member: added back, resubscribe allowed
    Removed --> Member: added back before the next effect
```

| Step | What happens |
| --- | --- |
| Add or remove a member | An org admin changes a group's members and the registry revision goes up. |
| Disable a membership | The person leaves every group at once. Work they own stays owned and unreachable until an admin moves it to a group. |
| Transfer | Moves work to another owner. The actor must be in the old owner and the new one. |
| Tool call | Reads the closure fresh and decides with Cedar on it. A refused call stops the turn. |
| Stream page | Reads the closure fresh before each page. The route ends the stream when a revision drops the group. |

Group structure, deletes, admin self-membership and concurrent edits are [the registry's rules](auth-group-registry.md).

## Rules

- `NoAccessAfterRemoval`: no tool call is allowed and no page is sent once the person's access is gone.
- `RootAlways`: every active person's closure holds the root group.
- `TransferByMember`: the person moves work only between owners they are in.

## Negative controls

`scripts/state-docs/probes/group-access.mjs` removes one guard at a time, and each must break its rule: reuse the turn's first decision, send a page without reading the closure, and transfer to an owner the actor is not in.
