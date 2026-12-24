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
  - crates/nessa-conversation-stores/src/infrastructure/store/grants.sql
  - crates/nessa-conversation-stores/src/infrastructure/store/resource_shares.rs
  - crates/nessa-conversation-stores/src/infrastructure/share_rows.rs
  - crates/nessa-conversation/src/application/resource_shares.rs
  - crates/nessa-conversation/src/application/service/sharing/resource_shares.rs
  - crates/nessa-auth/src/application/resource_shares.rs
  - crates/nessa-gateway-people/src/sharing/changing.rs
  - crates/nessa-gateway-people/src/sharing/reading.rs
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/shares.cedar
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/readers.cedar
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/evaluator.rs
  - crates/nessa-issues/src/infrastructure/cedar/policies.cedar
  - crates/nessa-conversation/src/application/service/sharing/shared_use.rs
  - crates/nessa-conversation/src/application/drive_tools.rs
  - crates/nessa-gateway/src/product/read_access.rs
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
    Ask: B's turn asks a question. It goes to B, who started the turn, and stays
      open after the turn ends.
    Answer: B answers. Cedar is asked again first.
    Settle: Woken at the end time or by the registry's change notice, finding
      nothing lets B use the channel, B's turn stops and B's open question is
      withdrawn, whether or not the turn that asked it still runs.
    EndTurn: B's turn ends. Its open question does not end with it.
    Read: B reads, lists or gets a stream page. Cedar is asked again first.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-03T23:47:32.431Z
  config: tla/services/auth/ResourceShare.cfg
  modelDigest: 9b88ed008d7dcbb41818b4cfe0d66f23eb2761b22fb412f02f7e31d518ba8040
  states: 944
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

A person reaches a share while it is `Shared`, they are an active member of the organization now, its subject holds them now (they are the person, or in the team or a team under it) and its role covers what they do. Someone whose membership ended holds no share, not even one naming them directly: each share check reads their membership from the registry and hands it to Cedar as a fact (`context.memberNow`), and one rule, `share.member_only`, forbids every share to someone who is not one. The next call refuses and the registry's change notice stops their turn.

| Step | What happens |
| --- | --- |
| Share | `shares.set {requestId, resource:{kind,id}, subject:{kind,id}, access, endsAtMs?, expectedRevision?}` on a channel or conversation (issues in 8C); `access` is `read`, `comment` or `use`. Cedar admits it only for someone in the resource's owner now, naming someone other than themselves (`shares.set`: `principal in resource.owner`, `context.request.grantee != principal`, not deleted; a grant that names no grantee is refused). The subject must be an active person of the organization, or a live team; every share change is admitted and written under the registry's `AccessAdmission` hold, so the caller's memberships Cedar read and a team the share names are both still true when the row lands. The end time must be after now. A second share to the same subject changes the role or end time of the one row and moves its revision; the same request again answers what it did the first time, even when its subject has left or its end time has passed since. `shares.revoke` may name the caller: an owner can stop a share made to them before the work moved to them. `expectedRevision` refuses `revision_moved` when the row moved. At most 64 rows per resource (`share_limit_reached`); a held row still changes at the cap. |
| Revoke | `shares.revoke` by someone in the owner (`share.manage`, also on a deleted chat). The row goes; the journal keeps it. |
| List | `shares.list` for someone in the owner: every row, ended ones too, oldest first. |
| Received | `shares.listReceived`: the rows naming the caller or a team in their closure now, 32 a page, with a cursor. Ended rows are listed so the person can be told it ended. |
| Share write and the sharee's turn | Each share write waits for the grant store's guard. In the same write, under the conversation's submission lock, it stops any turn whose initiator the remaining shares no longer let use it and settles its open question. |
| A call, an answer, a read | Each takes the grant store's read guard together with the registry's admission read side, asks Cedar with the rows, the closure and the clock, and starts the call before letting go. A refused call stops the turn. A call already running when access ends finishes; nothing after it is asked. Reads the agent does without asking (Claude's reads, Codex's read-only sandbox, read grants rows 470-478) are not calls and are not cut; a share's use role admits them as read. |
| End time and member changes | Nothing is written when an end time passes or a member leaves a team. The next check refuses. The turn wakes at the earliest end time it rests on, and on the registry's change notice, finds nothing lets its initiator use the resource, stops, and settles its open question so it never waits on someone who can no longer answer. |
| Delete a team | Refused with `group_has_shares` while the grant store names the team, asked under the registry's admission like `group_owns_resources`. The delete dialog lists those shares with Remove. |
| Move to another owner | The shares stay with the resource; the person moving it is in both owners. |
| The sharer leaves the owner | Their shares stay. A share is the owner's, not the sharer's. |
| Ask | A question, approval or decision from a turn the sharee started goes to them (`decision.settle` with its initiator), never to the owner or to whoever shared it. |
| Lists of the sharee | (8D) Their channel, conversation and issue lists include what is shared with them or a team in their closure. The grant log becomes keyed by subject (receiver, person or team), so a sharee's list subscription follows their own log and their teams' logs and wakes on a share, a revoke, a closure change or the earliest end time. The store's index by subject narrows the rows; Cedar admits each one. A shared project's chats are read with `shares.listSessions {projectId}`: the chats in that channel each admitted by the same `sessions.get` question every read asks ([Open a project shared with you](../desktop/workspace/shared-project.md)). |
| What a share never allows | Sharing on, moving, deleting, archiving, exporting, or changing the resource's settings, model or access. Those stay `principal in resource.owner`. |

### What phase 8A builds

8A is the store, the `share.*` methods, Cedar's read through a share, and the team-delete refusal. A share of any access lets its subject read the chat (`sessions.get`, `artifacts.read`) and nothing more: `comment` and `use` are stored and shown, and their effects (comment, drive, the API-key guard, the per-call re-check and the turn stop) come in 8B. Issues (8C) read the same rows through the `ShareRows` port. The sharee's lists and the desktop's Share dialog come in 8D.

Every read path of a chat asks `sessions.get` (`OwnerAccess::admit_reader`); every command still asks `conversation.act`. A read by someone who may read but not act never opens the agent: it is read as a follower (`ReadOpening::LiveOnly`), from the live owner if one is open and from the committed records if not, so a sharee never starts the owner's agent on the owner's machine.

### What phase 8B builds

8B makes comment and use work through a share.

- **Who a command acts as.** A command from a person's own surface that is Drive (send, steer, stop, answer, cancel, the review reads) or Comment (`sessions.addNote`) asks `ConversationService::command_standing` when the person cannot act on the chat: the owner when the policy lets them act, a person a share lets use (or comment on) the chat otherwise, refused `not_allowed` when they may only read and `session_not_found` when they may not even read. The command then opens the chat as its owner, the way a paired grant's peer does, and a send is saved as `Initiation::shared(person)`: the SDK's new `Initiator::Shared`, always tool-checked.
- **Comment.** A comment through a share is saved as a note and never handed to the agent: its delivery is `record_only` unless a share lets the person use the chat. The service decides both, at the write, under the registry and the share guard (`shared_note`), and holds them until the note is written: a revoke lands before the check, which then refuses `Revoked`, or after the note, never between them. A retry of a request already saved answers its first note with the delivery it was saved with, whatever the share allows now, so an upgrade or a downgrade between the two never turns the retry into a conflict; the share is still asked whether the person may comment. A shared note is delivered only while a share still lets its person use the chat (`share_grants::note_candidates`). Issues (8C) follow the same rule.
- **Every shared command's effect.** A command a share admitted opens the chat as its owner but keeps its person on the caller. Opening asks the share for that person (`OwnerAccess::admit` with `caller.person`), never the owner name it opens as, which may have left the team that owns the chat. Where it is applied (a stop's cancel, an answer, a cancel, a pause), the service takes the registry and the share guard, asks Cedar again for that person (`shared_effect`) and holds both until the effect is done, so a revoke never lets a command checked before it land after it.
- **Use.** A shared turn is admitted only where every call is asked about (a checked tool source, Ask mode, attached; the agent's own hooks, when on, still run), with the share asked again under the guard. Every tool call asks again in the drive hook (`DriveToolHook`, `SharedCalls`): refused, the turn ends (`RefusalOutcome::EndTurn`); unreadable, the call is refused and the turn goes on. Every agent tool call (`ask_owner`, `request_access`, …) asks again too.
- **Nessa's own tools in a shared turn.** A turn a share started calls the tools any turn of the owner's agent may (read turns, ask, publish a file, read or explain its change, keep its plan) on its person's share, asked as that person (`share.turn_tools`, use on an API key), never as the name the chat was opened in. The tools only an owner's own turn may call (`conversation.agent_tools`, `request_access`, closing a thread) stay refused.
- **Evidence of each call.** Every tool call of a shared turn, from the agent's hook or from Nessa's own agent tools, is decided by Cedar under the guard and committed to the Drive tool audit before it is answered (`DriveAuthority::Share`): the person, the chat, the call, the tool, the outcome and the policies that decided it (`share.drive`, or the forbid that refused it). A decision the audit cannot take refuses the call.
- **The API-key guard (Saurav's decision).** Read and comment work on any chat. Use works only when the chat's agent runs on an API key (`AgentBillings`, `context.agentCredential`), asked at every drive and answer check. What it runs on is one owned fact, the launch record (`LaunchedAgentCredentials`): every Claude start reads the stored credential and records its kind for that chat, and a check reads that record. Changing the stored credential changes nothing for a process already running; it applies from the chat's next start, which records again. Before Claude first starts for a chat here, and for every other agent, the check reads what a start would read now. Codex has no key of Nessa's and is never driven through a share.
- **The guard.** `share_change` holds the share guard's write side around the store write and, while still holding it, stops every turn a share started that no share lets its person use any more. A check holds the registry's read side (`RegistryFence`), then the guard's read side, in that order; a team share's write holds the registry first too, so neither waits on the other.
- **Settling.** A background task wakes on every share write, on the registry's change notice (a member removed, a team deleted), at the next end time a shared turn rests on, and at least every 30 seconds. It stops each shared turn nothing lets its person use any more, and withdraws the open questions that turn asked them (`OwnerDecisionState::withdrawn`).
- **AskToInitiator.** Who a turn's questions are for is read in one place (`service::asked_of`): the person a share let start it, else the principal the turn acts as. A shared turn's `ask_owner` and `request_access` questions are asked of its person (`AgentToolSource::asked_of`), and its native questions are listed for them. Whether someone may answer a question, or a permission review of a turn a share started (or by a person a share admitted), is asked of Cedar (`decision.settle`, with `askedOf`): only that person, only while a use share on an API key still lets them.
- **Resume.** A shared turn owed after a restart resumes only if a share still admits it; a usage-limited shared turn is not continued later.
- **`drive.text_only`.** The forbid now applies to every principal driving a chat that is not theirs, so a sharee sends text only.

### What phase 8C builds

Issues read the same rows through the same `ShareRows` port, and their own policy (`NessaIssues`, `crates/nessa-issues/src/infrastructure/cedar/policies.cedar`) decides:

- `share` (`issue.person.share`): someone in the issue's owner now shares it, never with themselves (a grant names its subject in `context.grantee`, as `owner.share_grant` does for conversations), lists its shares or takes one away. `shares.set`, `shares.revoke` and `shares.list` on `{kind: "issue"}` find the issue's owner by its id and ask this; anyone else is answered `share_not_found`.
- `readShared` and `commentShared` (`issue.share.read`, `issue.share.comment`): a person outside the owner, once per row that reaches the issue, with the row as `context.share` and the clock as `context.nowMs`. The rows that reach an issue are its own and its project's (the channel's); the project is read from the issue row at each check. The person's parents are their closure whenever the owner or a row names a team.

A person outside a board reaches only these methods, each asking for the one issue or project it names: `issues.get`, `issues.getText` and `issues.addComment` (comment needs `comment`), `issues.list` and `issues.follow` with a `projectId`, and `issues.listChildren` (a project share; the board-wide list and follow stay the owner's). The project's channel must be on the board the request names, as it must for the owner. Creating, changing, handing off, linking, sources and GitHub reads stay `use` (`principal in resource.owner`); a use share gives an issue nothing beyond comment. An issue a person may not reach answers `not_allowed` whether or not it exists. A follow asks again around every read and each minute, so a share that ends or is taken away stops it within a minute; a shared project's follow tells no source and no GitHub work. A comment takes the registry's admission read side, so a team a share names keeps its members until the comment is written.

`shares.listReceived` and `shares.list` answer each share with `owner`, who owns the resource now, read at the answer and never kept with the row: for an issue, the board to name as `owner` in the calls above.

Verification: `crates/nessa-issues/src/infrastructure/cedar/shares_tests.rs` checks Cedar against the rule written out once for every combination of an issue row and a project row (none, or naming the person, another person, a team they are in or one they are not; read, comment or use; no end, ended, ending now or ahead), with and without an issue named, for read and comment, in and out of the team, owned by a person, a team or another organization. Six negative controls each take one condition out of a permit and must be caught. The eval story `verification/eval/enterprise/stories/shares-issue-and-project.ts` drives it end to end.

### Using a shared chat

A person's or team's use share drives the conversation the way a paired device's drive grant does today ([Driving a shared conversation](../../../design/read-grants.md#driving-a-shared-conversation)): it carries a tool policy (by default the chat's own access when it was shared), the turn is not owner-initiated, it runs in Ask mode, its approvals and hold are keyed by the share's subject instead of the receiver, and `drive.text_only` is widened from `Reader` to any principal not in the owner, so a sharee sends text only. The difference from a paired device is that the grant is read again at every call; for person and team shares this replaces "a turn keeps the epoch it read" (row J36). Paired devices and peer gateways keep J36 and their tests.

### Where the work runs

A share never moves the work. The decision is made on the gateway that holds the resource: a person's own laptop or Cloud Box for their personal chats, the team's gateway for team work. So sharing a personal chat with one teammate to pair on it, or with a whole team, is a share with the owner unchanged, never an `owners.set` (which cannot move a chat between gateways). On a personal gateway the sharee is an organization person, not a paired device: their client reaches that gateway through the relay with their organization sign-in, and the gateway reads their closure from the organization's registry for every check. That transport is piece 2's; this phase needs only that the session names the person and organization, and that the closure is read fresh. Until it lands, person and team shares work on gateways the organization's people already sign in to. Piece 2 track G decides how: on a personal gateway the sharee signs in as a guest principal whose parent is their organization person, and their teams come from a short-lived closure the organization signs. Shares still name the organization person or team, so nothing here changes.

If the agent of a chat is signed in with its owner's personal subscription, a share of it allows read and comment only: `drive` is refused unless the chat's agent runs on an API key (`context.agentCredential`), so a teammate never prompts on someone else's subscription. Saurav decided this; 8B builds it.

### Channel shares

A channel share is how a project is shared: it reaches the project's lead and every conversation in that channel, now and later, with each one's status, and every issue on the project's board, as the Chats and Issues tabs show them to the owner. This amends row G7 ("no grant by channel") for person and team shares only. The conversation's channel is read from the conversation row at each check, so a conversation that leaves the channel leaves its channel's shares.

### Cedar

The evaluator first asks without a share. Only when that is refused, for a person's `sessions.get` or `artifacts.read` of one conversation or channel named by its id, does it read the rows that reach the resource through the `ShareRows` port (the conversation's own rows and its channel's, read through `channel_conversations`) and ask once per row, with the row as `context.share` and `context.nowMs` from the one clock. The person's parents are their closure whenever a row names a team, not only when a team owns the resource. The answer is allow when any row is allowed; Rust never compares roles, subjects or times. `ShareRows` reads the grant file on its own read-only connection, so the store asking the evaluator while it holds its own connection never waits on itself; it is bound after the stores open (`LateShareRows`) and answers no rows until then.

```
permit (principal, action == Action::"sessions.get", resource)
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

- `resource_shares`: one row per resource and subject (`organization_id, resource_kind, resource_id, subject_kind, subject_id`), with `role` (`read`, `read+comment`, `read+comment+drive`), a nullable `ends_at_ms`, `revision`, `shared_by` and `shared_at_ms`, and an index by subject for `shares.listReceived`.
- `resource_share_changes`: the journal, one row per request (unique on the resource, initiator and request), with the role and end before and after and the receipt it answered (`applied`, `revision_after`). A share's revision is the journal sequence of the change that set it; a retried request answers its stored receipt, never one rebuilt from later state, and is replayed right after the caller is admitted, before any check that holds only for a new change (the subject is active or live, the end time is ahead).

A change is admitted and written while no owner moves (`owners_steady`), so the owner Cedar checked is still the owner when it lands. It is one immediate transaction: replay the journal row of a request already made, check the expected revision, check the cap, write the journal row, then delete or upsert the share. They are kept apart from `share_grants` rather than widening it in place: a paired grant names a receiver's credential, is published in its catalogue's revisions and is held by a turn for its epoch (J36), and none of that is a person's or a team's. A team a row names is kept: `GroupResources::keeps` on the conversation store answers `Shared`, which `groups.delete` refuses as `group_has_shares`.

## Rules

- `NoAccessAfterShareEnds`: no call starts, no answer is taken and nothing is read unless a share live at that moment, naming the person or a team they are in now, covers it.
- `RoleRespected`: a turn starts only on a use share.
- `SharedByOwner`: only someone in the resource's owner now shares, changes or revokes; a share never lets its holder share on, and leaving the owner ends the right to.
- `NoShareToDeletedTeam`: no share names a deleted team, and no hold writes one.
- `AskToInitiator`: a shared turn's question goes to the person who started it.

Use also needs the chat's agent to run on an API key; that fact and its launch record have their own model, [what a shared chat's agent runs on](auth-shared-use-credential.md). This model takes the agent to run on a key.

A question outlives the turn that asked it (an `ask_owner` decision stays open after its turn ends). The settle pass withdraws every open question whose person can no longer answer it, read from the stored decisions rather than from the running turns.

## Model coverage

The model follows one person, B, outside the owning team, reaching one channel through a share naming B (with or without an end time) and a share naming a team G B may join, with A, in the owner, sharing and then perhaps leaving. Roles are read and use; comment sits between them and is checked the same way. A call is a check and a start under one guard, and so is a note (`NoteCheck`, `NoteWrite`). The note stands for every command a share admits: stop, answer, cancel and pause take the same hold (`shared_effect`), asked for use instead of comment. A run stops at the first broken rule, so each negative control checks the rest on healthy states. Deadlock checking is off. It does not model the owner's own access or owner-started turns ([group access](auth-group-access.md)), paired devices, channel membership of conversations, the waking itself (that the turn does settle is a liveness property, tested in the stress step), or how many rows a resource holds.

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

8A: `verification/eval/enterprise/stories/shares-conversation-lifecycle.ts`: a person shares their own chat with a teammate to read; the teammate reads it, finds it in `shares.listReceived`, is refused a send and a share of their own, and is refused again once the share stops; a team share with an end a few seconds out is read until the end passes; deleting the team while the share is held is refused `group_has_shares`.

8B: `resourceShareUse.mjs`: the window's person starts a chat from its composer and shares it; shared to comment, the teammate's comment is saved, not handed to the agent and shown in the owner's window, and their send is refused; shared to use, the teammate's message is answered when the agent runs on an API key (the stress gateway's Claude) and shown in the owner's window, and refused `not_allowed` on a subscription (Codex); a stopped share and a passed end time each refuse their next send.

`every_share_state_answers_as_resource_share_tla_says` (in `tests/conversation/access_policy.rs`) checks the model's `Decide = Truth` against Cedar for every state of the two rows the model follows, team membership, deletion, whether the agent runs on an API key, and the action asked (read, comment, drive, and the owner's own actions). `a_use_share_drives_nothing_when_the_agent_billing_is_unknown` checks the guard fails closed. The drive hook's verdicts and the saved form of a shared turn have their own tests (`tests/conversation/drive_tools.rs`, `nessa-session-records/tests/session_records/shared_initiation.rs`).
