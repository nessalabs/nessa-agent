# Codebase structure: Agents, SDK, and runtime catalog

Back to [Codebase structure](../codebase-structure.md).

## Agent SDK foundation

`crates/nessa-sdk` is the front of five crates, one per layer or adapter, and
re-exports them under one set of paths. Each groups its source and tests by feature. The
[crate module map](../../crates/nessa-sdk/README.md#ddd-layers) is the detailed source
index; the [execution guides](../../crates/nessa-sdk/docs/agent_execution/README.md)
own current lifecycle and API contracts.

| Location under `crates/` | Responsibility |
| --- | --- |
| `nessa-agent-domain/src/common/value_objects/` | Shared validated dates, URLs, and token limits. |
| `nessa-agent-domain/src/model_metadata/`, `nessa-agent-domain/src/effective_capabilities/` | Model catalog invariants and immutable admission capabilities. |
| `nessa-agent-domain/src/agent_execution/` | Sessions, execution ordering, tools, permissions, prompts, and the subagent lifetime graph; DDD roles beneath each feature. |
| `nessa-agent-engine/src/agent_execution/agents/` | Public Agent, scheduling, submission retry recovery, and one lifecycle owner for work generations, active work, and shutdown. Resumption saves `InvocationRecord::resumed_from` atomically with admitted successor input; persistence validates its preceding resumable source and exact binding through that same resumption owner before publication or restoration. The retained admission fact is independent of current eligibility; observation, submission retry following and live/historical owed supersession consume the canonical-link decision. Ordinary input never supplies that owner fact; `conformance/resumption/canonical_admission.rs` exercises actual caller-created collisions and restoration. An installed owned lifetime seals descendant admission; `Agent::close` stays attachment-only. |
| `nessa-agent-engine/src/agent_execution/subagents/` | Ownership coordinator for admitted child attempts, retained cleanup owners and tree drains. `publication.rs` owns audit eligibility and durable projection through the write fence; `root.rs` owns admission through ID delivery and unclaimed-result reconciliation. Domain graph and actual Agent gates own lifecycle and runnable admission. Stage-specific publication semantics live in the [ADR329 audit-eligibility table](../adr/todo/329-subagents.md#sdk-audit-eligibility-and-owned-root-delivery-628). `supervision.rs` contains injected effect phases after Ready capture; first-owner drain generations and bounded debt follow the [owned settlement table](../adr/todo/329-subagents.md#owned-settlement-and-supervision-625-646-649). |
| `nessa-agent-ports/src/agent_execution/providers/` | Injected execution ports and operation capabilities. |
| `nessa-agent-engine/src/agent_execution/hooks/` | Typed invocation callbacks, and running them within a deadline and a thread limit. |
| `nessa-agent-ports/src/agent_execution/agents/` | `AgentError` and the values it holds, which failure can pass (`faults.rs`), attachment phase and failure, and how saved history says a turn is owed or continues another (`saved_turns.rs`, `saved_resumption.rs`). |
| `nessa-agent-ports/src/runner.rs` | What states that the engine did something: evidence constructors and the controls of a provider session. `nessa-sdk` does not offer it. |
| `nessa-agent-engine/src/agent_execution/sessions/` | `SessionManager`: the local session, its writer lease and its retained attachment. |
| `nessa-agent-ports/src/agent_execution/sessions/` | The storage port and its lease, backend-issued load/save bindings and immutable semantic units in `storage/save.rs`, the name of one lifetime of a stream in `storage/stream_incarnation.rs`, snapshot evidence mapped through domain history rules, agreement between an agent turn's initiation and message sender (`authorship.rs`, at admission, incremental input folding and restoration), which apps a message may name (`app_sources.rs`: an MCP tool call of an earlier turn, asked at admission and of restored history), where a steered message stands in its target turn (`steering_position.rs`: target and offset taken at admission and read from saved history in one place), the validated committed transcript state/fold and retained allocation accounting, and the injected streaming commit clock port. `contract_tests.rs`, behind the `contract-tests` feature, holds what every session store promises; nessa-session-store runs it on memory and SQLite, and nessa-postgres on Postgres. |
| `nessa-agent-ports/src/agent_execution/executions/`, `permissions/`, `tools/` | Domain coordination, weak permission authority carriers, attributed decisions, and observation/review projections. |
| `nessa-acp/src/`, and `vendors/` in it | Shared transport lifecycle, and one module per provider for its own configuration and tool translation. Verification shared by more than one provider moves up out of `vendors/`, as ordered session configuration did once Codex and Opencode both needed it. |
| `nessa-mcp-client/src/` | The MCP client: server connections over stdio and HTTP, stand-ins for the tools a harness calls, reading and verifying a server's skills, and app resources. |
| `nessa-mcp-protocol/src/` | What Nessa's own MCP servers answer, with no I/O: the protocol revision (`versions.rs`, also what the client speaks) and the skills methods (`skills.rs`). |
| `nessa-agent-ports/src/agent_execution/mcp_servers/` | What the ACP and MCP adapters both say about MCP servers, below both of them: a configured server and what it may be started with (`server.rs`, `launch.rs`), a remote one and its authorization and HTTP ports (`remote.rs`, `authorization.rs`, `http_exchange.rs`), the gate on a session's calls (`gate.rs`), a tool list read page by page (`listed.rs`), why talking to a server failed (`error.rs`), a grant and the sessions registered under it (`owner.rs`), the ports the client's callers hold (`ports.rs`), and an in-memory client for their tests (`fake.rs`, `test-support`). |
| `nessa-session-records/src/` | What saved session records say, with no database: `physical_record.rs` holds the stream identity, record schema and size limit; `record_streams.rs` is the port through which a program finds, opens and waits for a record stream (`RecordStreams`, `OpenRecordStream`) and hears of a commit (`CommittedChanges`), implemented in `nessa-session-store/src/record_streams.rs`; `stream_fact.rs` cuts one fact into records and puts it together again; `save_group.rs` owns the shared unpublished-unit/completion lineage codec; `snapshot/` serializes explicit evidence; `transcript.rs` folds records into a transcript, with chunked semantic checkpoints. |
| `nessa-session-store/src/` | Memory snapshots, SQLite semantic record persistence, physical source construction, bounded terminal-discovery progress for sync-engine, shared read/write admission and shutdown ownership, the Tokio streaming commit clock adapter, and the ownership snapshot file `ownership.sqlite3`: `nessa-local-storage::physical_operation` owns physical admission and captured cleanup, with an independent Worker per adapter; sibling `ownership/tests.rs` holds queue, cancellation, poison and runtime watchdog regressions; `ownership/settlement.rs` owns the strict typed close-proof/Completion codec and `ownership/tests/settlement.rs` its real reopen and contradiction cases. |
| `nessa-acp/src/json_rpc/`, `nessa-acp/src/process.rs`, `nessa-agent-ports/src/model_metadata_json.rs` | Framing, process supervision, and model catalog parsing. |
| `nessa-agent-ports/src/clock.rs` | The clock every ACP protocol deadline is measured on: `RuntimeClock` from composition, and `clock/manual.rs` (feature `test-support`) in tests, which moves only when the test moves it. |
| `tests/` in each crate | Matching invariant, public orchestration, and storage boundaries. SDK ownership publication interleavings use independent audit gates in `nessa-agent-engine/tests/application/agent_execution/subagents/publication.rs`; pure targeted-discard and absence-token correlation cases remain in `nessa-agent-domain/tests/domain/agent_execution/ownership.rs`, with `ownership/{settlement,settlement_relationships}.rs` children for bounded debt, Completion and retained-history refusals. Public `subagents/{supervision,effects,transfers,settlement,inflight_absence}.rs` children cover effect faults, Ready capture, immutable generations and live admission exclusion. Public ownership SQLite proof/Completion refusal lives in `nessa-session-store/tests/session_storage/ownership_settlement.rs`. Public memory binding/retry/reset observations live in `nessa-session-store/tests/session_storage/memory.rs`; `record.rs` owns public writer/watch/interruption/retry cases, `record_source.rs` owns publication/restored-extension cases, `discovery.rs` owns bounded query ordering/physical faults, `save_group.rs` owns emitted checkpoint contradictions, and `contract.rs` runs the port's shared contract on memory and SQLite. Their boundary fixture module constructs exported immutable data and obtains actual producer receipts. All are rooted from the external public storage integration module; the inherited internal discovery fixture remains separate. ACP tests live in `nessa-acp/tests/acp/` and are included by the library through a test-only path declaration to exercise crate-private controls; Python handlers stay beside those contracts under `fixtures/`. |

Composition chooses models, provider configuration, storage, and the required
permission audit sink. Agent owns admitted work; UI adapters and gateway code call
its application contracts. Keep provider JSON, clock reads, filesystem access,
and processes out of the domain. Do not create empty counterpart modules or split
a live session's tool/permission consistency boundary into independent aggregates.

## Agent runtime warm-up

`crates/nessa-gateway-machines/src/agent_warm_up/` owns the one-time preparation of the
configured agent runtime: which runtime is being prepared (domain), running it
through one open and close and committing that evidence (application), and the
completion record and audit files in the data directory (infrastructure). It is
given disposable session storage and the message commit clock together through
`WarmUpSessionPorts`; the application owns neither concrete adapter.
started by composition once the gateway is listening, so the operating system's
first-execution scan is paid in the background rather than inside a user's first
message. The application terminal keeps preparation, physical launch ownership,
audit delivery, and completion-record delivery as separate facts. The
conversation context joins settlement through its own `RuntimeReadiness` port
without blocking command responses, which `composition/warm_up.rs` connects;
the two contexts do not depend on each other. Composition coordinates one
automatic OpenCode run at a time: released failures may be retried, while
unconfirmed cleanup retains its owner and fences another automatic launch. The
conversation's freshly resolved provider always supplies the authoritative
request result. Tests live under `crates/nessa-gateway-machines/tests/agent_warm_up/` and
the composition seam under `crates/nessa-server/tests/composition/`.

## Agent readiness

`crates/nessa-gateway-machines/src/agents/` answers which coding agents could actually
start here, before there is a session to authenticate with.
`AgentId` — which carries the one name an agent is known by outside the
server, because configuration, this route, the socket and the conversation
records on disk must all spell it the same way — is `nessa_types::agents`,
since a device reads that name too. `domain/value_objects/` owns the host's
three-way `HostAnswer`, and the `Readiness` rule that turns two answers into one
thing to tell the person;
`application/` owns the `AgentProbe` port, whose typed `ProbeFailure` keeps "not
signed in" apart from "could not tell", the `ReadAgentReadiness` use case that
only asks and maps, and `AgentReadinessCache`, which keeps the last answer: only
the gateway (at start and on each `HostRuntimes` change) and the authenticated
`agents.listRuntimes` read start a probe, one at a time, and the
unauthenticated route reads what is kept, never starting one
([agent readiness cache](../state/services/gateway/agent-readiness-cache.md));
`infrastructure/local.rs` asks this machine about every configured agent, owning
only the order sources are asked in and what an unanswered source means, with the
launch files and config directories resolved once in composition;
`infrastructure/claude.rs` and `infrastructure/codex.rs` each hold
what is true of that agent alone — where it keeps a credentials file, whether it
has a keychain item or answers for its own store by being run — and
`infrastructure/credentials.rs` holds what makes a file a sign-in, which is the
same for both, so a third agent
gets a third sibling rather than a branch inside either; the gateway's `server/entrypoint/agents.rs` owns the wire
vocabulary and the cross-origin rule for `GET /onboarding/agents`, and answers a
reading it could not obtain with 503 rather than an invented readiness.
The gateway names no part of this crate. It asks through its own port,
`product/shown_agents.rs`: whether an agent is known, what is listed, how ready each
is, and when that changes. `nessa-server`'s `composition/shown_agents.rs` answers it with the
listing and the readiness cache here, which reads through `LocalAgentProbe`. Tests under
`tests/agents/` split domain rules, application orchestration, the shared
reader's bounds, the local probe's failure modes, what makes
a file a sign-in, and each agent's own conventions; the gateway's
`tests/server/agents.rs` holds the HTTP boundary, over a stand-in for the port, and
`tests/agent_programs/readings.rs` in this crate the words each agent is told as.

OpenCode readiness and cold opening instead share `composition/current_agent.rs`.
Each managed call reads one exact managed launch and one scoped credential
snapshot; a standalone call combines its explicit launch with the environment
credential captured at composition time. Readiness maps that evidence without
carrying the secret, and a cold slot builds an owned provider from a fresh
observation. The blocking effects have one bounded lane whose native task retains
its permit after caller timeout or cancellation. The actual executable-use
admission remains in the SDK immediately before process spawn.

The same context defines `AgentCredentialSource`; one local adapter reads
standalone Claude environment credentials before the Nessa login-keychain item,
while preserving API-key versus OAuth meaning. Desktop composition writes a
validated API key to that same durable stage/instance account through its own
application port and records secret-free intent and outcome evidence. Its values
and account namespace come from
`nessa-agent-credentials`; `protocol/defaults/agent-credentials.json` is the one
infrastructure mapping for the Security.framework service and the Claude and
OpenCode item names. `CredentialedClaudeProvider` is the provider adapter that
reads the same injected source as readiness on a blocking worker for each process
open. Packaged OpenCode reads the source once per observation and accepts only
an API key, which it supplies to that owned process generation. Standalone
OpenCode never reads that source; it uses only the environment value captured
by its static profile.
Neither adapter puts the source value in settings, plist, arguments, audit records,
or logs.

## Agent runtimes and the catalog

`crates/nessa-catalog/src/` (crate `nessa-catalog`) owns the agent catalog
snapshot: `domain/` holds the runtime rules per agent, `infrastructure/` parses
`catalog/runtimes.json` and `catalog/revision.json`, and `application/catalog.rs`
publishes numbered snapshots and the launch admission guard.
`infrastructure/prices.rs` writes each snapshot's price table to
`<namespace>/catalog/prices/<digest>.json` before a team turn is stamped with
that digest, and is the egress's `PriceSource`: the in-process egress and
`nessa egress serve` both price a turn's requests with the table its digest
names. In nessa-gateway-machines,
`agents/application/host_runtimes.rs` is the port for which installed program
each agent runs and `agents/application/local_host_runtimes.rs` implements it:
`agents/domain/runtime_resolution.rs` decides over the probed candidates, and
`agents/infrastructure/runtime_probe.rs` checks each file and asks its version.
`crates/nessa-server/src/composition/host_adapter.rs` builds every packaged
launch from the resolved program and admits it at spawn under the catalog
guard. Its `host_adapter/discovery.rs` follows the local desktop's admitted
runtime and owns refresh timing and publication. Composition injects
`host_adapter/installed_models.rs` through the worker's `ModelDiscovery`
port. That adapter builds the launch with the default account's current
credential and asks the agent program for its model choices.
The SDK's `infrastructure/acp/vendors/discovery.rs` reads model
choices without a prompt using the adapter's profile. The catalog service
merges those choices after validating configured models and prices, then
publishes through the same audit and admission gate as an override.
`agents/application/gateway_catalog.rs` holds the snapshot and
the per-process gateway epoch, `agents/application/runtime_commands.rs` holds
the Re-check budget and the pin command.
`agents/application/runtime_updates.rs` runs the agents' own updaters one at a
time; `runtime_probe.rs` beside the probe starts each, and `update_audit.rs`
records it through `command_records.rs`, which the enable command's audit uses
too. `agent_programs/` in
`nessa-gateway-machines` answers the `agents.*` methods, and its `ShownAgents` is
what both `agents.list` and `agents.follow` show. It asks for the gateway's own
restart through the port `GatewayRestart`, which nessa-server fills in.
An admin's pin lives in `launch-sources.json` beside the mock choice
(`agents/{application,infrastructure}/launch_sources.rs`); HostRuntimes reads
it and nothing else writes it.
`crates/nessa-https-archives/` (crate
`nessa-https-archives`) holds the bounded HTTPS download into a staged file, the
check of one whose size and hash are known ahead (`pinned.rs`), and
`install_tls_backend`, which installs *ring* as the process TLS provider when
none is installed; most gateway HTTPS clients call it, and a few still install
*ring* themselves. `HttpsArchives` stays on HTTPS, follows a bounded redirect
chain, and stops a body at the length the caller passes; a staged archive is an
open file rather than a path, so what is hashed is what is unpacked, and may be
watched as it fills, which can stop the download. The desktop host gets its speech
model through it too (`src-tauri/src/speech/infrastructure/shelf.rs`).
`ui/selected-agent-setup.tsx` supplies native panel/desktop first-use hints and
refusal recovery through one provider. `ui/agent-api-key-save.tsx` keeps the
existing API-key save audit warning visible after a successful save retires its
form, shared with onboarding. It reuses readiness;
sign-in and Retry are explicit and never replay a message. Every step draws
`provider-authentication/ui/agent-mark-card.tsx`, the agent's mark and a few
words with its actions, the same frame the expired sign-in card draws; a
needed sign-in adds its key form and notes under the title row. Which
card shows is one pure rule, `model/setup-frame.ts`. An agent whose
description says `ownSignIn` (it runs on the login its terminal command makes
when no key is kept) offers that sign-in first, and its key form only behind a quiet "Use an API
key instead" (directly, when the host cannot open the sign-in). The
card's Close hides it in this view only. After a refused message,
the desktop dock's `RefusedAgentSetup`
(`src/desktop/workspace/ui/send-failure.tsx`) shows the card for the agent of
the chat's next model, so a switch to a ready agent removes it ([Kiro sign-in](../../design/features/agents/kiro-sign-in.md)). Native
readiness resolves the host-assigned gateway endpoint within its bounded read.

`composition/host_adapter.rs` hands a wrapped agent's checked program to the
bundled Node adapter in its environment override. `CurrentAgentResolver` reads
the settled host runtime status for readiness and cold provider construction.
Existing conversations retain their provider generation. A keyed agent signs in with its
kept key first. When there is no key and its descriptor's `own_sign_in` is set,
it signs in with its own login instead. The gateway vendor part
(`agents/infrastructure/vendors/kiro.rs`) asks whether that login is there, in
the environment the agent program's `own_login` gives, and the launch hands the
login folder, found the same way, to the binding (`sign_in_folder`). Each open of a keyed agent
records whether its binding carries the key or the login, so a share's billing
follows the running process.

## Telemetry and turn origins

[ADR 1491](../adr/todo/1491-one-telemetry-dispatcher.md). `crates/nessa-telemetry/`
knows nothing about Nessa: `domain/event.rs` is the generic `Event` (name,
time, attributes, shape), `application/telemetry.rs` the one `Telemetry`
dispatcher and `application/sink.rs` the `Sink` port, and
`infrastructure/otel.rs` (feature `otel`) the OTLP/HTTP sink.
`application/run.rs` is one piece of work with an id, what it raises
(`domain/fact.rs`, `domain/run.rs`) goes to the same dispatcher, and
`infrastructure/run_log.rs` keeps it in `logs/runs.log` on this computer
([every piece of work has a run](../../design/features/gateway/runs.md)).
`infrastructure/service_call.rs` (feature `http`) sends a call to our cloud
with the run's id. Nessa's names
for what is told live with what they describe: `nessa-conversation`'s
`application/turn_telemetry.rs` (the `nessa.turn` span) and
`application/service/reviewing/decision_traces.rs` (the `decision` span), emitted by the
submission path in `application/service/sending/submit.rs` and by
`infrastructure/observed_audit.rs`, which wraps each agent's execution audit
and emits only what was written. `infrastructure/gen_ai_telemetry.rs`
forwards the SDK's GenAI spans inside each turn's span; `nessa-server`'s
`composition/agent.rs` installs it per binding through
`LocalTraceStore::set_exporter` when telemetry is on and the store does not
capture content. Where each send came from is audit, not
telemetry: `infrastructure/turn_origin_audit.rs` over the shared
`infrastructure/evidence_record.rs`. `nessa-server`'s
`composition/telemetry.rs` turns sinks on from `config.json` and flushes them
at exit; the gateway socket passes its handshake client id to each send
(`product/socket.rs` `Places::client`).

## Agent thread tools

`crates/nessa-agent-tools/src/conversation_tools.rs` (in the `nessa-agent-tools` adapter crate) adapts the built-in MCP tools to the
conversation application. Its sibling `transcript_tools.rs` binds transcript
and attachment reads to the calling chat, or to another chat of the project it
leads; `project_tools.rs` lists those chats, from
`crates/nessa-conversation/src/application/service/reading/project_view.rs`, with the state that
`crates/nessa-projection-core/src/chat_state.rs` derives. `application/service/reading/transcript.rs`
serves these reads and the product methods from committed history, the
public turn projection and conversation-scoped attachment holds.
`crates/nessa-projection/src/transcript.rs` owns the page cursor, text
search and bounded turn representation. `application/service/creating/identity.rs`
combines the same lineage with current settings and visible SDK delegation
relationships for `whoami`. `conversation/application/service/tools/agent_tools.rs`
resolves the source actor and calls the existing Cedar access evaluator before
using ordinary target command/read paths. `application/agent_tools.rs` owns
admission evidence and its audit port; `infrastructure/agent_tool_audit.rs`
persists it. The built-in collection in relay composition keeps these tools
independent of optional environment commands. See the [ordering and ownership
contract](../design/agent-thread-tools.md). `read_window` reads the
windows `nessa-gateway-desk/src/window_methods/` keeps for each connection — panes and the
focused chat's right panel — in
`application/workspace_windows.rs` (domain shape in
`nessa-workspace-windows/src/window.rs`), through
`service/tools/workspace_windows.rs`. The window tools (`arrange_window`,
`show_panel_tab`, `open_thread`, `focus_pane`, `close_pane`) call
`control_window` there, which sends a `WindowAction`
(`nessa-workspace-windows/src/action.rs`) to the window and records it with
`application/window_control_audit.rs` (`infrastructure/window_control_audit.rs`
persists it); see [the window an agent
shares](../design/agent-window.md).

`read_field`, `type_text`, `look_at_screen`, `show_card` and `click`
(`nessa-agent-tools/src/screen_tools.rs`, with `screen_clicks.rs`) use the field and the screen a person
held the keys in; a message written in the small panel gets only `look_at_screen` and `show_card`. `application/screen_asks.rs` holds which
connection each such turn came from, in memory and only until the turn or the
connection ends; `service/tools/screen_use.rs` asks it and records the use with
`application/screen_use_audit.rs` (`infrastructure/screen_use_audit.rs` persists
it). Nessa Panel answers through `src/panel/adapters/asked-place.ts`, and the host
reads and types in `src-tauri/src/typing/`; see [type into the field an ask was
made from](../state/services/host/type-where-asked.md).

Gateway parent/child Stop orchestration lives in
`conversation/application/service/creating/owned_threads.rs` (ordinary empty-child
preparation), `service/ending/parent_stop.rs` (durable exact target selection, supervision and confirmed
Stop history reconciliation after process loss),
and `service/sending/thread_report_admission.rs` (validated admitted delivery chains through SDK
canonical successors, exact Stop receipt facts, and person admission delivery fences).
Stop checks the existing person Submit receipts across each complete chain before
selecting its current execution; report settlement consumes that same chain view.
They reuse the SDK ownership graph and existing command receipts.
Creation recovery observes principal-scoped receipts through the same joined
command reader, then holds the original command lease while the coordinator
records verified pre-initialization absence. `owned_recovery.rs` exercises the
actual Accepted/Attempted crash prefixes and rejected discovery evidence.
SDK recovery/quota boundaries live under
`nessa-agent-engine/tests/application/agent_execution/subagents/capacity/preparation_recovery.rs`.
`nessa-conversation-stores/src/infrastructure/ownership_audit.rs` persists coordinator transition
evidence through the ordinary durable audit owner. Namespace
`composition/runtime_config.rs` owns `subagents.stopChildrenOnParentStop` and
`subagents.maxLiveThreads` (the live thread cap `owned_threads.rs` checks under
the thread admission lock; see [Worker pool preferences](../design/worker-pool-preferences.md)).
It also owns `subagents.maxMachines` and `subagents.machineIdleSeconds`, the limits of
[threads on other machines](enterprise-and-cloud.md#threads-on-other-machines).
The pool order lives in config.json (`pool`), is saved by `pool_settings.rs` and read by `application/placement.rs`.
The real coordinator/SQLite regressions live in `tests/conversation/parent_stop.rs`;
`tests/conversation/parent_stop/confirmed_recovery.rs` kills a process between
native cancel acknowledgement and turn settlement, retaining exact command authority.
It also rejects the final decline write or loses its acknowledgement through real
SQLite, then checks retry, settlement and reopening. `resumption.rs` flushes the
existing session owner's retained evidence before recovery completes or its durable
unfinished mark clears. `conformance/resumption/cleanup_proof_panics.rs` exercises
retirement save construction, poll and drop faults for start, abandonment and
Authorized-close through that same writer. `lifecycle_cleanup_proof.rs` polls the
new evidence boundary behind an admitted proof writer before any audit effect.
`conformance/close_reports/owned_root.rs` keeps bare SDK roots Closing until the
same provider's actual executable-use release receipt, independently of audit;
its late-receipt matrix covers Final/Suspend without inventing child capacity.
`conversation/leases/cleanup_counts.rs` checks each actual backend cleanup identity
across late End acknowledgement and a later opening, including duplicate/missing
cleanup counterexamples. The SDK session manager distinguishes an applied scheduling
decision from its persistence acknowledgement; the decline owner audits that actual
decision and retains independent persistence and audit failures.
`verification/eval/turns/stories/thread-stop-reaches-child-and-grandchild.ts`
presses the ordinary Stop button.

`nessa-server/src/composition/github_tools.rs` serves fixed repository, issue
and pull request GETs as a separate built-in MCP server. It uses the same live
source-turn admission before `nessa-github-access/src/connections.rs` reads the
current sign-in. `nessa-github/src/domain/repository.rs` owns validated path segments
and operations; `nessa-github-https/src/api.rs` fixes the GitHub host, request
deadline, redirect policy and body bound. Provider opens and managed shell
commands receive no Nessa GitHub credentials. See the [GitHub sign-in and
broker contract](../design/github-connect.md).
