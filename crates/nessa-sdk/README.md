# Nessa SDK

The first implemented slice of [ADR 0008](../../docs/adr/todo/0008-agent-client-api.md)
includes the public Agent entry point, session storage, hooks, queueing/steering,
idempotent retries, model metadata, and effective capability snapshots. Three local
ACP adapters implement the execution provider port, one each for Claude, Codex
and Opencode, over one shared runtime. See the [execution guides](docs/agent_execution/README.md) for lifecycle, permissions,
prompts, and transport; the [Claude guide](docs/claude-acp.md) covers provider setup
and verified native limits, and the [Codex guide](docs/codex-acp.md) and
[Opencode guide](docs/opencode-acp.md) cover what is each of those providers'
own.
Shared conversation coordination and its durable event stream, harness settings
readers, and gateway/UI integration remain future work; local session snapshots
are already implemented.

## Outside examples

[examples/outside](examples/outside) and [examples/outside-server](examples/outside-server)
are Cargo projects of their own, outside the workspace. They use nessa-sdk the way
somebody else would: by path, with none of our other crates and the features a plain
dependency turns on. `just outside-example` builds and runs both, and prints how many
crates the first one built from nothing and how long that took. CI does the same for
every change that reaches nessa-sdk. They take their versions from the workspace's
`Cargo.lock`, so they keep no lock file.

The first starts an agent through `AgentBuilder`, asks it two things, allows the file
it wants to write, and closes it. In CI the agent is a scripted one, so it costs
nothing. With Claude's own program it is a real conversation:

```sh
cargo run --manifest-path crates/nessa-sdk/examples/outside/Cargo.toml -- claude-agent-acp ./records
```

The second is a small HTTP server that keeps many sessions, lets another request
answer a review, and continues its sessions after a restart. Its requests and limits
are in [its plan](../../design/features/agents/outside-server.md):

```sh
export OUTSIDE_SERVER_KEY=$(openssl rand -hex 16)
cargo run --manifest-path crates/nessa-sdk/examples/outside-server/Cargo.toml -- claude-agent-acp ./records 8080
curl -N -X PUT -H "Authorization: Bearer $OUTSIDE_SERVER_KEY" \
  --data "Say hello" http://127.0.0.1:8080/sessions/main/messages/first
```

## Start an agent

`AgentBuilder::new(Claude::at("claude-agent-acp"), folder)` needs nothing more.
Know three of its defaults:

- **Nothing is audited.** `audit(sink)` keeps a record of every message, answer and close.
- Sessions are in memory and gone with the process. `sessions(store)` keeps them, and
  you shut that store down after you closed the agent.
- The agent asks before it changes a file.

`Claude` runs on macOS and Linux.

Claude can't run shell commands this way: its own shell is refused, because nothing
here could stop what a command leaves running ([Claude guide](docs/claude-acp.md)).

`send` gives a `Turn`. Its `next()` gives what the agent says, does and asks, and
`result()` how it ended. Answer what it asks with `agent.reviews()`. A failed call
says with `applied()` whether it may have happened all the same. The
[agent API plan](../../design/features/agents/agent-api.md) has the rules.

## Names

What a program needs to run an agent is at the root: `AgentBuilder`, `Claude`,
`Agent`, `Turn`, `Reviews`, `Close` and their errors. The topics, such as
`nessa_sdk::sessions` and `nessa_sdk::permissions`, are for a host that brings parts
of its own, like our server. Each joins what the crates behind nessa-sdk say about
it, so you never need to know which of them holds a name. Everything our own crates
use from those crates is offered here: `node scripts/check-architecture.mjs` refuses
a name that isn't. `nessa_sdk::agents::Agent` is the engine's older entry point. It
goes once our server uses the one at the root.

## Cargo features

The rules and the engine are always there. Each adapter is a feature of its own.
All three are on unless you say `default-features = false`.

| Feature | Brings |
| --- | --- |
| `acp` | Agent programs over the Agent Client Protocol: `acp`, `harness_process` and `workspace_paths`. |
| `mcp` | The MCP client: `mcp`. |
| `sessions` | Saved sessions in SQLite files or in memory: `session_storage`. |
| `postgres` | Saved sessions in Postgres. Turns on `sessions`. |

`test-support` is for our own tests. A store of your own implements the
traits in `nessa-agent-ports` and needs none of these. `pnpm sdk:features:check` compiles the crate with
none, with each alone, and the examples that need none.

## Model data

[catalog/models.json](../../catalog/models.json) is the single catalog, checked against official
provider documentation on **2026-09-29**. It contains the current general-purpose
OpenAI lineup (GPT-6 Astra, GPT-5.6 Sol, Terra, Luna) and Anthropic lineup (Claude
Fable 5.1, Opus 5, Sonnet 5, Haiku 4.5). Each entry links its source. The lineup is
selected from the [OpenAI catalog](https://developers.openai.com/api/docs/models)
and [Claude catalog](https://platform.claude.com/docs/en/models/overview).

OpenAI is the provider key for the models behind ChatGPT; Anthropic is the provider
key for Claude. IDs are exact API model IDs. ChatGPT/Claude subscription access,
ACP harness availability, and permissions are not inferred from this data. Older
generations, convenience aliases, and specialized image/audio/embedding models
are excluded. Haiku 4.5 remains the latest Haiku despite its older release date.

`imageInput` is the one place image limits live: accepted media types, the largest
single image as base64 text, the longest edge accepted at all, the lower edge
ceiling a provider applies once a request holds many images (a conversation
resends its earlier ones, so a long one reaches it), and the long edge the model
actually sees. Each figure is the strictest published across the platforms
serving the model: Claude's come from the
[vision guide](https://platform.claude.com/docs/en/build-with-claude/vision),
where Amazon Bedrock and Google Cloud accept 5 MB where the direct API accepts
10 MB. Whatever prepares an image for a model reads these and carries no numbers
of its own. A model that lists image input without recorded limits, as the OpenAI
entries do today, is offered no images: nothing could prepare one for it.

Entries expose identity, display name, input/output modalities, tool use,
reasoning, fast mode, context window, standard maximum output, knowledge cutoff,
and documentation URL. Required features are booleans, including explicit false
values. Tool-mediated image generation does not mean native image output.

`reasoning` is required. It is `null` for a model that does not reason, and
otherwise `{ "effortLevels": [...] }`: the effort levels the provider publishes,
least effort first, in its own names and order (`none` through `max` for the
GPT-5.6 models, `low` through `max` with `xhigh` for Claude). The list is empty
where the model reasons but no level is recorded: Haiku 4.5 takes a thinking
budget rather than a level, MiniMax M3 only turns thinking on or off, and the
OpenCode Zen free models publish nothing about it. Levels are never mapped onto
another provider's; that belongs to whatever shows them
([ADR 302](../../docs/adr/todo/302-catalogue-reasoning-options.md)). `fastMode`
records whether the provider publishes a faster output mode for the model. It
is speed, not a reasoning level.

Sources for these two fields, beyond each entry's own page:
- Claude's levels come from the
  [effort guide](https://platform.claude.com/docs/en/build-with-claude/effort),
  and its Fast models from the
  [fast mode guide](https://platform.claude.com/docs/en/build-with-claude/fast-mode),
  which names Opus 5 alone among these.
- OpenAI's levels come from each model's page and the
  [reasoning guide](https://developers.openai.com/api/docs/guides/reasoning).
  Rechecked 2026-10-08 (#312), effort levels only: the guide's effort values
  are `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, and `max`, and it
  says GPT-6 Astra rejects `none`. The model pages publish Astra as `low`
  through `max`, and GPT-5.6 Sol, Terra, and Luna as `none` through `max`.
  None of those pages lists `ultra`. A captured codex-acp 1.12 session for
  Sol advertises `ultra` and omits `none`; that is the agent's narrowing, not
  a change to these levels. That pass did not move `verifiedOn`: it did not
  recheck the Anthropic entries, the other OpenAI fields, or the rest of the
  catalog.
- The OpenAI [fast mode guide](https://developers.openai.com/api/docs/guides/fast-mode)
  defers to the [pricing page](https://developers.openai.com/api/docs/pricing)
  for supported models. Its Fast table lists all four OpenAI entries.
Knowledge cutoffs retain the precision each provider publishes. Token limits are
descriptive model ceilings. `maxContextWindowTokens` is not a runtime default.
Codex can configure its context window through local config/user settings; a
future binding must keep that configured value separate and restrict the effective
window to the model ceiling. This metadata slice does not read those settings.
For budgeting, the context window is not a maximum input allowance,
and reasoning/output share the provider's applicable budgets. Account quotas,
pricing, API request options, and beta/batch extensions are outside this catalog.

## Load and inspect

From the repository root:

```sh
cargo run -p nessa-sdk --example models -- catalog/models.json
cargo run -p nessa-sdk --example models -- catalog/models.json openai gpt-6-astra
pnpm sdk:test
```

The example writes JSON to standard output, either the catalog or one exact
provider/model entry. Diagnostics use tracing on standard error, so output can be
piped directly to a JSON reader.
It needs no credentials and performs no provider requests.

Host composition opens its selected file and calls
`models::load_catalog(reader)` once at startup. Pass the
resulting `models::ModelCatalog` by ownership or `Arc` to
consumers. Applications can import typed DTOs with `ModelCatalog::from_metadata`, or inject
a validated domain `model_metadata::aggregates::Catalog` into `ModelCatalog::new`. All construction paths
pass through the same domain invariants. The SDK neither
chooses a filesystem path nor embeds a second copy or a fallback catalog.

The domain catalog exposes immutable borrowed entities. The application returns
owned DTO projections in file order through `models()` and exact selection through
`select(provider, model_id)`; changing a DTO cannot mutate the catalog. Invalid JSON, missing or
unknown fields, malformed data, impossible limits, and duplicate provider/model
keys fail loading. Missing selection reports an error asking for an entry to be
added. Each application has its own snapshot. Edit the file and restart its
consumer to update data; there is no watcher, resolver service, or discovery.

## Effective capabilities

`models::EffectiveCapabilities::new`
accepts a selected `ModelMetadata`, typed `BindingRestrictions` (declared features
and token ceilings), and configured `TokenLimits`. Reuse the validated model from
the domain catalog; a selected application metadata DTO can also be mapped through
`ModelMetadata::try_from`.

The factory intersects model and binding input/output modalities, tool use,
reasoning, and fast mode. A binding can remove support but cannot enable a
model-false feature. The model's effort levels stay in the snapshot
(`effort_levels()`) only while reasoning does. The Claude and Codex bindings
run reasoning and send an effort level; the OpenCode binding does not. No
binding sends fast mode, so every binding declares it unsupported. No shared input or output modality is a setup error. Explicit configured
context/output limits above either ceiling fail with `ConfiguredLimitExceeded`;
valid smaller limits are retained exactly. The snapshot owns its model identity,
features, and limits independently of other selections.

For a model already selected from the catalog:

```rust
use nessa_sdk::models::{
    BindingRestrictions, CapabilityRequirement, EffectiveCapabilities, EffectiveCapabilitiesDto,
    Modalities, Modality, ModelFeatures,
};
use nessa_sdk::values::TokenLimits;

// `model` is a borrowed ModelMetadata. These limits must fit that model.
let text = Modalities::new(true, false, false)?;
let binding = BindingRestrictions::new(
    ModelFeatures::new(text, text, true, false, false),
    TokenLimits::new(100_000, 16_000)?,
);
let snapshot = EffectiveCapabilities::new(
    model, binding, TokenLimits::new(80_000, 8_000)?,
)?;
snapshot.validate(&[CapabilityRequirement::Input(Modality::Text)], 12_000, 4_000)?;
let view = EffectiveCapabilitiesDto::from(&snapshot);
```

`validate(requirements, input_tokens, output_tokens)` checks typed
`CapabilityRequirement` values, rejects unsupported content explicitly, and
requires a positive output budget within the effective output ceiling. Total
input plus reserved output must fit the effective context window. The caller
supplies all requirements and token counts; validation does not inspect content.
Counts must cover history, tools, and other input and include
reasoning in the applicable output budget. This is local budget validation, not
a tokenizer or provider-exact accounting. An empty requirements slice means no
feature requirement; it does not validate message structure.

`models::EffectiveCapabilitiesDto::from(&snapshot)` projects the same
snapshot for future UI consumers. Changing that DTO cannot change validation.
This model-capability value performs no resolver, discovery, global-state, or
provider I/O work. Agent separately exposes negotiated
[operation capabilities](docs/agent_execution/agent.md#model-capabilities-and-provider-operations). A future
gateway coordinator must install matching configuration and snapshot together
and keep accepted turns stable. The Agent and execution domain enforce local
lifecycle rules; the host remains responsible for authorization.
Native steering, context restoration, binding availability, and provider-specific
settings are not inferred from model facts.

See [the Agent entry point](docs/agent_execution/agent.md) for provider selection,
automatic session storage, hooks, invocation, and UI integration.

## DDD layers

Each layer is its own crate, and `nessa-sdk` is the front they are used through:
it re-exports them under one set of paths and holds no code of its own.

```text
nessa-sdk ──▶ nessa-agent-engine ────┐
    ├───────▶ nessa-acp ─────────────┤
    ├───────▶ nessa-mcp-client ──────┼──▶ nessa-agent-ports ──▶ nessa-agent-domain
    ├───────▶ nessa-session-store ───┤
    └───────▶ nessa-session-records ─┘
nessa-session-store ──▶ nessa-session-records
nessa-mcp-client ──▶ nessa-mcp-protocol ──▶ nessa-agent-domain
```

Arrows mean "depends on". `nessa-agent-ports` holds the traits an agent needs
from outside, and the records and errors that cross them. The engine calls those
traits and the adapters implement them, so neither depends on the other, and no
adapter depends on another. `nessa-session-records` is no adapter: it says what a
saved record means, and the store keeps such records. What two of them need sits
with the ports: the clock, MCP server settings, forwarded results, and the
bounded JSON and provider field checks.

- `nessa-agent-domain/src/model_metadata/`: one feature boundary, organized by DDD role:
  `value_objects/` groups immutable identity, capability, and description values;
  `entities/` contains the model entity; `aggregates/` contains `Catalog`, which
  protects unique identities across its model entities. Private fields and
  constructors protect valid state. These types have no serde, application, or
  infrastructure dependencies.
- `nessa-agent-domain/src/effective_capabilities/value_objects/`: immutable binding restrictions,
  capability snapshot, typed requirements, and local validation errors.
- `nessa-agent-domain/src/agent_execution/`: feature modules `sessions`, `executions`, `tools`,
  `permissions`, `prompts`, and `subagents`, with DDD roles beneath each feature.
  Sessions own live aggregate state; tools own immutable patches/snapshots and
  identity-bearing observations; permissions own once-only decisions/cancellations;
  prompts own attributed system instructions. `subagents` owns the parent/child
  lifetime graph: identities, spawn progress, inherited policy selection, and
  bounded exact resource/absence evidence and first-operation aggregate Completion.
  Observation acknowledgement and Completion are separate domain decisions.
  It does not run a model loop. Public imports name the feature
  explicitly.
- `nessa-agent-engine/src/agent_execution/`: `agents` exposes `Agent`,
  `subagents` the ownership coordinator that reserves, prepares, and closes
  ordinary child agents. Its private `publication` module projects audit-eligible
  identities/progress plus live safety facts; `root` owns admissions through
  synchronous ID delivery and reconciles failed or unclaimed eligible roots.
  The private `supervision` module installs Ready owners and facts before
  containing effect future destruction. Registered drain generations retain
  immutable results; they save actual Closing proof before Completion and the
  final Closed write. Snapshot revisions and the write fence preserve copy order. The read-only
  `active_root_for_session` exposes eligible Open/Closing roots for explicit
  reconciliation without making `open_root` an idempotent retry.
  `bind_resources` now returns a typed refusal plus the unchanged owner when
  transfer is refused; it does not replace an occupied owner or bind after an
  absence claim. Private root/child admissions cannot confer external binding,
  participation, or descendant spawn authority before their audit acknowledges.
  Handing out an eligible participation gate records possible ownership transfer
  and prevents a never-bound absence claim. Active child flights refuse public
  transfers; their accepted `PrepareRequest.owned_lifetime` supplies the actual
  child gate to its factory for Agent installation. Every typed failure after
  this invocation admits a child seals its graph lifetime and actual gate before
  fallback audit/storage or slot return, preserving the first cause and original
  error. Lookup/conflict/pre-admission errors cannot revoke another operation's
  child. Restored Closing and nonrunnable progress preserve the seal. Legacy
  Open + Ended Reserved startup history refuses new transfer; current failed
  startup retains actual rejection absence, while uncertainty remains Closing;
  authoritative Completion follows the [owned-settlement table](../../docs/adr/todo/329-subagents.md#owned-settlement-and-supervision-625-646-649).
  Other factual milestones and unfinished cleanup can regain a vacant
  cleanup owner without attachment authority. Captured safety facts use
  the same snapshot writer even when their audit rejects or is uncertain.
  Never-bound root settlement retains actual absence and reconciles its exact
  audit debt through the owned drain. Rejection leaves Closing with failed
  evidence; restored identity alone does not prove never-bound absence.
  Outcome-scoped cleanup debt and panic supervision are implemented by the
  [owned-settlement table](../../docs/adr/todo/329-subagents.md#owned-settlement-and-supervision-625-646-649).
  Production gateway child composition remains separate work. `sessions` has
  automatic snapshot management and `hooks` the typed callbacks registered on Agent.
- `nessa-agent-ports/src/agent_execution/`: `agents` has the errors, `providers`
  injected execution ports, `sessions` the storage and streaming commit clock ports
  and the rules saved history keeps,
  `executions` the request/controller/event projections and mandatory execution audit port,
  `permissions` attribution and answer/cancellation evidence, and `tools` the original review input.
  The `caller_wake` module contains caller `Waker` wake and destruction faults inside the
  waits listed in [Caller wakers](docs/agent_execution/lifecycle.md#caller-wakers).
  Its export is hidden, for the adapters that wait. Agent waits and
  the infrastructure waits in that table — MCP sessions, process cleanup,
  record-storage open and shutdown, and committed-change watches — call this
  one function. The controller
  pairs input with accepted requests, bounds retention, and projects domain state.
  No provider JSON or process handles enter this layer. See the
  [execution guides](docs/agent_execution/README.md) for the current contracts.
- `nessa-agent-ports/src/`: catalog import/list/select use cases, capability projections, DTOs, and explicit
  mappings to/from domain types. Import calls domain constructors; query results
  are projections. Application errors add entry context and setup guidance.
- `nessa-acp/src/vendors/claude/`: Claude settings, model limits, system-prompt extension, and tool schemas.
- `nessa-acp/src/vendors/codex/`: Codex's harness identity, its approval preset, and the
  content normalization that keeps its terminal and resource-link updates inside the
  shared vocabulary.
- `nessa-acp/src/vendors/opencode/`: Opencode's recorded profile, the permission policy
  its launch pins, and the kind-only naming its tool wire records a review under.
  A fourth agent gets a fourth sibling here, not a branch inside one of these three.
  Shared ACP exchange, JSON-RPC framing, and process supervision live in
  `nessa-acp/src`, `nessa-acp/src/json_rpc`, and `nessa-acp/src/process.rs`,
  and so does verification more than one provider needs — ordered session
  configuration moved up from `codex_acp/` to `acp/sessions/configuration.rs` when
  Opencode turned out to need the same two options.
- `nessa-session-records/src/`: what a saved record says, without a database. The
  record schema and size limit are in `physical_record.rs`, the shared physical
  framing validator in `stream_fact.rs`, unpublished units and save completion
  lineage in `save_group.rs`, the explicit JSON evidence mapping in `snapshot/`,
  and the public physical transcript receiver with its chunked checkpoints in
  `transcript.rs`.
- `nessa-session-store/src/`: in-memory test snapshots, private SQLite semantic records,
  and one ownership snapshot file (`ownership.sqlite3`) for the subagent graph,
  exclusive leases, and the Tokio streaming commit clock adapter. `terminal_discovery.rs` owns the
  sixteen-entry process framing/hash cache used by `NessaRecordSource::bounded_head`
  and `bounded_page`; [`RecordReadStatus::Preparing`](../../docs/design/bounded-terminal-discovery.md)
  reports unfinished bounded validation. Its real SQLite tests live in
  `nessa-session-store/tests/session_storage/terminal_discovery.rs`. Request admissibility is asked of
  sync-engine before stream metadata I/O, while the SDK owns physical identity,
  retention and terminal relationships. Sync identifiers are constructed from
  borrowed text by their core owner, including its compact retained storage.
  The crate also owns shared read/write admission and full shutdown.
  Semantic committed state and lifecycle validation live inward in
  `nessa-agent-ports/src/agent_execution/sessions/`.
- `nessa-agent-ports/src/model_metadata_json.rs`: JSON parsing into application input DTOs, including required
  fields, unknown fields, and read errors. The host owns filesystem selection and
  injects the loaded catalog at composition.

The catalog aggregate is an immutable snapshot of model facts. It has no saved lifecycle,
so it needs no repository or event machinery. Execution sessions and invocation
queues already enforce their local lifecycle and scheduling invariants. Agent saves
admission and settlement in local snapshots and checks capabilities before dispatch.
Shared gateway conversation coordination and a durable command stream remain future
work; host authorization is required today.

Tests exercise domain invariants without JSON, application projection/import and
execution adapter substitution, JSON loading, and the Claude protocol/process
boundary. Domain session, shared transport, and provider substitution tests run without
a live provider; live checks are recorded separately in the binding guide.

```text
nessa-agent-domain/src/
  common/
    value_objects/
      date.rs           Date, DateError
      url.rs            Url, UrlError
      token_limits.rs   TokenLimits, TokenLimitsError
  agent_execution/
    sessions/
      aggregates/execution_session.rs
      value_objects/identity.rs
    executions/
      aggregates/invocation_queue.rs
      value_objects/identity.rs
      value_objects/message.rs
      value_objects/scheduling.rs
      value_objects/transition.rs
    tools/
      entities/tool_call.rs
      value_objects/identity.rs
      value_objects/tool.rs
    permissions/
      entities/permission_request.rs
      value_objects/identity.rs
      value_objects/permission.rs
    prompts/
      builders/system_prompt_builder.rs
      value_objects/prompt.rs
  model_metadata/
    value_objects/
      identity.rs       ModelProvider, ModelKey
      capabilities.rs   Modalities, ModelFeatures
      reasoning.rs      EffortLevel, EffortLevels, OfferedEffortLevels
      description.rs    ModelDescription
    entities/
      model.rs          ModelMetadata
    aggregates/
      catalog.rs        Catalog
    error.rs
    mod.rs
```

Consumers import execution concepts through feature exports, such as
`tools::ToolCall`. Shared primitives keep their own boundary,
for example `values::TokenLimits`. Related value objects share
files; domain features do not accumulate in a flat namespace.

Each `mod.rs` is a module guide with plain-English context and ASCII diagrams,
plus module declarations and exports. Implementations live in named files.

Shared calendar validation lives in `domain/common/value_objects/Date`. Both
knowledge cutoffs and verification dates use it; the catalog separately requires
day precision for verification. Common values never depend on model metadata.

`Date` delegates calendar validation to `chrono` (clock features disabled).
`Url` delegates absolute URL parsing and normalization to the `url` crate and
provides `Url::validate`. Model documentation requires HTTPS; the shared URL
value itself supports other schemes. DTOs carry strings; domain descriptions
hold the validated values. Neither value performs network or clock I/O.

`ModelKey` holds a closed `ModelProvider` enum (`OpenAi` or `Anthropic`).
Application mapping accepts only `openai` and `anthropic` from DTOs. Unknown
providers and aliases fail import/selection; adding another provider requires an
explicit domain change. Model IDs remain provider-scoped strings.

`TokenLimits` and `TokenLimitsError` belong to the common domain. Positive
context/output ceilings and output bounded by context apply equally to published
metadata, binding declarations, and configured execution limits. Invalid metadata
imports wrap the common error with metadata context; binding configuration uses
the common error directly.

`TokenLimits::context_usage_percent(used_tokens)` returns
`used_tokens / self.max_context_window * 100`. It uses the window already stored
on that instance and does not clamp results. For catalog entries, this is the
published model ceiling described above.

## Domain coverage gate

Run from the repository root with `cargo-llvm-cov 0.9.1` and the current
Rust toolchain's `llvm-tools-preview` component installed:

```sh
bash scripts/check-sdk-domain-coverage.sh
```

The script runs every SDK test, then requires **100% lines, functions, and
regions for all SDK domain source**, including common values, model metadata,
and effective capabilities. Application, infrastructure, test, and example files
are excluded from this domain threshold. By default it uses a fresh temporary
target and removes only that directory. `NESSA_SDK_COVERAGE_TARGET` names a
different directory and leaves it in place; that path must not be the workspace
`target/` directory. Either way the normal build target is not instrumented.
This stable-toolchain measurement does not report branch coverage.

Measured after the metadata/capability slice: **36 SDK tests passed**, and domain coverage is
**364/364 lines, 60/60 functions, and 445/445 regions**. Effective capabilities
contributes 107 lines, 10 functions, and 161 regions, all covered. The application
mapping file, including the new snapshot projection, separately measures
55/55 lines, 5/5 functions, and 103/103 regions; it is not part of the domain gate.
Tests cover all 2,401 independent nonempty model/binding input/output modality
combinations, boolean feature restrictions, configuration and input budget
boundaries, error diagnostics, and snapshot isolation.

Shared ACP execution infrastructure lives in `nessa-acp/src`, with provider
profiles injected by `acp::vendors::claude::sessions::AcpBinding<Claude>`,
`acp::vendors::codex::sessions::AcpBinding<Codex>` and
`acp::vendors::opencode::sessions::AcpBinding<Opencode>`.
`acp::sessions::AcpConfig` supplies
common launch and runtime limits, and the `clock::Clock` they
are measured on. JSON-RPC framing reuses the pinned event-stream
codec; process ownership lives in `nessa-acp/src/process.rs`. See the
[session and boundary guide](docs/agent_execution/lifecycle.md).

Every provider's `new` requires an injected `ExecutionAudit`. The
host chooses its storage and durability contract. Answer records retain exact
decisions and attribution before wire effects, then their delivery observation.
Cancellation records retain the
original request, review input, reason, and client/provider/runtime origin.
Explicit `Agent::close` calls require an `ActionContext`. Audit delivery is
independent of the UI event reader, so dropping that reader does not discard
cancellation evidence. The smoke example supplies an explicitly non-durable
tracing sink and omits raw tool arguments from its output.

The same `Session` client automatically restores a closed context before its next
execution, using `session/resume` after verified cleanup. It never replaces missing
history with a new conversation. Each restored connection gets fresh domain and
wire state; permission IDs remain unique across those connections.
`Agent::cancel_permission` supports attributed guard withdrawals with validated
custom reason codes and explanations. See the guide's lifecycle and audit tables.

Tool values have separate roles: `ToolCallUpdate` is immutable sparse input
(`None` omits a field, an explicit empty value clears it); `ToolObservation`
is an immutable snapshot (`None` means not yet observed). `ExecutionSession`
constructs and updates its `ToolCall` entities after checking execution identity
and session state. Callers borrow tools and may clone their observation snapshots.
Providers build independent review snapshots with the consuming
`ToolObservation::with_update` replacement operation; this carries no identity or
session mutation authority. Unchanged payloads move without copying. Permission
review events carry a separate `tool_id` and captured `observation`; later tool
updates cannot change that review snapshot. These types describe provider-run
tools; they do not define or execute tools.

`PermissionScope::request`, `session`, and `application` construct immutable
scope values from validated identities. `PermissionScope::view` borrows those
identities for inspection; changing scope requires a replacement value.
Cancellation causes likewise expose immutable payloads through
`PermissionCancellationReason::view`. A request owns its resolution state;
`PermissionRequest::state` returns a borrowed `PermissionStateView` that keeps the
selected option and decision tied to that request.

Queue follow-ups with `Agent::enqueue`, prioritize a later correction with
`enqueue_steering`, or use advertised native injection with `steer`. Pending
inputs can be withdrawn through `remove_queued` without deleting their evidence.
Read `queued_ids` and use `reorder_queued` to change their complete order within
each priority class while keeping their IDs, receipts and audit history.
See [queueing and steering](docs/agent_execution/scheduling.md) for lifecycle,
audit, and provider capability guarantees. Gateway wiring remains separate.

## Startup metrics

The `nessa_sdk::timing` tracing target reports process start, protocol startup,
individual startup phases, prompt dispatch, and the first accepted text response.
Startup exchanges additionally report:

| Event | Fields | Meaning |
| --- | --- | --- |
| `agent startup request write finished` | `phase`, `request_id`, `elapsed_ms`, `outcome` | Time in the initial request's bounded pipe write, after encoding. An error remains the exchange's original typed failure. |
| `agent startup first frame received` | `phase`, `request_id`, `elapsed_ms` | Time from successful request write to the first decoded frame. A notification or nested request counts; this event does not establish response acceptance or readiness. |
| `agent startup phase finished` | `phase`, `elapsed_ms`, `outcome` | Existing duration of the complete exchange, including preparation, writes, waiting, nested-frame handling and response validation. |

The existing `agent_launch` span correlates these events with a launch. Each
exchange emits one write result if it reaches the write, and at most one first
frame event. Preparation failure emits neither new event; failed write emits no
first frame event. A deadline or close while awaiting a frame retains the
successful write result and finishes the phase with an error. These orderings and
payload exclusion are checked by
`startup_timing_logs_success_error_and_deadline_without_request_payloads` in
`nessa-acp/tests/acp/executions/worker/timing.rs`. The same module checks
nonzero write duration with a full pipe in
`startup_write_duration_reports_blocked_pipe_until_deadline`, and separate
first-frame and complete-exchange durations in
`startup_first_frame_duration_excludes_later_frames_and_uses_injected_clock`.

| Ordering | Write result | First frame | Phase result | Regression case |
| --- | --- | --- | --- | --- |
| Preparation refused before write | Absent | Absent | Error | `StartupScenario::PreparationError` |
| Write-result logging advances the clock before decoding | Success, excludes logging time | Includes time since write completion | Success | `startup_first_frame_duration_includes_write_result_logging_delay` |
| Initial write refused | Error | Absent | Error | `StartupScenario::WriteError` |
| Initial write blocked until deadline | Error | Absent | Error | `startup_write_duration_reports_blocked_pipe_until_deadline` |
| Write succeeds, close observed | Success | Absent | Error | `StartupScenario::Close` |
| Write succeeds, response deadline expires | Success | Absent | Error | `StartupScenario::Deadline` |
| Provider response refuses exchange | Success | Once | Error | `StartupScenario::ProviderError` |
| Notifications precede accepted response | Success | Once, for notification | Success | `StartupScenario::Notifications` |
| Accepted response is first frame | Success | Once | Success | `StartupScenario::Success` |

These metrics use the injected monotonic clock. They log durations and protocol
correlation, without request parameters, response bodies, provider error text or
credentials. They separate host pipe delay from exchange waiting; they do not
identify work inside the external adapter or distinguish its CPU time from
scheduling, filesystem or network waits. Enabling this target is instrumentation,
not a startup performance change.

### Linux container process cleanup

Run Linux container consumers under Docker `--init` or `tini -s --` so adopted
descendants are reaped. A non-reaping PID 1 can retain zombies and leave process
cleanup unconfirmed, preserving owned private directories. The
[opt-in acceptance harness](../../scripts/process-cleanup/README.md) compares both
conditions with the same explicitly selected SDK library test binary. The
[canonical cleanup state](../../docs/state/services/sdk/runtime/stop-cancels-owned-work-and-confirms-process-cleanup.md#linux-container-acceptance-630)
describes the ordering evidence.

### Hosted MCP stand-ins

`HarnessHost::mcp_relay()` optionally supplies `HarnessMcpRelay`: a synchronous,
side-effect-free mapping of an existing local stand-in command to a command the
host's transport actually serves. The trait is `Send + Sync`; mappings may be
requested concurrently and must not mutate approval or grant state. Returning
`None` omits that server on the host. Hosts without a relay receive no local
stand-in commands or their scoped credentials.

The host and provider retain the relay transport for the hosted session's
lifetime. Mapped stand-ins retain their existing per-open grants; mapping a
command does not authorize a tool, widen the grant or copy a provider login.
Revocation remains the relay's live grant check. Closing the hosted provider
releases its stand-in owners; transport cleanup remains the host's responsibility.
`hosted_stand_ins_require_an_explicit_relay_and_keep_only_its_mapped_commands`
checks mapping, omission, scoped owner retention and local-variable removal.

A managed attachment asks `AgentProvider::restores_saved_context` with the saved
context ID and whether its SDK history has any admitted invocations. Claude
declines restoration only when the entire conversation has zero admitted invocations, because its native session is persisted only on
first prompt. Attachment records the replacement through the existing provider
context transition. Any history with admitted work still requires native resume;
a missing used context is an error, with saved inputs and context retained. Direct
provider opens honor their explicit restore request. The regression
`claude_replaces_only_uninvoked_context_and_requires_resume_after_work` exercises
new context, durable reattachment, and missing used history against the ACP fixture.

The empty-history exception does not classify a fresh native context created by
switching agents or changing a workspace after earlier work. That existing cold
context case remains conservatively refused if native resume fails; tracking
admission per context is [issue 1164](https://github.com/nessalabs/nessa-agent/issues/1164).
