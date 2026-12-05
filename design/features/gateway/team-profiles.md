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
  Required scenarios: store-rules, profile-set-rules
- **TPROF-006**: A hosted gateway refuses, as `owner_required`, every way work would come to a person: a new chat, a new project and a transfer.
  Required scenarios: every-creation-path, conversation-create
- **TPROF-007**: Only a connector of the profile's team or of the organization is attached, and a turn uses a connector only while its profile attaches it; each forbid holds under a policy that permits everything.
  Required scenarios: attach-policy, use-policy

## Plan

- [x] `store` One fenced SQL store, `team_profiles` (SQLite locally, Postgres when shared), opened by the leader with every other fenced store: profiles, connectors and bindings, so a removal and its in-use check are one transaction.
- [x] `cedar` `profiles.cedar` with every §14.2 policy, plus `hosted.no_person_conversation`, which closes every creation path at `conversation.act`.
- [x] `service` Registry commands, `setProfile`, the turn-start check and the transfer check in the conversation service; the gateway only parses the wire.
- [x] `wire` Move `profile.*`, `connector.list/create/remove`, `conversation.setProfile` and the error values out of `pending-wire.json`.
- [x] `stress` `teamProfile`, and the group steps bind their chats to the group's profile.
- [ ] `consent` Connector credentials, the consent callback host, installation tokens, `connector.authorize/revoke`, relay admission per profile and `connector.use` at each call (second PR, with `connectorRefresh` and `teamConnectorsOnly`).

## Adversarial review

The contract kept bindings on the conversation row and profiles and
connectors in two registry documents. A removal would then read "is this
in use" from one store and write to another, so a bind landing between the
two leaves a chat bound to a profile that is gone. One store holds all three,
and each apply reads what it checks in the transaction that writes.

A new id is minted from the organization and the request id, so a retry of a
create after a lost answer finds its own row and is answered as a repeat,
not refused as a different change under the same request.

## Verification

- `spec_tprof_002_turn_profile`, `spec_tprof_003_bind_usable`, `spec_tprof_004_registry_access`, `spec_tprof_006_conversation_create` in `crates/nessa-conversation/tests/conversation/team_profiles.rs`.
- `spec_tprof_003_bind_policy`, `spec_tprof_004_read_policy`, `spec_tprof_004_manage_policy`, `spec_tprof_006_every_creation_path`, `spec_tprof_007_attach_policy`, `spec_tprof_007_use_policy` in `crates/nessa-conversation/tests/conversation/profiles_policy.rs`.
- `spec_tprof_005_store_rules`, `spec_tprof_005_profile_set_rules` in `crates/nessa-conversation/tests/conversation/agent_profiles_store.rs` (the Postgres run of the same suite is `the_team_profile_store_holds_its_rules_on_postgres`).
- Stress step `teamProfile`.
- Model rules checked by the state-models job's negative controls in `scripts/state-docs/probes/team-profile.mjs`.
