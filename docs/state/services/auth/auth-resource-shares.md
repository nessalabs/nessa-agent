---
id: auth-resource-shares
title: Share work with a person or another team
kind: statechart
status: proposed
parent: auth
summary: Someone in a channel's, conversation's or issue's owner shares it with
  one person or one team in the same organization, as read, comment or use,
  until an optional end time. Every tool call, answer and read asks Cedar again
  with the share rows, the person's closure and the clock read at that moment,
  under a guard no share write or member change can cross, so a revoke, a
  membership change or the end time refuses the next one and stops the sharee's
  turn.
sources:
  - docs/state/tla/services/auth/ResourceShare.tla
  - docs/design/read-grants.md
  - crates/nessa-conversation/src/infrastructure/store/grants.sql
  - crates/nessa-conversation/src/application/share_grants.rs
  - crates/nessa-conversation/src/infrastructure/access_policy/cedar/shares.cedar
  - crates/nessa-conversation/src/infrastructure/access_policy/cedar/readers.cedar
  - crates/nessa-conversation/src/infrastructure/access_policy/cedar/evaluator.rs
  - crates/nessa-issues/src/infrastructure/cedar/policies.cedar
diagramLinks: {}
model:
  spec: tla/services/auth/ResourceShare.tla
  config: tla/services/auth/ResourceShare.cfg
  steps:
    Init: B is in no team that owns the channel, holds no share, and G is live. A is
      in the owning team.
    LeaveOwner: A leaves the owning team.
    SetBG: An admin adds B to G or removes B from it, once no hold or check is open.
    DeleteG: An admin deletes G. Refused while the grant store names G.
    ShareB: Someone makes or changes a share naming B. Cedar admits it only for
      someone in the owner now; the write waits for the grant store's guard and
      stops a turn of B's that nothing lets B use any more.
    HoldG: Someone in the owner shares with G. The registry's admission hold sees G
      live first.
    WriteG: The grant store writes the share the hold admitted, then the hold ends.
    RevokeB: Someone in the owner takes B's share back, and B's turn stops if
      nothing else lets B use the channel.
    RevokeG: Someone in the owner takes G's share back, the same way.
    ExpireB: The clock passes B's share's end time. Nothing is written.
    StartTurnB: B starts a turn. That is using the channel, so it needs a use share.
    Check: A call of B's turn takes the guard and asks Cedar again. A refused call
      stops the turn.
    Start: The call starts and the guard is let go.
    Ask: B's turn asks a question. It goes to B, who started the turn.
    Answer: B answers. Cedar is asked again first.
    Settle: B's turn wakes, at the end time or on the registry's change notice,
      finds nothing lets B use the channel, stops, and settles its open
      question.
    EndTurn: B's turn ends.
    Read: B reads, lists or gets a stream page. Cedar is asked again first.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-03T19:36:19.617Z
  config: tla/services/auth/ResourceShare.cfg
  modelDigest: e4ee5908af09b5a1b2056c497f740ad5c57bcd59adc0b9154931ef6139ff2282
  states: 474
  held:
    - TypeOK
    - NoAccessAfterShareEnds
    - RoleRespected
    - SharedByOwner
    - NoShareToDeletedTeam
    - AskToInitiator
  broke: []
  unchecked: []
---
# Share work with a person or another team

Someone in a team that owns a channel, a conversation or an issue can let one person, or one other team, in the same organization reach it without moving it. That is a share: the resource, the subject (a person or a team), what it allows (read; read and comment; or read, comment and use) and, when wanted, an end time. A share to a team reaches everyone in that team and in the teams under it, exactly as ownership does.

This is [Piece 1: an owner is not a person](https://claude.ai/artifact/T3fmUpDYU12KWpDZ8gRL68), phase 8. It extends the share grants a paired device or peer gateway already holds ([read grants](../../../design/read-grants.md)) in place; it is not a second mechanism.

Three authorities decide every effect. Each is read at that moment and none is copied:

- the auth registry: which teams the person is in (their closure, as [group access](auth-group-access.md) reads it), and which teams are live;
- the grant store: the share rows (`share_grants`) and their journal (`share_grant_changes`);
- the one clock (`nessa_timer::clock`): whether a share's end time has passed.

## Behavior

```mermaid
stateDiagram-v2
    [*] --> NotShared
    NotShared --> Shared: someone in the owner shares it
    Shared --> Shared: role or end time changed
    Shared --> NotShared: removed
    Shared --> Ended: the end time passes
    Ended --> Shared: shared again
    Ended --> NotShared: removed
```

A person reaches a share while it is `Shared`, its subject holds them now (they are the person, or in the team or a team under it) and its role covers what they do.

| Step | What happens |
| --- | --- |
| Share | `resource.share {resourceKind, resourceId, subject:{kind,id}, capabilities, endsAtMs?}` on a channel, conversation or issue. Cedar admits it only for someone in the resource's owner now (`principal in resource.owner`), with the subject in the same organization and the end time after now. A share naming a team is admitted under the registry's `AccessAdmission` hold and written while it is kept, so the team is live when the row lands. A second share to the same subject changes the role or end time of the one row. At most 64 live shares per resource; an ended row does not count and is replaced by the next share to its subject. |
| Revoke | `resource.unshare` by someone in the owner. The row goes; the journal keeps it. |
| List | `resource.shares` for someone in the owner: live and ended rows, a page at a time. |
| Share write and the sharee's turn | Each share write waits for the grant store's guard. In the same write, under the conversation's submission lock, it stops any turn whose initiator the remaining shares no longer let use it and settles its open question. |
| A call, an answer, a read | Each takes the grant store's read guard together with the registry's admission read side, asks Cedar with the rows, the closure and the clock, and starts the call before letting go. A refused call stops the turn. A call already running when access ends finishes; nothing after it is asked. Reads the agent does without asking (Claude's reads, Codex's read-only sandbox, read grants rows 470-478) are not calls and are not cut; a share's use role admits them as read. |
| End time and member changes | Nothing is written when an end time passes or a member leaves a team. The next check refuses. The turn wakes at the earliest end time it rests on, and on the registry's change notice, finds nothing lets its initiator use the resource, stops, and settles its open question so it never waits on someone who can no longer answer. |
| Delete a team | Refused with `group_has_shares` while the grant store names the team, asked under the registry's admission like `group_owns_resources`. The delete dialog lists those shares with Remove. |
| Move to another owner | The shares stay with the resource; the person moving it is in both owners. |
| The sharer leaves the owner | Their shares stay. A share is the owner's, not the sharer's. |
| Ask | A question, approval or decision from a turn the sharee started goes to them (`ask.answer` with its initiator), never to the owner or to whoever shared it. |
| Lists of the sharee | Their channel, conversation and issue lists include what is shared with them or a team in their closure. The grant log becomes keyed by subject (receiver, person or team), so a sharee's list subscription follows their own log and their teams' logs and wakes on a share, a revoke, a closure change or the earliest end time. The store's index by subject narrows the rows; Cedar admits each one. |
| What a share never allows | Sharing on, moving, deleting, archiving, exporting, or changing the resource's settings, model or access. Those stay `principal in resource.owner`. |

### Using a shared chat

A person's or team's use share drives the conversation the way a paired device's drive grant does today ([Driving a shared conversation](../../../design/read-grants.md#driving-a-shared-conversation)): it carries a tool policy (by default the chat's own access when it was shared), the turn is not owner-initiated, it runs in Ask mode, its approvals and hold are keyed by the share's subject instead of the receiver, and `drive.text_only` is widened from `Reader` to any principal not in the owner, so a sharee sends text only. The difference from a paired device is that the grant is read again at every call; for person and team shares this replaces "a turn keeps the epoch it read" (row J36). Paired devices and peer gateways keep J36 and their tests.

### Where the work runs

A share never moves the work. The decision is made on the gateway that holds the resource: a person's own laptop or Cloud Box for their personal chats, the team's gateway for team work. So sharing a personal chat with one teammate to pair on it, or with a whole team, is a share with the owner unchanged, never an `owner.transfer` (which cannot move a chat between gateways). On a personal gateway the sharee is an organization person, not a paired device: their client reaches that gateway through the relay with their organization sign-in, and the gateway reads their closure from the organization's registry for every check. That transport is piece 2's; this phase needs only that the session names the person and organization, and that the closure is read fresh. Until it lands, person and team shares work on gateways the organization's people already sign in to.

If the agent of a chat is signed in with its owner's personal subscription, a share of it allows read and comment only: `drive` is refused unless the chat's agent runs on an API key (`context.agentCredential`), so a teammate never prompts on someone else's subscription. (Proposed with piece 2; awaiting Saurav.)

### Channel shares

A channel share is how a project is shared: it reaches the project's lead and every conversation in that channel, now and later, with each one's status, and every issue on the project's board, as the Chats and Issues tabs show them to the owner. This amends row G7 ("no grant by channel") for person and team shares only. The conversation's channel is read from the conversation row at each check, so a conversation that leaves the channel leaves its channel's shares.

### Cedar

The evaluator asks once per share row that names the person, one of the teams in their closure, or (for a channel) the conversation's channel, using the grant store's index by subject first, with the row as `context.share` and `context.nowMs` from the one clock. The person's and the turn's parents are their closure whenever any of those rows names a team, not only when a team owns the resource. The answer is allow when any row is allowed; Rust never compares roles, subjects or times.

```
permit (principal, action == Action::"conversation.read", resource)
when {
  context has share &&
  principal in context.share.subject &&
  context.share.capabilities.contains("read") &&
  principal.organization == resource.organization &&
  !resource.deleted &&
  (!(context.share has endsAtMs) || context.nowMs < context.share.endsAtMs)
};
```

`context.share` is a new record in the `Ask` context schema: `subject` an `Owner` entity, `capabilities` a set of strings, `endsAtMs` an optional Long. `conversation.comment` needs `comment`, `conversation.drive` and every tool call need `drive`. `shares.cedar` owns these permits for conversations and channels; `NessaIssues` gets the same three in its own `policies.cedar`, which owns issues, reading rows through one `ShareReader` port on the grant store. A paired device or peer gateway keeps its receiver subject and the `bindingOwner` checks it has today.

### Store

`share_grants`, in place: `organization_id`; `subject_kind` becomes a stored column (`receiver`, `principal`, `person`, `group`) with `subject_id`; `credential_id` is required only for `receiver` rows; resource kinds `channel` and `issue` join `conversation` and `directory` in both tables' checks; a nullable `ends_at_ms`. Integrations keep `principal` rows. `share_grant_changes` records `subject_kind`, `subject_id`, `ends_before`, `ends_after` and a `cause`. The grant log (`grant_streams`, `grant_log`) is keyed by subject. The store's `user_version` goes up and older stores are recreated, as for every alpha store.

## Rules

- `NoAccessAfterShareEnds`: no call starts, no answer is taken and nothing is read unless a share live at that moment, naming the person or a team they are in now, covers it.
- `RoleRespected`: a turn starts only on a use share.
- `SharedByOwner`: only someone in the resource's owner now shares, changes or revokes; a share never lets its holder share on, and leaving the owner ends the right to.
- `NoShareToDeletedTeam`: no share names a deleted team, and no hold writes one.
- `AskToInitiator`: a shared turn's question goes to the person who started it.

## Model coverage

The model follows one person, B, outside the owning team, reaching one channel through a share naming B (with or without an end time) and a share naming a team G B may join, with A, in the owner, sharing and then perhaps leaving. Roles are read and use; comment sits between them and is checked the same way. A call is a check and a start under one guard. A run stops at the first broken rule, so each negative control checks the rest on healthy states. Deadlock checking is off. It does not model the owner's own access or owner-started turns ([group access](auth-group-access.md)), paired devices, channel membership of conversations, the waking itself (that the turn does settle is a liveness property, tested in the stress step), or how many rows a resource holds.

## Negative controls

`scripts/state-docs/probes/resource-shares.mjs` removes one guard at a time, and each must break its rule:

- reuse the turn's start decision for later tool calls
- ignore the share's end time
- decide a team share without checking the person is in the team
- send a read without asking again
- let a read share start a turn
- let someone a share reaches share it on
- let someone who left the owner keep sharing
- delete a team the grant store still names
- delete a team while a share to it is held
- revoke between a call's check and its start
- change a member between a call's check and its start
- send a shared turn's question to the owner
- take the sharee's answer without asking again

## Stress

One step file per case under `verification/desktop/scripts/stress-steps/`: a person with a use share drives a chat and a revoke stops their next tool call; an end time ends a stream and settles an open question; a team share is reached by a member and cut by removing them; deleting a team that is shared with is refused; a shared turn's question goes to the sharee.
