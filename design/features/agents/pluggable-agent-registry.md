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
- **AGENT-037**: A catalog agent runs on a host only while its enablement (`agents.setEnabled`, Cedar `runtime.manage`) matches its current launch digest.
  Required scenarios: digest-change-disables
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
- AGENT-031: `spec_agent_031_an_unlisted_agent_gets_no_wrapped_open` and `spec_agent_031_an_unlisted_agent_gets_no_direct_open` in `crates/nessa-server/tests/composition/host_adapter.rs` (a snapshot that retires the agent after its program resolved refuses `admit` and the session check with `agent_unavailable`, before any lease); `spec_agent_031_agents_list_offers_only_what_the_snapshot_lists` in `crates/nessa-server/tests/composition/local_auth.rs` (`agents.list` drops a configured agent the snapshot does not list and moves the default to one it does); `spec_agent_031_a_configured_bundled_program_gets_no_open_or_turn_once_unlisted` in `host_adapter.rs` (every agent's program is wrapped by one catalog-listing use); `spec_agent_031_a_warm_session_sends_no_prompt_once_its_agent_is_unlisted` in `crates/nessa-sdk/tests/infrastructure/acp/contracts/opencode.rs` (the worker checks before every `session/prompt`); model [agent registry](../../../docs/state/services/gateway/agent-runtimes/agent-registry.md) with controls `OpenChecksRegistry`, `AdmitChecksRegistry`, `GuardedStart`. In P2a every snapshot lists every compiled agent, so the eval scenario `registry-retire-mid-turn` arrives with the catalog agent list in P2b.
- AGENT-033: `spec_agent_033_change_reaches_next_open` in `host_adapter.rs` (a running process is untouched by a retire; the next open is refused, and admitted again once a snapshot lists the agent).
- AGENT-034: `spec_agent_034_long_name_round_trips` in `crates/nessa-conversation/tests/conversation/store_acquisition.rs` (32-byte names read back; the store read only 22 before); `spec_agent_034_a_start_keeps_rows_and_folders_naming_an_unlisted_or_unreadable_agent` in `crates/nessa-gateway/src/agents/infrastructure/accounts/tests.rs` (start failed on such a row before) and `spec_agent_034_a_retired_agents_rows_and_folders_survive_start` in `crates/nessa-gateway/src/agents/application/accounts/tests.rs`; eval story `registry-restart-with-retired-agent` (kills the gateway, plants an account row and folder naming `retired-agent`, restarts: the gateway serves, lists neither, and keeps both).
- AGENT-035: `spec_agent_035_erasure_of_an_unlisted_agent_stays_owed` in `crates/nessa-conversation/tests/conversation/deletion.rs` (a record now names its agent by slug, so the lookup answers `AgentNotConfigured` and the erasure stays owed, where an agent the build had no adapter for read as no agent and was answered the final `NoHandler`; it is asked once a driver is registered). The eval scenario `registry-delete-owed` needs an agent that can leave the registry, so it arrives in P2b.
- AGENT-040: `spec_agent_040_sign_in_across_retire` in `crates/nessa-gateway/src/agents/application/accounts/tests.rs` (after a publish retires the agent, a new add answers `agent_unavailable` and makes no folder, while a retry of an add that already committed answers the account it made; `add` holds the catalog read guard for its whole run, so a publish cannot land inside one).
