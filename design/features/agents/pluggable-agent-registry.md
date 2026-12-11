# Agents from the catalog

## User intent

Saurav, 2026-12-10, in the plan he pasted for using installed agent CLIs: after
the host runtimes and the catalog, agents become config-driven, so adding an
agent that speaks plain ACP is configuration, not a Nessa release. The plan
narrows that (approved with the plan, 2026-12-10): Claude, Codex, OpenCode,
Kiro and Antigravity stay compiled, because their differences are behaviour
(sign-in stores, presets, usage readers, sandbox kinds), and one data kind,
`standard-acp`, comes from the catalog's agent list, runs only after an admin
enables it on a host, and takes the plain value of every behaviour field.
Builds on [one descriptor per coding agent](agent-descriptors.md).

State pages: [agent registry](../../../docs/state/services/gateway/agent-runtimes/agent-registry.md),
[retired agent data](../../../docs/state/services/gateway/agent-runtimes/retired-agent-data.md).

## Domain rules

`AgentRegistry` is a member of `CatalogSnapshot`, published with it. `AgentId`
becomes a name-keyed slug; whether an agent is listed is the registry's answer.

### Registry snapshot and tolerance (P2a)

- **AGENT-030**: Every agent view in one answer comes from one snapshot and carries its `SnapshotId`.
  Required scenarios: one-snapshot
- **AGENT-031** [model]: An agent the current snapshot does not list gets no harness open and no turn; open and admission check under the catalog read guard, in the admission shape of HOSTRT-022.
  Model rules: gateway-agent-registry#NoOpenForUnlisted, gateway-agent-registry#RetiredGetsNothingNew
  Required scenarios: registry-retire-mid-turn
- **AGENT-032** [model]: A running turn keeps its driver through any publish.
  Model rules: gateway-agent-registry#LiveTurnKeepsItsDriver
- **AGENT-033**: A changed entry reaches the next harness open, never a running turn.
  Required scenarios: change-reaches-next-open
- **AGENT-034** [model]: Start and serving never fail because data names an unlisted agent; rows and folders are kept; names up to the identifier bound round-trip.
  Model rules: gateway-retired-agent-data#StartupNeverFails, gateway-retired-agent-data#RowsSurviveStart, gateway-retired-agent-data#RetiredAccountKept
  Required scenarios: long-name-round-trips, registry-restart-with-retired-agent
- **AGENT-035** [model]: Deleting a conversation of an unlisted agent owes its erasure; it is final only after erasing.
  Model rules: gateway-retired-agent-data#FinalMeansErased
  Required scenarios: registry-delete-owed
- **AGENT-040** [model]: A sign-in that finishes after its agent left the registry adds no account.
  Model rules: gateway-retired-agent-data#NoAccountForUnlisted
  Required scenarios: sign-in-across-retire

### Standard ACP agents (P2b)

- **AGENT-036**: A catalog agent entry is valid only as its validation table states; anything else refuses the publish and keeps the snapshot.
  Required scenarios: entry-table, program-with-slash-refused, behaviour-field-refused, environment-block-refused, unpriced-provider-refused
- **AGENT-037** [model]: A catalog agent runs on a host only while its enablement (`agents.setEnabled`, Cedar `runtime.manage`) matches its current launch digest.
  Model rules: gateway-agent-registry#NoOpenForUnlisted, gateway-agent-registry#RetiredGetsNothingNew
  Required scenarios: digest-change-disables, registry-standard-agent-runs
- **AGENT-038**: A standard agent is `ready` only after the generic probe reported signed in for the resolved program.
  Required scenarios: generic-probe-readiness
- **AGENT-039**: A standard agent is never placed in a team sandbox and never reaches sandbox egress.
  Required scenarios: no-sandbox-for-standard
- **AGENT-041**: An enabled agent's model and limits are configured values recorded at enablement; a catalog change never changes a conversation's fingerprint.
  Required scenarios: limits-are-configured

## Observations and assumptions

- AGENT-002 is kept: the fixture agent becomes a test catalog entry rather than a cargo feature (P2b).
- AGENT-005 is kept: a standard agent's environment is the shared variables only.
- Operator-written `standard-acp` entries in `config.json` are a later, separate change with the same validation and enablement.

## Verification

- AGENT-030: `spec_agent_030_one_snapshot` in `crates/nessa-gateway/src/product/agents_describe.rs` (a catalog listing Codex and Claude answers `agents.describe` with exactly those two, kind `compiled`, under the snapshot's id); `spec_agent_030_*` in `crates/nessa-types/tests/agents/registry.rs` (lookups answer only for listed agents).
- AGENT-031: `spec_agent_031_an_unlisted_agent_gets_no_wrapped_open` and `spec_agent_031_an_unlisted_agent_gets_no_direct_open` in `crates/nessa-server/tests/composition/host_adapter.rs` (a snapshot that retires the agent after its program resolved refuses `admit` and the session check with `agent_unavailable`, before any lease); `spec_agent_031_agents_list_offers_only_what_the_snapshot_lists` in `crates/nessa-server/tests/composition/local_auth.rs` (`agents.list` drops a configured agent the snapshot does not list and moves the default to one it does); `spec_agent_031_a_configured_bundled_program_gets_no_open_or_turn_once_unlisted` in `host_adapter.rs` (every agent's program is wrapped by one catalog-listing use); `spec_agent_031_a_warm_session_sends_no_prompt_once_its_agent_is_unlisted` in `crates/nessa-sdk/tests/infrastructure/acp/contracts/opencode.rs` (the worker checks before every `session/prompt`); model [agent registry](../../../docs/state/services/gateway/agent-runtimes/agent-registry.md) with controls `OpenChecksRegistry`, `AdmitChecksRegistry`, `GuardedStart`. In P2a every snapshot lists every compiled agent, so the eval scenario `registry-retire-mid-turn` arrives with the catalog agent list in P2b. The refusal is typed (P2b part 2a): `spec_agent_031_an_agent_no_longer_offered_is_agent_unavailable_wherever_it_was_noticed` in `crates/nessa-conversation/tests/conversation/error_code.rs` and `spec_agent_031_creation_refuses_an_agent_with_the_reason_its_source_gives` in `crates/nessa-conversation/tests/conversation/creation_commands.rs` (the conversation service never guesses: the catalog-owning source says which refusal); `spec_agent_031_only_a_listed_compiled_agent_is_not_configured_every_other_is_unavailable` in `crates/nessa-server/tests/composition/current_agent.rs` (only a compiled agent the snapshot lists is `agent_not_configured`; an unlisted compiled or catalog agent is `agent_unavailable`, answered by `resolve` and `resolve_for` from the snapshot they read; a listed catalog agent with no program is refused the same way in `resolve_standard`); the SDK tests assert `AgentError::AgentUnavailable` at spawn admission, the session check and the turn check (`spec_agent_031_an_unlisted_agent_opens_no_session_whichever_check_notices`), and that it is saved and read back as itself (`spec_agent_031_a_saved_agent_unavailable_reads_back_as_itself`); an opening refused that way fails its attachment with `AttachmentFailureCode::AgentUnavailable` (wire `ConversationStartupFailureCode` `agent_unavailable`), so a later command on that conversation is answered `agent_unavailable` too, not `agent_operation_failed` (`spec_agent_031_an_opening_refused_as_not_offered_fails_its_attachment_as_such` in `crates/nessa-sdk/tests/application/agent_execution/agents/initialization.rs`, `spec_agent_031_a_saved_attachment_refused_as_not_offered_reads_back_as_itself` in `stored_golden.rs`, the mapping in `error_code.rs`); a warm harness built for a launch that is no longer offered is parked by the next parking sweep once idle, and the next message opens the launch enabled then (`spec_agent_031_a_harness_whose_launch_is_no_longer_offered_is_ended_once_idle` in `crates/nessa-conversation/tests/conversation/parking.rs`, `AgentProvider::offered` asserted in the SDK opencode contract test, model rule `SweptHarnessIsOffered` with control `SweepEndsStale`, eval `registry-digest-change` sends on the same chat after the new launch is enabled); eval `registry-digest-change` asserts `agent_unavailable` for a chat opened on a retired catalog agent.
- AGENT-033: `spec_agent_033_change_reaches_next_open` in `host_adapter.rs` (a running process is untouched by a retire; the next open is refused, and admitted again once a snapshot lists the agent).
- AGENT-034: `spec_agent_034_long_name_round_trips` in `crates/nessa-conversation/tests/conversation/store_acquisition.rs` (32-byte names read back; the store read only 22 before); `spec_agent_034_a_start_keeps_rows_and_folders_naming_an_unlisted_or_unreadable_agent` in `crates/nessa-gateway/src/agents/infrastructure/accounts/tests.rs` (start failed on such a row before) and `spec_agent_034_a_retired_agents_rows_and_folders_survive_start` in `crates/nessa-gateway/src/agents/application/accounts/tests.rs`; eval story `registry-restart-with-retired-agent` (kills the gateway, plants an account row and folder naming `retired-agent`, restarts: the gateway serves, lists neither, and keeps both).
- AGENT-035: `spec_agent_035_erasure_of_an_unlisted_agent_stays_owed` in `crates/nessa-conversation/tests/conversation/deletion.rs` (a record now names its agent by slug, so the lookup answers `AgentNotConfigured` and the erasure stays owed, where an agent the build had no adapter for read as no agent and was answered the final `NoHandler`; it is asked once a driver is registered). The eval scenario `registry-delete-owed` needs an agent that can leave the registry, so it arrives in P2b.
- AGENT-036: `spec_agent_036_entry_table`, `spec_agent_036_program_with_slash_refused`, `spec_agent_036_behaviour_field_refused`, `spec_agent_036_environment_block_refused`, `spec_agent_036_unpriced_provider_refused` and `spec_agent_036_an_invalid_layer_keeps_the_snapshot` in `crates/nessa-catalog/tests/agents.rs` (each field of the table, and an invalid layer is audited as refused while the snapshot stays); `spec_agent_036_a_catalog_agent_asks_and_runs_only_its_own_models` and `spec_agent_036_the_harness_must_be_the_one_the_entry_names` in `crates/nessa-sdk/tests/infrastructure/acp/vendors/standard.rs` (the `standard` driver offers Ask alone, refuses another provider's model, and refuses an `initialize` whose `agentInfo.name` is not the entry's `harness`). As built, a model needs prices only when its provider reaches model egress: a standard agent never does (AGENT-039), so its models are refused only for a missing model, not a missing price.
- AGENT-037: `spec_agent_037_listed_only_while_enabled_for_its_digest`, `spec_agent_037_digest_change_disables`, `spec_agent_037_a_retired_entry_leaves_the_listing_and_its_enablement_can_be_withdrawn`, `spec_agent_037_an_enable_names_the_launch_it_approves`, `spec_agent_037_the_program_is_found_only_by_the_name_the_admin_sees`, `spec_agent_037_the_digest_does_not_depend_on_key_order`, `spec_agent_036_launch_text_hides_nothing` (also refuses a bundled band and a hidden probe argument), `spec_agent_037_the_enablement_file_keeps_each_agent_once_within_the_caps`, `spec_agent_037_an_unreadable_store_refuses_every_change`, `spec_agent_036_a_key_given_twice_is_refused` and `spec_agent_037_an_unsaved_enablement_changes_nothing` (audited applied, then refused) in `crates/nessa-catalog/tests/agents.rs`; `spec_agent_037_disabling_names_the_launch_it_withdraws` in `crates/nessa-catalog/tests/agents.rs`; `spec_agent_037_a_hot_enabled_catalog_agent_is_found_and_never_runs_a_pin` in `crates/nessa-gateway/tests/agents/local_host_runtimes.rs` (an agent a publish lists is looked for, and its admission refuses a pin); `spec_agent_037_a_launch_runs_only_while_its_digest_is_enabled` in `crates/nessa-server/tests/composition/host_adapter.rs` (a launch is built with the digest it was enabled at; open and every turn check that digest against the snapshot, so a harness built for an earlier launch is refused even after the new one is enabled); `spec_agent_037_*` in `crates/nessa-gateway/src/agents/application/enablement.rs` and `crates/nessa-gateway/src/agents/infrastructure/enablement_audit.rs` (every attempt recorded with its outcome, applied or refused; a retry after an applied attempt answered as it was, after a refused one run again; a reused request id or an attempt with no outcome refused; an enable naming a moved launch refused); `spec_runupd_001_only_an_admin_reaches_the_runtime_commands` in `crates/nessa-gateway/src/product/socket.rs` (`agents.setEnabled` is `runtime.manage`); `an_agent_listed_after_start_has_its_default_before_it_is_read` in `crates/nessa-gateway/src/agents/application/accounts/tests.rs` (an agent a publish adds gets its default account before a launch or a listing reads it); eval stories `registry-standard-agent-runs` (a catalog layer offers quokka with its launch, a path pin for it is refused, it is not listed until an admin enables that launch by digest, then a chat runs a turn on it) and `registry-digest-change` (a changed program disables it and its turn fails; enabling with the old digest is refused `launch_changed`; enabling the new launch runs again; a retired entry leaves the description and the listing). Model [agent registry](../../../docs/state/services/gateway/agent-runtimes/agent-registry.md) with control `DigestGatesListing`.
- AGENT-039: `spec_agent_039_a_standard_catalog_agent_is_never_placed_in_a_team_sandbox` in `crates/nessa-gateway/tests/sandbox_runner/runs.rs` (the lease is refused `AgentUnavailable` before any wake) and `spec_agent_039_only_compiled_agents_have_a_sandbox_launch` in `crates/nessa-agent-launch/tests/launch.rs` (no data entry has a sandbox kind, so none reaches sandbox egress).
- AGENT-041: `spec_agent_041_limits_are_configured` in `crates/nessa-catalog/tests/agents.rs` (the enablement records the model and limits; a later catalog change to the model's limits leaves them).
- AGENT-040: `spec_agent_040_sign_in_across_retire` in `crates/nessa-gateway/src/agents/application/accounts/tests.rs` (after a publish retires the agent, a new add answers `agent_unavailable` and makes no folder, while a retry of an add that already committed answers the account it made; `add` holds the catalog read guard for its whole run, so a publish cannot land inside one).
