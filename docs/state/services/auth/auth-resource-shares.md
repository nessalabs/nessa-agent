---
id: auth-resource-shares
title: Share work with a person or another team
kind: statechart
status: mixed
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
  - crates/nessa-conversation/src/infrastructure/store/resource_shares.rs
  - crates/nessa-conversation/src/infrastructure/share_rows.rs
  - crates/nessa-conversation/src/application/resource_shares.rs
  - crates/nessa-conversation/src/application/service/resource_shares.rs
  - crates/nessa-auth/src/application/resource_shares.rs
  - crates/nessa-gateway/src/product/shares.rs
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

This is [Piece 1: an owner is not a person](https://claude.ai/artifact/T3fmUpDYU12KWpDZ8gRL68), phase 8. It follows the share grants a paired device or peer gateway already holds ([read grants](../../../design/read-grants.md)): the same grant file, the same journal shape and the same Cedar evaluator. Person and team shares are kept in their own tables beside them (see Store), because a paired grant's meaning (a receiver's credential, its catalogue revisions, a turn keeping the epoch it read, row J36) is not a person's.

Three authorities decide every effect. Each is read at that moment and none is copied:

- the auth registry: which teams the person is in (their closure, as [group access](auth-group-access.md) reads it), and which teams are live;
- the grant store: the share rows (`resource_shares`) and their journal (`resource_share_changes`);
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
| Share | `share.grant {requestId, resource:{kind,id}, subject:{kind,id}, access, endsAtMs?, expectedRevision?}` on a channel or conversation (issues in 8C); `access` is `read`, `comment` or `use`. Cedar admits it only for someone in the resource's owner now, naming someone other than themselves (`share.grant`: `principal in resource.owner`, `context.request.grantee != principal`, not deleted; a grant that names no grantee is refused). The subject must be an active person of the organization, or a live team; every share change is admitted and written under the registry's `AccessAdmission` hold, so the caller's memberships Cedar read and a team the share names are both still true when the row lands. The end time must be after now. A second share to the same subject changes the role or end time of the one row and moves its revision; the same request again answers what it did the first time, even when its subject has left or its end time has passed since. `share.revoke` may name the caller: an owner can stop a share made to them before the work moved to them. `expectedRevision` refuses `share_changed` when the row moved. At most 64 rows per resource (`share_capacity`); a held row still changes at the cap. |
| Revoke | `share.revoke` by someone in the owner (`share.manage`, also on a deleted chat). The row goes; the journal keeps it. |
| List | `share.list` for someone in the owner: every row, ended ones too, oldest first. |
| Received | `share.received`: the rows naming the caller or a team in their closure now, 32 a page, with a cursor. Ended rows are listed so the person can be told it ended. |
| Share write and the sharee's turn | Each share write waits for the grant store's guard. In the same write, under the conversation's submission lock, it stops any turn whose initiator the remaining shares no longer let use it and settles its open question. |
| A call, an answer, a read | Each takes the grant store's read guard together with the registry's admission read side, asks Cedar with the rows, the closure and the clock, and starts the call before letting go. A refused call stops the turn. A call already running when access ends finishes; nothing after it is asked. Reads the agent does without asking (Claude's reads, Codex's read-only sandbox, read grants rows 470-478) are not calls and are not cut; a share's use role admits them as read. |
| End time and member changes | Nothing is written when an end time passes or a member leaves a team. The next check refuses. The turn wakes at the earliest end time it rests on, and on the registry's change notice, finds nothing lets its initiator use the resource, stops, and settles its open question so it never waits on someone who can no longer answer. |
| Delete a team | Refused with `group_has_shares` while the grant store names the team, asked under the registry's admission like `group_owns_resources`. The delete dialog lists those shares with Remove. |
| Move to another owner | The shares stay with the resource; the person moving it is in both owners. |
| The sharer leaves the owner | Their shares stay. A share is the owner's, not the sharer's. |
| Ask | A question, approval or decision from a turn the sharee started goes to them (`ask.answer` with its initiator), never to the owner or to whoever shared it. |
| Lists of the sharee | (8D) Their channel, conversation and issue lists include what is shared with them or a team in their closure. The grant log becomes keyed by subject (receiver, person or team), so a sharee's list subscription follows their own log and their teams' logs and wakes on a share, a revoke, a closure change or the earliest end time. The store's index by subject narrows the rows; Cedar admits each one. |
| What a share never allows | Sharing on, moving, deleting, archiving, exporting, or changing the resource's settings, model or access. Those stay `principal in resource.owner`. |

### What phase 8A builds

8A is the store, the `share.*` methods, Cedar's read through a share, and the team-delete refusal. A share of any access lets its subject read the chat (`conversation.read`, `artifact.read`) and nothing more: `comment` and `use` are stored and shown, and their effects (comment, drive, the API-key guard, the per-call re-check and the turn stop) come in 8B. Issues (8C) read the same rows through the `ShareRows` port. The sharee's lists and the desktop's Share dialog come in 8D.

Every read path of a chat asks `conversation.read` (`OwnerAccess::admit_reader`); every command still asks `conversation.act`. A read by someone who may read but not act never opens the agent: it is read as a follower (`ReadOpening::LiveOnly`), from the live owner if one is open and from the committed records if not, so a sharee never starts the owner's agent on the owner's machine.

### What phase 8C builds

Issues read the same rows through the same `ShareRows` port, and their own policy (`NessaIssues`, `crates/nessa-issues/src/infrastructure/cedar/policies.cedar`) decides:

- `share` (`issue.person.share`): someone in the issue's owner now shares it, never with themselves (a grant names its subject in `context.grantee`, as `owner.share_grant` does for conversations), lists its shares or takes one away. `share.grant`, `share.revoke` and `share.list` on `{kind: "issue"}` find the issue's owner by its id and ask this; anyone else is answered `share_not_found`.
- `readShared` and `commentShared` (`issue.share.read`, `issue.share.comment`): a person outside the owner, once per row that reaches the issue, with the row as `context.share` and the clock as `context.nowMs`. The rows that reach an issue are its own and its project's (the channel's); the project is read from the issue row at each check. The person's parents are their closure whenever the owner or a row names a team.

A person outside a board reaches only these methods, each asking for the one issue or project it names: `issue.read`, `issue.readText` and `issue.comment` (comment needs `comment`), `issue.list` and `issue.subscribe` with a `projectId` (a project share; the board-wide list and feed stay the owner's). The project's channel must be on the board the request names, as it must for the owner. Creating, changing, handing off, linking, sources and GitHub reads stay `use` (`principal in resource.owner`); a use share gives an issue nothing beyond comment. An issue a person may not reach answers `issue_not_permitted` whether or not it exists. A feed asks again before every frame, page and event, so a share that ends or is taken away stops it at its next one; a shared feed carries no source or GitHub events. A comment takes the registry's admission read side, so a team a share names keeps its members until the comment is written.

`share.received` and `share.list` answer each share with `owner`, who owns the resource now, read at the answer and never kept with the row: for an issue, the board to name as `owner` in the calls above.

Verification: `crates/nessa-issues/src/infrastructure/cedar/shares_tests.rs` checks Cedar against the rule written out once for every combination of an issue row and a project row (none, or naming the person, another person, a team they are in or one they are not; read, comment or use; no end, ended, ending now or ahead), with and without an issue named, for read and comment, in and out of the team, owned by a person, a team or another organization. Six negative controls each take one condition out of a permit and must be caught. The stress step `issueShare` drives it end to end.

### Using a shared chat

A person's or team's use share drives the conversation the way a paired device's drive grant does today ([Driving a shared conversation](../../../design/read-grants.md#driving-a-shared-conversation)): it carries a tool policy (by default the chat's own access when it was shared), the turn is not owner-initiated, it runs in Ask mode, its approvals and hold are keyed by the share's subject instead of the receiver, and `drive.text_only` is widened from `Reader` to any principal not in the owner, so a sharee sends text only. The difference from a paired device is that the grant is read again at every call; for person and team shares this replaces "a turn keeps the epoch it read" (row J36). Paired devices and peer gateways keep J36 and their tests.

### Where the work runs

A share never moves the work. The decision is made on the gateway that holds the resource: a person's own laptop or Cloud Box for their personal chats, the team's gateway for team work. So sharing a personal chat with one teammate to pair on it, or with a whole team, is a share with the owner unchanged, never an `owner.transfer` (which cannot move a chat between gateways). On a personal gateway the sharee is an organization person, not a paired device: their client reaches that gateway through the relay with their organization sign-in, and the gateway reads their closure from the organization's registry for every check. That transport is piece 2's; this phase needs only that the session names the person and organization, and that the closure is read fresh. Until it lands, person and team shares work on gateways the organization's people already sign in to. Piece 2 track G decides how: on a personal gateway the sharee signs in as a guest principal whose parent is their organization person, and their teams come from a short-lived closure the organization signs. Shares still name the organization person or team, so nothing here changes.

If the agent of a chat is signed in with its owner's personal subscription, a share of it allows read and comment only: `drive` is refused unless the chat's agent runs on an API key (`context.agentCredential`), so a teammate never prompts on someone else's subscription. (Proposed with piece 2; awaiting Saurav.)

### Channel shares

A channel share is how a project is shared: it reaches the project's lead and every conversation in that channel, now and later, with each one's status, and every issue on the project's board, as the Chats and Issues tabs show them to the owner. This amends row G7 ("no grant by channel") for person and team shares only. The conversation's channel is read from the conversation row at each check, so a conversation that leaves the channel leaves its channel's shares.

### Cedar

The evaluator first asks without a share. Only when that is refused, for a person's `conversation.read` or `artifact.read` of one conversation or channel named by its id, does it read the rows that reach the resource through the `ShareRows` port (the conversation's own rows and its channel's, read through `channel_conversations`) and ask once per row, with the row as `context.share` and `context.nowMs` from the one clock. The person's parents are their closure whenever a row names a team, not only when a team owns the resource. The answer is allow when any row is allowed; Rust never compares roles, subjects or times. `ShareRows` reads the grant file on its own read-only connection, so the store asking the evaluator while it holds its own connection never waits on itself; it is bound after the stores open (`LateShareRows`) and answers no rows until then.

```
permit (principal, action == Action::"conversation.read", resource)
when {
  context has share &&
  principal in context.share.subject &&
  context.share.capabilities.contains("read") &&
  principal.organization == resource.organization &&
  !resource.deleted &&
  (if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)
};
```

`context.share` is a new record in the `Ask` context schema: `subject` an `Owner` entity, `capabilities` a set of strings, `endsAtMs` an optional Long. `conversation.comment` needs `comment`, `conversation.drive` and every tool call need `drive`. `shares.cedar` owns these permits for conversations and channels; `NessaIssues` has its own in `policies.cedar`, which owns issues, reading rows through the same `ShareRows` port on the grant store (see What phase 8C builds). A paired device or peer gateway keeps its receiver subject and the `bindingOwner` checks it has today.

### Store

Two new tables in the grant file (`grants.sql`, version 3; `grants_from_2.sql` adds them to a version 2 file and moves no row):

- `resource_shares`: one row per resource and subject (`organization_id, resource_kind, resource_id, subject_kind, subject_id`), with `role` (`read`, `read+comment`, `read+comment+drive`), a nullable `ends_at_ms`, `revision`, `shared_by` and `shared_at_ms`, and an index by subject for `share.received`.
- `resource_share_changes`: the journal, one row per request (unique on the resource, initiator and request), with the role and end before and after and the receipt it answered (`applied`, `revision_after`). A share's revision is the journal sequence of the change that set it; a retried request answers its stored receipt, never one rebuilt from later state, and is replayed right after the caller is admitted, before any check that holds only for a new change (the subject is active or live, the end time is ahead).

A change is admitted and written while no owner moves (`owners_steady`), so the owner Cedar checked is still the owner when it lands. It is one immediate transaction: replay the journal row of a request already made, check the expected revision, check the cap, write the journal row, then delete or upsert the share. They are kept apart from `share_grants` rather than widening it in place: a paired grant names a receiver's credential, is published in its catalogue's revisions and is held by a turn for its epoch (J36), and none of that is a person's or a team's. A team a row names is kept: `GroupResources::keeps` on the conversation store answers `Shared`, which `group.delete` refuses as `group_has_shares`.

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

8A: `resourceShare.mjs`: a person shares their own chat with a teammate to read; the teammate reads it, finds it in `share.received`, is refused a send and a share of their own, and is refused again once the share stops; a team share with an end a few seconds out is read until the end passes; deleting the team while the share is held is refused `group_has_shares`.

8B adds one step file per case: a person with a use share drives a chat and a revoke stops their next tool call; an end time ends a stream and settles an open question; a team share is reached by a member and cut by removing them; a shared turn's question goes to the sharee.

`every_share_state_answers_as_resource_share_tla_says` (in `tests/conversation/access_policy.rs`) checks the model's `Decide = Truth` against Cedar for every state of the two rows the model follows, team membership, deletion and the action asked.
