---
id: auth-group-access
title: Reach work owned by a group
kind: statechart
status: implemented
parent: auth
summary: A channel, conversation or issue is owned by a person or a group. Every
  tool call and every stream page reads the person's group closure fresh, so
  removing them from a group, disabling them or moving the work away takes
  effect on the very next effect.
sources:
  - docs/state/tla/services/auth/GroupAccess.tla
  - crates/nessa-auth/src/domain/owner.rs
  - crates/nessa-auth/src/application/owner_moves.rs
  - crates/nessa-auth/src/application/group_admin.rs
  - crates/nessa-conversation/src/domain/entities/conversation.rs
  - crates/nessa-conversation/src/application/access_policy.rs
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/evaluator.rs
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/ownership.cedar
  - crates/nessa-conversation/src/application/service/moving/group_owners.rs
  - crates/nessa-conversation-stores/src/infrastructure/store.rs
  - crates/nessa-gateway-people/src/transfer.rs
  - crates/nessa-gateway-sessions/src/projects/handlers.rs
  - verification/eval/enterprise/stories/groups-give-within.ts
  - verification/eval/enterprise/stories/groups-own-coordinator.ts
diagramLinks: {}
model:
  spec: tla/services/auth/GroupAccess.tla
  config: tla/services/auth/GroupAccess.cfg
  steps:
    Init: P is in G2, G2 sits under G1 under the root, and G2 owns the channel.
    SetG1: An admin adds P to G1 or removes P from it.
    SetG2: An admin adds P to G2 or removes P from it.
    Disable: P's membership is disabled, which takes P out of every group.
    DeleteG2: An admin deletes G2. The store refuses while G2 owns the channel, and
      the delete waits behind every admission hold.
    TransferHold: P asks to give the channel to another owner. The gateway holds the
      registry's admission, and the policy checks P is in both owners on the
      closure read under it.
    TransferWrite: The store writes the owner the hold admitted, then the hold ends.
    AdminReassign: An admin moves a disabled person's channel to a group.
    OthersMove: Someone else moves a channel P cannot reach.
    StartTurn: P starts an agent turn on the channel.
    ToolCall: The turn reads P's closure and Cedar decides on it.
    Ask: The turn asks a question. It goes to P, who started the turn, whoever owns
      the channel.
    Subscribe: P starts following G2's catalogue.
    StreamPage: The route reads P's closure and sends a page.
    StreamEnd: The route sees G2 gone from P's closure and ends the stream.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-03T02:47:24.954Z
  config: tla/services/auth/GroupAccess.cfg
  modelDigest: ccc21eb7f8ad945048e6785d5924dc771546da599371f6cb8b914ad7d47dcbe4
  states: 462
  held:
    - TypeOK
    - NoAccessAfterRemoval
    - RootAlways
    - TransferByMember
    - OwnedByLiveOwner
    - AskToInitiator
  broke: []
  unchecked: []
---
# Reach work owned by a group

An owner is a person or a group inside one organization. The auth registry owns every group fact: parents, members and the registry revision. Each person's closure is the groups they are in, those groups' ancestors and the org's root group, read at one revision. The conversation store owns the other fact access depends on: who owns each channel, conversation and issue.

Access is decided from both facts at the moment of each effect. An agent turn reads the closure again for every tool call, and a catalogue stream reads it again for every page, so nothing reuses a closure that a later revision or owner change has made wrong.

This is the model for [Piece 1: an owner is not a person](https://claude.ai/artifact/T3fmUpDYU12KWpDZ8gRL68), phase 4. The Cedar evaluator reads the closure from the registry for every question about group-owned work and adds each group as a parent of the person and the turn. Nothing caches it. Lists read the closure once per list to find which owners' catalogues to read, then ask Cedar for each row.

## Behavior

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
| Give to a group | `channel.create` with a group owner, `owner.transfer`, or an issue write on a group's board. The gateway holds the registry's admission first, so no member change, disable or group delete lands before the owner is written. One owner move runs at a time in the conversation service: a channel and every conversation in it move as one step, as the model's `TransferWrite` does, and a conversation being made in a channel reads the channel's owner and is written under it inside the same boundary, so a move either waits and takes it along or happened first and it is made under the new owner. The policy checks the actor is in the owner the work leaves and the one it goes to, on the closure read under the hold. `owner.transfer` of one conversation is refused `invalid_request` for a conversation in a stored channel (it moves with its channel) and for a person's Conversations coordinator, which never leaves its person. Every issue write that makes no thread runs inside the same one-at-a-time boundary, and a project's issues live on its channel owner's board: an issue or source for a channel goes on that owner's board or is refused, so a channel holding issues is never moved away from them. |
| Delete a group | Refused with `group_owns_resources` while any store says the group owns a channel, conversation or issue, and only once every hold has ended. |
| Ask | A question, approval or decision from a group's turn goes to the person who started the turn, never to the group. Cedar decides who a question is for (`decision.settle`, with the person it was asked of): the list row, the decisions list and the answer a new message gives all ask it, so another member's message leaves the question waiting. |
| List and walk | `conversation.list` reads every owner in the closure at once, newest first. `conversation.observe` walks the same owners one catalogue at a time: the person's own, then each group in id order. Its cursor names the owner it is in, and a cursor naming a group the person has left goes on with the next group they are in. |
| Act with no request in hand | Resuming, retrying a stop and a usage-limit continuation act as the work's owner when a person owns it, and as the person who made it when a group does. The creation audit keeps the owner the work was made under, so a moved conversation still matches it. |
| Files a turn sends | Read as the person who sent the turn, from the session's record of it, never as whoever made the conversation. |
| Tool call | Reads the closure fresh and decides with Cedar on it. A refused call stops the turn. |
| Stream page | Reads the closure fresh before each page. The route ends the stream when a revision drops the group. |

Group structure, deletes, admin self-membership and concurrent edits are [the registry's rules](auth-group-registry.md).

## Where the types hold these rules

Each rule below is kept by a type, so a change that breaks it stops compiling instead of waiting for review to find the next site.

| Rule | Type | What it stops |
| --- | --- | --- |
| An owner is a person or a group | `OwnerRef::{Person, Group}`, matched exhaustively. There is no `as_person()` or `owner_person()`. | A site treating "no person owner" as "no owner" by falling through an `Option`. A new owner kind breaks every match. |
| Who made work is fixed when it is made | `Creation` (owner made under, creator, surface, action, time), set by `Conversation::new` and never changed by `transferred_to`. | Re-deriving the creator or creation owner from who owns the work now. |
| One owner move at a time, against owner-dependent writes | `OwnerMoves` hands out `OwnerMoving` (the ports' `transfer` take it) and `OwnersSteady` (channel owner reads for a new conversation, `IssueService::create`, `person_change` and `IssueSources::set` take it). | A move or an owner-dependent write that forgot the lock. |
| Every work store is asked | `OwnerWorkStores` (group delete) and `ChannelWorkStores` (channel transfer) have one field per store; a store that did not open is `NotOpened`, which answers unavailable. | A store left out of the list because it was not composed. |
| A question is answered only by whom it was asked of | `AskedOf`, made only by `OwnerAccess::asked_of` from Cedar's `decision.settle`. Answering a live question and taking a question down with a message take one. | Comparing principals in Rust to decide who answers. |

## Rules

- `NoAccessAfterRemoval`: no tool call is allowed and no page is sent once the person's access is gone.
- `RootAlways`: every active person's closure holds the root group.
- `TransferByMember`: the person moves work only between owners they are in.
- `OwnedByLiveOwner`: a deleted group owns nothing.
- `AskToInitiator`: a turn's question goes to the person who started it.

## Negative controls

`scripts/state-docs/probes/group-access.mjs` removes one guard at a time, and each must break its rule: reuse the turn's first decision, send a page without reading the closure, transfer to an owner the actor is not in, delete the group while a give-to-group hold is kept, and send a group-owned turn's question to its owner.
