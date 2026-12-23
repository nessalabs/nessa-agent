# Team agent profiles and connectors

## User intent

An organization admin, or anyone in a team, sets up the agent a team's chats
run on: which agent, which model, how much it may do alone, and which of the
team's or the organization's connectors it may use. A team chat runs only on
a profile its own team or the organization owns, so a chat moved between
teams never keeps another team's connectors, and a person's own sign-in
never reaches a team chat. A hosted organization gateway keeps no work a
single person owns.

The registry rules are `ProfileSet::apply` and `ConnectorSet::apply`, pure
steps over one organization's set. Who may do what is Cedar
(`profiles.cedar`). The
[state page](../../../docs/state/services/gateway/team-profile.md) owns the
chart and the TLA+ model; the consent flow has its own
[page](../../../docs/state/services/gateway/connector-refresh.md).

## Requirements

- **TPROF-001** [model]: In every interleaving of attaches, transfers, turns and calls, a team turn calls only a connector its owning team or the organization owns, and never a person's.
  Model rules: gateway-team-profile#NoPersonCredential, gateway-team-profile#CallOwnedByTurnTeamOrOrg
- **TPROF-002**: A team chat's turn starts only when the chat is bound to a profile its owning team or the organization owns: with none it is refused `profile_required`, on another team's `profile_not_usable`.
  Required scenarios: turn-profile
- **TPROF-003**: `conversation.setProfile` binds only a team chat, and only to a profile its team may use; `owner.transfer` of a bound chat to another owner needs a profile the new owner may use, and a move to a person unbinds it.
  Required scenarios: bind-policy, bind-usable
- **TPROF-004**: Anyone in a team reads and changes that team's profiles and connectors; only an admin changes the organization's; a profile or connector the caller may not read answers as not found.
  Required scenarios: read-policy, manage-policy, registry-access
- **TPROF-005**: A profile with a bound chat, a connector a profile attaches and a team that owns either are not removed; every change names the revision it was read at, and a retry of one request is answered with its first result.
  Required scenarios: store-rules, profile-set-rules, revision-fence
- **TPROF-006**: A hosted gateway refuses, as `owner_required`, every way work would come to a person: a new chat, a new project and a transfer.
  Required scenarios: every-creation-path, conversation-create
- **TPROF-007**: Only a connector of the profile's team or of the organization is attached, and a turn uses a connector only while its profile attaches it; each forbid holds under a policy that permits everything.
  Required scenarios: attach-policy, use-policy
- **TPROF-008**: In the desktop window, Settings › Teams adds a team profile that appears in the gateway, a team project's new chat preselects a sole profile and keeps another client's racing binding over an implicit default, and with two profiles Send opens the profile menu while keeping the draft and binds to the picked profile (`docs/state/services/gateway/team-profile.md`, `docs/state/services/desktop/workspace/team-chat-profile.md`).
  Required scenarios: team-chat-profile-picker-in-window

## Plan

- [x] `store` One fenced SQL store, `team_profiles` (SQLite locally, Postgres when shared), opened by the leader with every other fenced store: profiles, connectors and bindings, so a removal and its in-use check are one transaction.
- [x] `cedar` `profiles.cedar` with every §14.2 policy, plus `hosted.no_person_conversation`, which closes every creation path at `conversation.act`.
- [x] `service` Registry commands, `setProfile`, the turn-start check and the transfer check in the conversation service; the gateway only parses the wire.
- [x] `wire` Move `profile.*`, `connector.list/create/remove`, `conversation.setProfile` and the error values out of `pending-wire.json`.
- [x] `eval` `team-profile-lifecycle.ts` and `team-chat-profile-picker.ts` in `verification/eval/enterprise/stories/` replace `teamProfile` and `teamChatProfile`.
- [x] `consent` Connector credentials, the consent pages and `connector.authorize/revoke` ([team-connectors.md](team-connectors.md)).
- [ ] `relay` Installation tokens, relay admission per profile and `connector.use` at each call, with `teamConnectorsOnly`.

## Adversarial review

The contract kept bindings on the conversation row and profiles and
connectors in two registry documents. A removal would then read "is this
in use" from one store and write to another, so a bind landing between the
two leaves a chat bound to a profile that is gone. One store holds all three,
and each apply reads what it checks in the transaction that writes.

A new id is minted from the organization, the caller and the request id, so a retry of a
create after a lost answer finds its own row and is answered as a repeat,
not refused as a different change under the same request.

The authority review before the first push found that each registry
change asked Cedar on one read of the set and then applied at the revision
the client named, so a change could land on a profile Cedar never saw, and
a bind checked only that the profile existed. Both are now fenced to what
was decided on: a change whose revision is not the one read is answered
stale (or as its first result, for a retry) before Cedar is asked, and a
bind writes only while the profile still has the owner Cedar saw. A new id
is never taken from the client, so a removed profile's id is never reused.
Every registry change and `conversation.setProfile` holds the registry's
admission, so a membership change cannot land between the decision and
the write. A transfer checks the profile before it moves anything, so a
refusal leaves the chat where it was.

The first review round (Codex, then local code review and an independent
reviewer) found the same cause behind most findings: a check that held only
for the state it read. A retry was refused by a model check made against the
current catalogue before its kept answer was looked up, so every change
now asks the store first whether its request is already kept, and runs its
checks only for a new one. A kept request is the caller's own: its key and a
minted id include the principal, so one person's request id answers nothing
for another. On Postgres two changes could both pass the revision check, so every
registry write and every bind first takes one lock for the organization. A
create whose minted id already exists is refused rather than read as an edit.
The role Cedar sees is read from the admission hold, not before it. A bind
and an owner move live in two stores. The second round showed that undoing
bindings after a failed move cannot always restore them, so a transfer now
moves first and binds after, and a repeat of a transfer cut short finishes
it; it plans only over the chats it moves (a trashed chat stays where it
is). Forks and agent-made threads take their source's profile, under the
same owner lock, when Cedar lets the new owner use it; a failure fails the
creation, and its retry binds again. An edit names its approval mode, so a
rename never resets it.

The third round found the same rule missing in one more place: a retried
send was refused by the turn-start profile check before its kept submission
was looked up. A refused check now asks whether the conversation already
holds that submission, and lets a known one through to its replay. An
agent-made thread inherits inside the creation task, after it is counted,
so a dropped caller cannot skip either. An attach names a connector the
caller cannot read as not found, and a channel transfer asks about the
target owner before it plans any profile move.

## Verification

- `spec_tprof_002_turn_profile`, `spec_tprof_003_bind_usable`, `spec_tprof_004_registry_access`, `spec_tprof_006_conversation_create` in `crates/nessa-conversation/tests/conversation/team_profiles.rs`.
- `spec_tprof_003_bind_policy`, `spec_tprof_004_read_policy`, `spec_tprof_004_manage_policy`, `spec_tprof_006_every_creation_path`, `spec_tprof_007_attach_policy`, `spec_tprof_007_use_policy` in `crates/nessa-conversation-stores/tests/conversation/profiles_policy.rs`.
- `spec_tprof_005_revision_fence` in `crates/nessa-conversation/tests/conversation/team_profiles.rs`; `spec_tprof_005_store_rules`, `spec_tprof_005_profile_set_rules` in `crates/nessa-conversation-stores/tests/conversation/agent_profiles_store.rs` (the Postgres run of the same suite is `the_team_profile_store_holds_its_rules_on_postgres`).
- `spec_tprof_003_transfer_moves_then_binds`, `spec_tprof_005_replay_at_a_refreshed_revision`, `spec_tprof_003_inherit_profile`, `spec_tprof_005_replay_before_current_checks` in `crates/nessa-conversation/tests/conversation/team_profiles.rs`; `spec_tprof_005_concurrent_saves_sqlite` and `spec_tprof_005_concurrent_saves_postgres` in `crates/nessa-conversation-stores/tests/conversation/agent_profiles_store.rs`.
- Eval stories: `verification/eval/enterprise/stories/team-profile-lifecycle.ts` and `verification/eval/enterprise/stories/team-chat-profile-picker.ts`.
- Model rules checked by the state-models job's negative controls in `scripts/state-docs/probes/team-profile.mjs`.

### Profile binding request ordering

The gateway's profile-binding state owns both the current binding and the
recorded result of each accepted `conversation.setProfile` request. The
desktop supplies the intent, and the binding transaction decides the effect.

| Order at the binding store | Result |
| --- | --- |
| Request R binds A, its reply is lost, a teammate binds B, then R returns | Return R's recorded result and keep B. |
| R finds the requested profile already bound, a teammate binds B, then R returns | Return R's recorded no-op and keep B. |
| The composer reads an unbound chat, a teammate binds B, then the composer submits an implicit A | Record a no-op and keep B. |
| An implicit A arrives while the chat is unbound | Bind A. A subsequent explicit choice can replace it. |
| The caller reuses a recorded request ID with a different profile or binding condition | Refuse the conflicting request. |
| The desktop retries or sends a new message after the profile binding reply is lost | Reuse the picker action's request ID. A new send can use the same held ID. After each reply, read the binding from the gateway because the reply describes the original outcome. |
| The conversation refresh fails after a binding reply | Leave the binding unconfirmed in the window. The reply invalidates the previous read, and the next successful conversation read confirms the current binding. Once a bind was acknowledged, later reads target that conversation even before its first turn is published. |
| A new chat's channel read starts while a conversation binding read is pending | Keep the conversation read in flight. A channel list cannot say which profile the conversation is using. |
| The person picks a profile again, including the same profile | Send a new explicit binding request. A late reply can only clear its own pick. |
| A profile write and a chat deletion overlap | The conversation's mode lock orders the write before the tombstone, or the tombstone refuses the write. Chat erasure removes binding receipts. |
