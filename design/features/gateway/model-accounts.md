# Model accounts: which group pays for model requests

## User intent

An organization admin gives the organization, or one team, its own model
provider key (Anthropic for Claude, OpenAI for Codex), sees which providers
each group holds a key for, and removes a key. A team chat is billed to its
owning team's key when that team has one for the agent's provider, and to the
organization's key otherwise. The egress reads the key when it forwards a
request (P2-5a PR 1); this feature is the admin's side, `modelAccount.get`,
`modelAccount.setKey` and `modelAccount.clearKey`, and the payer rule the turn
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
- **MACC-004**: Only a live group of the caller's organization has an account (the root group is the organization's), and only an active admin who manages the gateway's credentials reads or changes one (Cedar `credential.manage`). A group that holds a key cannot be deleted, and `clearKey` takes any group id, so a key left behind by a crash for a deleted group can still be removed. A key is 1 to 512 visible ASCII characters and is never returned.
  Required scenarios: only-live-groups-and-well-formed-commands, members-are-refused, an-orphaned-key-of-a-deleted-team-is-cleared
- **MACC-005**: The payer of a team turn is the owning team when it has a key for the provider, otherwise the organization (`fallback: true`), otherwise none (`model_account_missing`). It never depends on who started the turn and never walks through a parent group. `fallsBackToOrganization` says a team lacks a key the organization holds.
  Required scenarios: payer-is-the-team-or-the-root, a-parent-key-never-pays-for-a-child-team, a-team-falls-back-only-for-a-key-the-organization-holds
- **MACC-006**: A message refused `model_account_missing` says "No model key" under it, not "Couldn't send", and where Settings has Teams it offers "Add a key", which opens Settings › Teams. Each team's page there (the top team is the organization) has a Model keys section, one row per provider the wire names (`ModelProviderName`), saying whether this group holds a key, as one `modelAccount.get` answers it, and, when that answer's `fallsBackToOrganization` is set, that the organization's key pays where the team has none. The window never works out who pays itself. Add or Replace sends the key once through `modelAccount.setKey` at the later of the revision last read and the one the window's last change answered, and says a refusal in words (the provider refused the key, did not answer, the keys changed); Remove sends `clearKey`; the section is read again after either. A member who follows "Add a key" is told on Settings › Teams that only an admin manages teams (the gateway refuses them `group.list` and `modelAccount.get` alike, both admin grants). A read that fails after a change says so and offers Try again rather than showing the keys as they were. The window keeps no key after its sheet closes.
  Required scenarios: no-key-says-where-to-add-one
  Tier: pr

## Plan

- [x] `model` ModelAccountKeys: per-organization lock, key before record, with negative controls for both.
- [x] `store` `ModelAccountStore` as a third document kind in the `team_profiles` store (local deployments have no `RegistryStore`).
- [x] `payer` `model_accounts::payer` with exhaustive tests over every key set of a root, a parent and a team.
- [x] `probe` `ModelGateway::probe` on both provider adapters; `ModelKeyWriter` on the local key file.
- [x] `wire` Move the three methods out of `pending-wire.json` with their handler; add `model_provider_unanswered`.
- [x] `admission` Use `payer` at turn admission and refuse `model_account_missing` (`design/features/gateway/team-turns.md`).
- [x] `window` Model keys on each team's page in Settings › Teams; the unsent row names a missing key and opens Teams (MACC-006).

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
