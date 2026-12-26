# Model accounts: which group pays for model requests

## User intent

An organization admin gives the organization, or one team, its own model
provider key (Anthropic for Claude, OpenAI for Codex), sees which providers
each group holds a key for, and removes a key. A team chat is billed to its
owning team's key when that team has one for the agent's provider, and to the
organization's key otherwise. The egress reads the key when it forwards a
request (P2-5a PR 1); this feature is the admin's side, `modelKeys.list`,
`modelKeys.set` and `modelKeys.delete`, and the payer rule the turn
admission uses (next PR).

The key change order is the ModelAccountKeys model
(`docs/state/services/gateway/model-account-keys.md`). The contract is
`docs/design/logical-gateway/enterprise-contracts.md` §2.2 and §15.

## Requirements

- **MACC-001** [model]: A key change applies only at the revision the admin read. The key is written or deleted before the change and its request are committed, under one lock for all key changes, and a commit that fails puts back the key it found, so the key the egress reads is the last change answered and a provider is listed exactly when its key is there. A `requestId` names one command, key included: its retry answers its first result with `applied: false`, and the same id with another key is refused.
  Model rules: gateway-model-account-keys#KeyIsLastAnswer, gateway-model-account-keys#FlagMeansKey
  Required scenarios: set-read-and-clear-a-team-key, a-failed-commit-puts-the-key-back
- **MACC-002**: The model accounts are one document per organization in the leader's fenced `team_profiles` store, beside profiles and connectors; every change moves its revision, and a new leader reads what the last one committed.
  Required scenarios: account-store-sqlite, account-store-postgres
- **MACC-003**: A key is probed once with its provider before anything is saved. A key the provider refuses (401, or 403 from Anthropic) is refused `model_key_rejected`; no answer, or any other answer, is refused `model_provider_unanswered`. Neither writes a key or moves the revision.
  Required scenarios: a-key-the-provider-refuses-is-not-saved, a-key-probe-reads-only-the-answer-status
- **MACC-004**: Only a live group of the caller's organization has an account (the root group is the organization's), and only an active admin who holds `account.manage` reads or changes one. A group that holds a key cannot be deleted, and `clearKey` takes any group id, so a key left behind by a crash for a deleted group can still be removed. A key is 1 to 512 visible ASCII characters and is never returned.
  Required scenarios: only-live-groups-and-well-formed-commands, members-are-refused, an-orphaned-key-of-a-deleted-team-is-cleared
- **MACC-005**: The payer of a team turn is the owning team when it has a key for the provider, otherwise the organization (`fallback: true`), otherwise none (`model_account_missing`). It never depends on who started the turn and never walks through a parent group. `fallsBackToOrganization` says a team lacks a key the organization holds.
  Required scenarios: payer-is-the-team-or-the-root, a-parent-key-never-pays-for-a-child-team, a-team-falls-back-only-for-a-key-the-organization-holds
- **MACC-006**: A message refused `model_account_missing` says "No model key" under it, not "Couldn't send", and where Settings has Teams it offers "Add a key", which opens Settings › Organization. That page and each team's page in Settings › Teams have a Model keys section, one row per provider the wire names (`ModelProviderName`), saying whether this group holds a key, as one `modelKeys.list` answers it, and, when that answer's `fallsBackToOrganization` is set, that the organization's key pays where the team has none. The window never works out who pays itself. Add or Replace sends the key once through `modelKeys.set` at the later of the revision last read and the one the window's last change answered, and says a refusal in words (the provider refused the key, did not answer, the keys changed); Remove sends `clearKey`; the section is read again after either. A member who follows "Add a key" is told there that only an admin can see this (the gateway refuses them `groups.list` and `modelKeys.list` alike, both admin grants). A read that fails after a change says so and offers Try again rather than showing the keys as they were. The window keeps no key after its sheet closes.
  Required scenarios: no-key-says-where-to-add-one
  Tier: pr
- **MACC-007**: Which models a key has is what its provider answers for that key (`ModelGateway::models`), read through one cache per organization, paying group and provider (`KeyModelLists`) that forgets a list when the key changes, keeps a list 15 minutes and a failed read one minute, and never asks twice at once for one key. A list hides a model only when it is whole: no answer, a refusal, an answer cut short, an empty list, or a list that names none of the provider's catalogued models leaves every catalogued model in place. A dated release (`gpt-5.5-2026-04-23`) names the same model as its undated ID. A `providerIds` name (CATALOG-035) does not count, since a team turn is sent under the catalog ID.
  Required scenarios: only-a-whole-answered-list-says-which-models-a-key-has, one-list-per-key
- **MACC-008**: A person is never offered a model the paying key lacks. `agentProfiles.list` for a chat or a project leaves out each profile whose model the payer's key (MACC-005) does not list, and each one no turn could run at all: its agent is not configured, or its model is no longer in the catalog or has no price, so every client's profile picker follows it with no rule of its own. For a group it returns every profile, so an admin can repair one, and `models`, the priced models a profile there may name; `agentProfiles.save` refuses any other as `profile_model_unknown`. A model a person's `override.json` adds is never hidden, and with no key at all every priced model is named, since MACC-006 already says what is missing. Settings offers `models` alone, says which profile's model is not available, and opens such a profile with no model chosen. A team's project offers no model and no agent per step of its own in its settings, since its chats follow profiles; `projects.setDefaults` refuses a model the team's key lacks.
  Required scenarios: a-profile-whose-model-the-key-lacks-is-not-offered-to-a-chat, the-profile-editor-offers-the-keys-models, a-team-projects-model-is-one-its-key-has, a-team-project-offers-no-model
  Tier: pr
- **MACC-009**: A message in a team chat on a model the paying key lacks is refused `model_not_offered_by_provider` before its turn is saved or its agent is asked. The check runs on the profile the turn would use and again, with the owner held (TTURN-002), on the model the chat really runs; a chat is not moved to a profile whose model is missing. Each refusal writes a record under `audit/model-offer` naming the agent, provider, model, catalog snapshot, payer, chat, and who asked (a shared chat's sender by name; a device sending under a grant as the person who gave it, with the grant kept in that chat's use record); if the record cannot be written, the message fails instead. A retry of a message already saved is answered as before. A scheduled message ends refused, and the turn that tells an agent its command finished stays saved for the gateway's next start, so neither is asked again and again. The desktop says "Model not available" and opens the profile menu. The person's own account list (CATALOG-018, CATALOG-036) never decides whether a team chat's model is offered, how its launch names the model, or what its launch knows of it: another key pays for those requests. Whether an image may be attached is still read from the gateway's one model listing.
  Required scenarios: a-turn-on-a-model-the-key-lacks-is-refused-before-anything-is-sent, a-model-that-leaves-the-key-after-the-first-check-is-still-refused, a-send-that-names-the-missing-model-is-refused-as-not-offered, a-send-that-names-no-model-is-refused-with-who-asked-every-time, a-retry-of-a-saved-message-is-answered-after-its-model-left-the-key, a-finished-commands-refused-turn-waits-for-the-next-start, a-scheduled-message-on-a-model-the-key-lacks-is-settled-as-refused, a-team-chats-agent-never-asks-the-persons-own-account, a-key-that-lacks-a-model
  Tier: pr

## Plan

- [x] `model` ModelAccountKeys: per-organization lock, key before record, with negative controls for both.
- [x] `store` `ModelAccountStore` as a third document kind in the `team_profiles` store (local deployments have no `RegistryStore`).
- [x] `payer` `model_accounts::payer` with exhaustive tests over every key set of a root, a parent and a team.
- [x] `probe` `ModelGateway::probe` on both provider adapters; `ModelKeyWriter` on the local key file.
- [x] `wire` Move the three methods out of `pending-wire.json` with their handler; add `model_provider_unanswered`.
- [x] `admission` Use `payer` at turn admission and refuse `model_account_missing` (`design/features/gateway/team-turns.md`).
- [x] `window` Model keys on Settings › Organization and each team's page; the unsent row names a missing key and opens Organization (MACC-006).
- [x] `models` The key's own model list decides which profiles and models are offered, and refuses a turn before it is saved (MACC-007, MACC-008, MACC-009).

## Adversarial review

Local review rounds (Codex out of quota): `/code-review high` and an
independent reviewer.

Round 1. The structural cause: "group G has a key for provider P" lives in two
stores (the key file and the account document) joined only by write order and
a lock, so every failure that is not a crash, and every group lifecycle event,
could open a gap. Fixed: a commit that does not commit puts the key it found
back (added to the model as `Fail`, with a negative control); a group holding a
key cannot be deleted, and a set checks the group again under the registry's
admission hold; `fallsBackToOrganization` only when the organization holds the
key; the request fingerprint binds organization, group and provider; OpenAI 403
accepts. Kept as designed: the schema CHECK changes in place (no release
carried the store; no version bumps); a crash leftover waits for a retry (the
model's `leftover`); key changes reach an audit record with P2-3's `AuditSink`;
the keys are rows of the deployment secrets store (DSEC-007), written by the
leader and read by the egress process; one key lock serves every organization.

Round 2. No P1. Fixed: an `apply` error reads the request record again and
puts the key back only when the request is not recorded; a failed put-back is
modelled (`Fail` sets `leftover`); `clearKey` takes a deleted group's id; the
fingerprint hashes the provider's name, not its enum position; the key file's
folder is synced after the rename; model account routes no longer depend on
the ledger's place. Kept: key copies in memory beyond the file bytes are not
zeroized (the gateway is the key's only reader until `SecretStore`).

## Verification

- `spec_macc_001_set_read_and_clear_a_team_key`, `spec_macc_001_a_failed_commit_puts_the_key_back`, `spec_macc_003_a_key_the_provider_refuses_is_not_saved`, `spec_macc_004_only_live_groups_and_well_formed_commands`, `spec_macc_004_members_are_refused`, `spec_macc_004_an_orphaned_key_of_a_deleted_team_is_cleared` in `crates/nessa-gateway/tests/product/model_accounts.rs`.
- `spec_macc_002_account_store_sqlite`, `spec_macc_002_account_store_postgres` in `crates/nessa-conversation-stores/tests/conversation/agent_profiles_store.rs`.
- `spec_macc_005_payer_is_the_team_or_the_root`, `spec_macc_005_a_parent_key_never_pays_for_a_child_team`, `spec_macc_005_a_team_falls_back_only_for_a_key_the_organization_holds` in `crates/nessa-conversation/tests/conversation/model_accounts.rs`.
- `spec_macc_003_a_key_probe_reads_only_the_answer_status`, `the_key_file_keeps_each_key_until_it_is_cleared` in `crates/nessa-model-egress/tests/gateways.rs`.
- Model `gateway-model-account-keys` with probes in `scripts/state-docs/probes/model-account-keys.mjs`.
- Eval story `verification/eval/enterprise/stories/model-account-keys-lifecycle.ts`.
- `verification/eval/enterprise/stories/model-keys-missing.ts` (MACC-006 `no-key-says-where-to-add-one`: a message in an organization-owned project with no key shows "No model key", saves no turn, and "Add a key" opens the organization's page with no OpenAI key listed). The section's transitions: `src/desktop/teams/model/model-keys.test.ts` (every state reachable in six steps); its refusals and rows: `src/desktop/teams/ui/model-keys-section.test.tsx`.
- `spec_macc_007_only_a_whole_answered_list_says_which_models_a_key_has` in `crates/nessa-model-egress/tests/gateways.rs`; the cache's `spec_macc_007_*` in `crates/nessa-model-egress/tests/key_models.rs`.
- `spec_macc_008_a_profile_whose_model_the_key_lacks_is_not_offered_to_a_chat`, `spec_macc_009_a_turn_on_a_model_the_key_lacks_is_refused_before_anything_is_sent`, `spec_macc_009_a_model_that_leaves_the_key_after_the_first_check_is_still_refused`, `spec_macc_009_a_send_that_names_the_missing_model_is_refused_as_not_offered` in `crates/nessa-conversation/tests/conversation/team_profiles.rs`; the composed list and its audit record in `crates/nessa-server/tests/composition/team_models.rs`.
- `crates/nessa-conversation/tests/conversation/team_models.rs`: the sender's name, a retry, a finished command's turn, a team project's model, and that no team chat asks the person's own account. `spec_macc_009_a_scheduled_message_on_a_model_the_key_lacks_is_settled_as_refused` in `scheduled_messages.rs` beside it checks how the refusal settles.
- MACC-008 `a-team-project-offers-no-model`: `src/desktop/workspace/ui/channel-settings/channel-settings.test.tsx`.
- MACC-008 `the-profile-editor-offers-the-keys-models`: `src/desktop/settings/adapters/teams-gateway.test.ts`, with the draft in `src/desktop/teams/model/team-profiles.test.ts`.
- `verification/eval/enterprise/stories/team-key-lacks-a-model.ts` (MACC-009 `a-key-that-lacks-a-model`): a window's profile menu, editor and send against a provider that lists some models.
