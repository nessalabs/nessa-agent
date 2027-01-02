# Codebase structure: Tooling, MCP, CLI, and product protocol

Back to [Codebase structure](../codebase-structure.md).

## MCP tools

`crates/nessa-mcp/src/mcp.rs` owns stdio transport and routing. Nessa-owned tools
live under their feature name with domain, application and infrastructure owners;
`shell/` contains command validation, runner/audit ports and the Shepherd adapter.
All additional Nessa tools use this MCP boundary. See the
[server guide](../../crates/nessa-mcp/README.md).

Nessa is also an MCP client, holding the connection to each configured server
for each harness session (ADR 344, [design](../design/mcp-connections.md)). The
SDK owns the client: `domain/mcp_apps/` (tool UI and UI resource values, their
bounds), `domain/mcp_skills/` (SEP-2640 Agent Skills value objects, YAML
frontmatter parser, manifest/digest verification, and static `SkillCatalog`),
and `infrastructure/mcp/` (`connection` for ids, answers and
cancellation, `stand_in` for what a harness sees, and for keeping a
forwarded `tools/call` result's `structuredContent` for the ACP worker to
attach, `servers` for the live configured set (replaced whole, read at each
opening), the open sessions and their tool lists, and a session opened once
for no conversation (`open_once`, a host's look at a server), `skills` for
SEP-2640 wire codecs and the shared server-side JSON-RPC dispatcher used by
`BuiltInServer` and `nessa mcp`, `process` for a
server's process group, `wire` for MCP's JSON, and `http` for remote identity,
bounded JSON/SSE body and recovery ownership over injected `http_exchange`.
HTTP replacement handoff and immutable peer-reply binding use `connection`'s
bounded FIFO with ordinary admission permits and reserved HTTP control capacity;
`http` owns provisional/validated binding claims
and the modern POST authorization/status policy shared by startup and recovery;
[ADR 392](../adr/todo/392-remote-mcp-servers.md) maps its orderings to
`http_progress`, `http_task_panic` (a custom-adapter panic in a reply reader,
legacy stream, server stream, or recovery), the owning `http_shutdown`
close-fence tests, `connection_end`
for the Connection-private State/watch admission snapshot, `post_streams`
and their shared `post_body` test fixture, tested in
`tests/infrastructure/mcp/` against in-process and process fixtures. `crates/nessa-mcp-servers/src/` owns the stand-in rules, the session token and
the resource ticket, and a user's server as stored with the edits made to
the stored list (`domain/configured_server.rs`); `crates/nessa-conversation-local/src/mcp_servers/infrastructure/`
owns the relay and the `mcp-relay` command's own part (beside their socket in
`nessa-conversation-local`), the grants that tie each stand-in to its conversation
(each the owner's own grant, carrying what its stand-ins forward), the store an MCP App's
resources wait in behind their tickets, and the view's tool UI lookup; and
`crates/nessa-gateway/src/mcp_servers/entrypoint/` owns `GET /mcp-resources`, where a
ticket is redeemed through `ResourceTicketRedeemer`. Managing the stored servers —
`mcpServers.list`, `.save`, `.remove` and `.inspect`, their wire in
`nessa-gateway-work/src/mcp_servers` (which fits an inspection to the frame's bound) — is
`nessa-mcp-servers/src/application/settings.rs` over its ports (`application/ports.rs`),
with the adapters in `nessa-conversation-local/src/mcp_servers/infrastructure/`:
`stored_servers.rs` (the one reader and writer of `agents.mcpServers`), `config_store.rs`
(`config.json`'s edits and the lock's bounded wait, over the `ConfigFiles` port),
`live_set.rs` (the live set over the `McpServerSet` port, and `LaunchSettings`, the one
place a stored server becomes a launch), `inspector.rs` (one server started once with
`McpOnceOpener::open_once`, read within its bounds, then stopped; tested against real
processes in `crates/nessa-conversation-local/tests/mcp_servers/inspect.rs`) and
`nessa-conversation-local/src/mcp_servers/settings_audit.rs`
([design](../design/mcp-connections.md#managing-the-stored-servers)); in
`@nessa/client` they are in `client.plugins`, its refusals in
`application/mcp-servers-error.ts` and its answers checked by
`protocol/mcp-servers-validate.ts`;
`crates/nessa-mcp-authorization/` (crate `nessa-mcp-authorization`) owns one remote server's consent, token
generation, refresh and revoke (ADR 392): the domain statechart, the
owner that fences a URL change before the live set is replaced, HTTPS
discovery and token calls, the loopback callback, and the non-secret
record beside the sealed token files. The optional local-storage
`physical_operation` capability serves `FileRecords` and `FileAuthorizationAudit`
with one physical slot per instance;
`records/tests.rs` and `audit/tests.rs` exercise actual file effects and input cleanup.
Manual ignored real-file benchmarks live under each crate’s `tests/` owning
`session_storage` feature, or in `crates/nessa-mcp-authorization/tests/`, and link production
libraries without private test probes. The [bounded persistence ordering table](../design/bounded-physical-persistence.md)
names the adapter lifecycle boundary. `mcpServers.authorize` and
`mcpServers.revoke` are the product methods. An app call that the remote
refuses, cannot reach, or answers with insufficient scope is
`mcp_unauthorized`, `mcp_unreachable`, or `mcp_insufficient_scope`, not
`mcp_server_unavailable`.
`composition/mcp_transport_authorization.rs` in nessa-server answers the
client's `RemoteAuthorization` port with that owner.
`composition/mcp_servers.rs` takes the configured servers
into `McpServers`, the one owner of the live set, gives every provider open
the stand-ins for that set as it is then (`StandIns`, an
`McpServerSource`), gives the agents the grants, and builds the relay —
on Unix even with no server configured — and the ticket store, before any
agent is built, and builds the settings over the live set. The relay admits
each stand-in against the set's digests at its hello, then opens only what it
admitted (`McpOpener::open_as`). The digest it compares is keyed per gateway
process (`domain::ConfigurationKey`) over a server's command, arguments and
environment, its fields chosen once by `infrastructure::launch_digest`. The policy an MCP App's calls are held to is
`mcp_servers/domain/app_call.rs`, its session port's adapter
`mcp_servers/infrastructure/apps.rs`; the calls' flow, and an app's
messages and model context (#390), are the conversation service's
(`conversation/application/service/tools/app_calls.rs`, with the reviews, held
contexts and messages in flight in `app_reviews.rs` and the ports in
`mcp_apps.rs`), their audit
`nessa-conversation-stores/src/infrastructure/mcp_app_audit.rs` — with every held context's
drop written by the one recorder in `nessa-conversation-stores/src/infrastructure/context_drops.rs`,
which composition stops after the conversations — and their wire methods
`nessa-gateway-work/src/mcp_apps` ([design](../design/mcp-app-calls.md)). `PUT /attachments` and `GET /mcp-resources` share
one origin rule, CORS and preflight (`server/entrypoint/origin.rs`); in
`@nessa/client` they share `application/gateway-http.ts` (the origin, the
deadline clock, and how one request ends), and an app's calls are
`client.plugins`, with its page read by `application/client-files.ts` over the `McpResourceTransport` port in
`ports/mcp-resource-fetch.ts` and its `fetch` adapter in `transport/`. The SDK's ACP binding reads a provider open's MCP servers
once (`McpServerList` in `acp/sessions/config.rs`, beside the one owner of
the server rules, `StdioMcpServer::problem_in`), holds the open's grant
(`acp/sessions/stand_ins.rs`), and puts its environment in every MCP server
entry; its worker attaches the grant's forwarded results to the completed
calls they answer, and the arguments kept when each call was accepted to
the update that names that call (`acp/sessions/forwarded.rs`). The desktop's
`workspace/adapters/gateway/tool-widget.ts` reads a gateway tool into the
transcript's `widget` part. The MCP server list is not part of the
restoration fingerprint (`acp/sessions/identity.rs`, ADR 344).

`src/conversation/adapters/agent-stream/` maps replacement gateway projections to
Nessa UI AgentEvent/TranscriptBuilder. `ui/agent-transcript-view.ts` derives one
turn-level activity row from the shared Transcript; `ui/turn-activity.tsx` opens
its ordered thought and tool detail. Neither parses provider wire formats.
Runtime-owned declined-review notices use their own ordered `local_notice` part
and stable execution-scoped identity. A stopping refusal names the rule and the
tool in that sentence. A hook that ends the turn or closes the session names the
tool and the hook's reason, as a hook notice. A deadline that settled its review
is a deadline notice. A review notice, a hook notice, and a deadline notice
may share one decimal; `noticeKind` says which decision the part is. Admission
checks each identity inside its own type. A question the person answered or
declined is a question notice: its text is the answer in words, and its
`answered` value holds the questions, every option and what was picked. A question
that ended without the person leaves no notice. The gateway upserts selection with its later
local write evidence before the agent-stream adapter renders it; it is not a
permission decision, provider message, tool failure, or execution status.
`ui/transcript.tsx` renders a turn's terminal status once at row level,
independently of whether that turn contains text. The desktop transcript
keeps that status and the gateway's diagnostic as separate marks
(`workspace/model/transcript.ts`).

### Packaged gateway lifecycle

The shared LaunchAgents/systemd service directories retain their existing safe
read/search modes while Nessa definition files remain private ([ADR 688](../adr/688-shared-service-directory-permissions.md)).
Claude directory saves share the gateway's serialized publication owner, including
durable rollback. Its owned transaction retains `Arc<Gateway>` and the injected
settings store through native receipt settlement even when command waiters drop;
publication regression corpus (`src-tauri/tests/gateway/application/claude_publication.rs`)
covers installed-command, durable, live and journal agreement. Linux replacement
validates the actual prior configuration
and reuses a generation only for the complete desired command ([ADR 689](../adr/689-linux-service-definition-replacement.md)).

- `pnpm desktop:smoke` runs the `NATIVESMOKE-001` story
  (`verification/eval/desktop/stories/native-window-smoke.ts`): the desktop
  window mounts, completes a turn and opens and ends a terminal with no errors.
  It runs in Chromium with a fake desktop host. The built Linux window and its
  WebKitGTK engine are covered by `BUILTAPP-001`.
- `pnpm eval:native` (`verification/eval/src/native-build.ts`) packages an older
  and a newer `.deb` with signing keys made for that build and puts them in
  `target/eval/native`. The stories of the
  [built Linux app](../../design/features/desktop/built-linux-app.md) start the
  older one through `verification/eval/desktop/native-app/`: the update, a turn,
  app packages and the vault. The `linux-desktop` job runs them.
  `src/host/load-fallback.test.ts` owns the embedded fallback's surface and
  window-size rules in the frontend jsdom gate, and
  `verification/eval/desktop/stories/load-fallback.ts` measures where it lands
  on a stage larger than the window, in Chromium.
- `scripts/desktop/stage.mjs` resolves one named stage for the Tauri command and its Vite child. Vite records the stage beside the assets it builds; `src-tauri/build.rs` resolves Tauri's effective base, platform, and `TAURI_CONFIG` layers and reads that record from the `build.frontendDist` Tauri will embed. It refuses a frontend whose stage differs from the host bundle stage, and the host accepts only an equal runtime `NESSA_STAGE` override.
- `scripts/desktop/prepare.mjs` selects runtime preparation on macOS and Linux;
  Windows leaves it disabled.
  `runtime-layout.mjs` owns the executable names used by assembly, signing, and
  bundle verification. `prepare-runtime.mjs` owns the shared native-target check,
  locked ACP harness installation, model data, and manifest publication after
  platform finalization and fingerprinting. `prepare-node.mjs` owns the pinned,
  hash-verified Node archive and safe extraction of Node plus its license for both
  platforms. Its cache objects are named by the pinned digest and published once
  from a verified private stage. Existing invalid, oversized, or nonregular
  objects are preserved and refused with their exact path; preparation never
  repairs or removes them. Exclusive publication coordinates cooperating build
  processes, while a same-user process with cache write access can still replace
  an object after one invocation has returned. `prepare-macos.mjs` supplies Apple signing; `prepare-linux.mjs`
  requires native x86_64 GNU/Linux and probes each executable without starting a
  service. A Linux build bundles that prepared resource into a `.deb`, exactly
  what a Linux release builds, and refuses `--bundles` and `--no-bundle` before
  compiling. `verify-linux-bundle.mjs` checks the runtime inside the `.deb` this
  build wrote; it is the Linux counterpart of `verify-macos-bundle.mjs`.
  `install-linux-build-deps.sh` is the one list of Ubuntu packages that CI and
  the release build against. Native Linux CI uses the explicit Ubuntu release
  baseline, with its Rust cache keyed by distribution to avoid reusing binaries
  built against a newer glibc; `ci-harness.test.mjs` checks that agreement and
  retains the `desktop:smoke` command. Its bare-Node
  [prerequisite reader](../../scripts/desktop/workflow-prerequisites.mjs) checks
  any run block that mentions a desktop build against the earlier shared installer in the
  same job. Literal non-Linux hosted runners and exact step guards can
  exclude Linux; unresolved runner expressions cannot. The reader checks
  the repository's block job and step layout; it does not expand matrices,
  follow indirect scripts or parse shell, so a mention in an echo, comment
  or heredoc counts as a build.
  `release-assets.mjs` names what each
  release target publishes and its updater key: one per macOS architecture,
  and `linux-x86_64-deb`. Windows has no preparation.
- `scripts/desktop/runtime-fingerprint.mjs` identifies that complete prepared tree, including model data and installed ACP dependencies; its adjacent tests cover content, layout, and relocation.
- `src-tauri/src/gateway/application/` is the single owner of retryable startup, its revisioned projection, retained cleanup candidate, and automatic-quit dispatch authority. `gateway/domain/value_objects/lifecycle_journal.rs` validates the immutable `Intent`, `JoinedRequest`, `EffectPlan`, `EffectCompletion`, `Observation`, and `Outcome` chain with contiguous sequence, one namespace and target, operation-specific agreement between old identity, desired target, label and cleanup scope, increasing observation versions, and a distinct physical result. No outcome can settle a plan whose primary completion or observation remains unresolved, and terminal cleanup must agree with the physical result. `gateway/infrastructure/reconciliation_audit.rs` acquires the private config root, journal child, and retained directory as one transaction, retaining exact rollback authority for each newly created component until the retained binding succeeds. It then holds one stage-wide lock while it validates every final record, writes deterministic immutable names, and derives a delivery receipt only after retained-directory sync, binding and exact file read-back. Before a current attempt opens, the host settles the sole restored intent or missing observation/outcome; each native adapter decides which fresh state it closes on (the domain requires only an observation for an intent with no plan), and recovery retains the exact pending step and completion. The journal lists the steps an interrupted attempt must settle; macOS recovery settles them without running any command, adopts only an exact planned target, and otherwise closes failed, reading launchd and health through the injected `Launchctl`. Every launchd read and command in the macOS adapter goes through that one seam — status, health, bootstrap, bootout, and the agent-stop and retirement signals — with `NativeLaunchctl` as the production adapter; the stale, legacy and unavailable registrations leave through one journaled `unload_service` step. A published generation is validated inside the acknowledged `reuse-staged-runtime` plan. An unpublished generation prepares its data directory before the plan; Ready is published only after the empty-cleanup `stage-runtime` plan is accepted, and endpoint and credential reads return then. Desktop quit against that ready gateway does not wait for the copy. While the copy runs, a join onto that attempt takes the writer gate back for its journal append. The copy starts after that, and the attempt records its real completion before the outcome. Recovery of that plan settles it without replay and without pruning a directory the staging thread may still hold. Newly created private ancestry is rolled back deepest first only while each retained name still has its original identity and remains empty. Bootstrap likewise predeclares an exact bootout contingency. Each contingency is owed only when the journal holds its step's result and observation and that result is not success; the live path runs it only then, after fresh proof for a bootout that the intended target still owns the label, and runs nothing after a failed delivery. The next successful registration prunes what an interrupted attempt left, and a matching staged runtime is reused under `reuse-staged-runtime`. LaunchAgent definitions are converted through pipes, written to exclusively reserved private files, and published with anchored replacement before the directory durability fact is recorded. Quit records `DesktopQuitPolicy`/`DesktopHost`, carries one monotonic deadline through lock acquisition, dispatch, and each terminal-outcome delivery attempt; the outcome owner retains a returned error or panic, any retry denial or second failure, and the settled physical result together. The session atomically consumes a matching identity/version proof immediately before `launchctl`; manager acceptance and the fresh post-command observation remain separate. Concurrent startup callers still share one receipt owner, while physical reconciliation and audit delivery remain independent facts. `gateway/infrastructure/commands.rs` exposes startup state only to bundled windows (`BUNDLED_WINDOWS`), and owns `GatewayReader`: who may read the endpoint and the surface credential, the desktop window only once startup is ready (#419). The macOS adapter distinguishes managed, legacy, and foreign processes and requires the expected health fingerprint, generation, runtime-instance UUID, and launchd PID before readiness. `macos/generation.rs` allocates service generations; unfinished bootstrap authority remains in the same stage lifecycle journal.
- `src-tauri/src/gateway/infrastructure/linux/` owns the packaged Linux systemd user service. It refuses hosts without the account user manager, the owned `UnitPath`, the root-owned non-symlink `/usr/bin/env` launcher, or pidfd support before admitting an intent, and it repeats the UID, desktop-injected XDG config/data/state roots, pidfd prerequisite, manager owner, and path authority checks before native effects. Every refusal before intent acknowledgement states that Nessa made no service change. Linger is not required: the unit runs while its user is signed in. Linux lifecycle journals live under `XDG_STATE_HOME` (or `~/.local/state`), while definitions and immutable runtimes remain under their XDG config and data roots. It publishes a private immutable runtime and an acknowledged rendered-definition digest, plans data-directory creation, then publishes an identity-checked `default.target.wants` link and confirms enablement through `GetUnitFileState`. The unit passes the configured data root as `NESSA_DATA_DIR`; the server adds the stage and instance, so both sides name the same data directory. An installed exact owned unit that is inactive/dead with no process and no endpoint advertisement — a server that recorded a startup failure it will not retry and exited zero — is admitted like a fresh install with its installed bytes as the prior definition; on that path and a fresh install, each definition, reload, and start effect first confirms the unit is absent or has no process; every other installed unit without a corroborated endpoint is preserved. Definition and link publication predeclare transaction cleanup, run it even when completion delivery fails, retain cleanup failure beside the audit failure, and remove only the exact owned unpublished temporary. Start and stop use non-replayable `fail` jobs: the returned manager owner, unit, operation, mode, object path, and numeric job ID must agree with the plan and matching `JobRemoved` signal. Audit delivery failure after enqueue cannot cancel terminal waiting or fresh observation. The command result and a fresh typed physical state are separate facts: start succeeds only for the exact active target with native manager, invocation, PID, definition, endpoint, and link evidence, judged once the forked server advertises, the unit leaves `activating`/`running`, or the ready deadline passes, while stop succeeds only for absent or inactive/dead state. Replacement keeps the old link and runtime, journals the retirement request identity, opens a process handle through the injected pidfd seam immediately after snapshot A, requires the gateway's durable request/result acknowledgement tuple, then checks snapshot B and liveness immediately before signaling that held process. Quit uses the same seam and carries the handle through corroboration to the consume-once proof and signal. Recovery uses the admitted definition digest rather than current candidate inputs, records closed systemd states, closes an intent with no plan on whatever it freshly observes because no plan authorized no effect, closes settled plans on their last durable observation, treats an exact owned render of another target as a definition not yet replaced, never replays an unacknowledged D-Bus enqueue, and preserves ambiguous names and identities for diagnosis.
- `src-tauri/src/linger/` owns the Linux setup offer. It is not part of systemd reconciliation: registration does not read or set linger. `show` is the only logged-out claim, and it follows the latest logind read ([ADR 217](../adr/done/217-linux-linger-at-setup.md)). The live adapter runs only as the ignored `linger_live` test, for the throwaway user `lt`, when `NESSA_LINGER_ACCEPTANCE=1`.
- The agent's `PATH` is decided, not inherited, and every gateway decides it for itself. `crates/nessa-login-shell` holds the value, `SearchPath` (absolute entries only, bounded, no control characters, and `excluding` the staged runtime directory so Nessa's bundled `node` never shadows the one a project pinned), and the adapter, `AccountLoginShell`, which asks the shell named in the account record rather than inherited `SHELL`. zsh is asked `-i -l -c` once, since for zsh that reads `.zshenv`, `.zprofile`, `.zlogin` and `.zshrc`; bash is asked both `-i -c` and `-i -l -c`, because no single bash reads `.bash_profile` and `.bashrc`, and the answers are combined (macOS puts the login answer first to match Terminal, Linux the interactive one); any other shell gets `-l -c`, which is also the fallback when nothing else read the login files. The shell runs from the account's home with a cleared environment, `TERM=dumb`, no stdin, its own session and process group, a 5 s deadline per probe inside one 10 s budget, a bounded read, and random markers around each printed value; a shell past its deadline is killed with its group and reaped. Besides `PATH` it prints the values of the provider selector and plumbing variables the agent descriptors list (`LaunchFacts::shell_environment`) and, for credential variables, only whether each is set. `HostEnvironment` in `crates/nessa-gateway-machines/src/agents/application/host_environment.rs` owns the capture and its generation: one capture at a time, a Re-check cancels and joins the running one first, a superseded answer is dropped. `crates/nessa-server/src/composition/agent.rs` gives the ACP child the captured `PATH` followed by the gateway's own entries, or the gateway's own `PATH` while no capture is ready; MCP servers and the background-task runner get the first settled capture's, waiting for it as each one starts (`StartupSearchPath`), while the gateway already serves; startup itself waits, bounded by the budget, only for an agent configured by hand without a key on a gateway without bundled agents, and to finish closing a thread the last gateway was stopped in the middle of. The desktop host's SSH hosts use the same adapter for the `PATH` they run `ssh` with.
- `protocol/defaults/gateway-exit-codes.json` is why the gateway process stopped, said across the process boundary. `crates/nessa-gateway-host/src/core/exit_code.rs` maps each `RunError` to a code from that table — the match is exhaustive, so a new fatal error does not compile until it has one — and `Termination::report` exits with it; `RunError::Registry` keeps the credential-registry failure typed rather than flattened into a string so it can choose its own, and `RunError::Dataset` does the same for a gateway-scope store holding what this build cannot read — conversation metadata at another version or not a database, a browser-session journal replay refuses (`datasetRefused`, never retried; [ADR 202](../adr/todo/202-versioned-local-datasets.md)). A receiver journal that is absent while an enrollment still owes cleanup is `receiverJournalMissing`, also never retried, and is not reported as damaged data. `src-tauri/src/gateway/infrastructure/macos/startup.rs` includes the same bytes and reads the code back from what `launchctl print` reports as the service's last exit. It never parses the log: a message can be reworded, a line can belong to an earlier run in the same append-only file, and a healthy launch mentions the same subsystems a failing one does. The log tail goes to the app's log as evidence and decides nothing.
- Not every failure is worth restarting for, and launchd cannot be told which. Its only exit condition is `KeepAlive: { SuccessfulExit: false }` — restart unless the process exited with status zero — with no condition on *which* non-zero code, verified against launchd on macOS 26 rather than read off the man page alone. So `crates/nessa-gateway-host/src/core/restart.rs` decides, on the typed fatal error, whether starting again could end differently: a configuration this build cannot parse, a credential registry it cannot read and a prepared runtime that is missing or not the one the registration was fingerprinted against cannot, while a held registry lock, a taken port, I/O and anything whose only evidence is prose can.
- Exiting zero to stop those restarts is not a diagnostic decision, because nothing will start the service again afterwards except the desktop host's next reconciliation, and the only thing that authorizes *that* is `logs/gateway-startup-failure.json`. So `core/error.rs` publishes the record — durably, under its own name, directory synced — and only then chooses the ending: published means exit zero, and a publication that failed keeps the non-zero code from the shared table, because launchd going on retrying is the old loop and survivable while a silent exit zero is a service nobody can start again. A credential-registry refusal audit is separate evidence: its success never authorizes zero, and its failure stays beside the original registry fault while the managed recovery record independently decides the ending. `core/launch.rs` decides who may do any of this: `Launch::Managed` is resolved once at the process edge from the command launchd is configured to run plus the service generation only the host's plist sets, and only it bounds the log, publishes a record, or forgets one — and only one its own generation wrote. A `nessa server` someone runs in the same data directory while diagnosing exactly this problem is `Standalone`: it keeps the table's non-zero exit codes, so scripts and other supervisors still read a failure as one, and it leaves the registration's recovery evidence untouched. `macos/startup.rs` corroborates the record against the registration being reconciled before it decides anything: it ends the readiness wait for a process launchd is not going to replace, and it is what lets the host boot out and retry a service that gave up, which is otherwise loaded and dead forever even after its cause is repaired. The reason and the exit code it carries must agree with the shared table, or it describes no run the server could have had. A record shown in a sentence is corroborated too, but decides nothing.
- Zero is also what a process that served and was asked to stop would ordinarily exit with, and under this `KeepAlive` that would permanently disable the service: a gateway killed from Activity Monitor or with `kill` would never come back, and only a hand-run `launchctl bootout` could make it startable again. So `core/ending.rs` gives a managed launch's clean stop the table's `stoppedOnRequest` code instead, and launchd brings it back a throttle interval later — which is what it did before the exit status meant anything. `launchctl bootout`, which is how that service is actually stopped, unloads the job before the status is read, so the service that is meant to stop still stops; both were verified against launchd on macOS 26. A standalone server still exits zero when someone stops it.
- Once the ending is reported, `crates/nessa-server/src/bootstrap.rs` waits three seconds at most for blocking work that is still running and then exits without it. A call into the system can wait for a person: a Keychain read that macOS asks about returns only when the prompt is answered, and no timeout around it ends the thread it is on. The gateway's own shutdown runs before this, with its own limits; whatever blocking work is still running then gets these three seconds, and the log says when that wait ran out.
- `crates/nessa-gateway-host/src/core/log_file.rs` keeps `gateway.log` within a size bound at every start: over the limit, the contents go to `gateway.log.1` and the log is emptied in place. launchd opens that file itself and hands the process the descriptor, so renaming it would strand both descriptors on the renamed inode and leave `gateway.log` missing until the next spawn; emptying the same inode keeps them. launchd opens `StandardOutPath`/`StandardErrorPath` with `O_APPEND` (verified: `F_GETFL` reports `0xa` on fds 1 and 2 of a launched job), so the next write lands at the new end rather than back at the old offset. Only the process whose own stderr is that file rotates it, matched by device and inode. A single long-lived run can still outgrow the limit before its next start; there is no rotation thread. The subscriber asks for colour only when stderr is a terminal, so a log launchd wrote carries no escape sequences.
- Every advisory file lock is released by unlocking, never by closing alone. An `flock` belongs to the open file description, so a subprocess forked while one is held inherits a descriptor onto that same description and keeps the lock until it execs — `O_CLOEXEC` closes the descriptor there, not at the fork. Closing ours would leave the file locked by a `uuidgen` or a `launchctl` that has no interest in it. `NamespaceLock` (gateway reconciliation), `Journal` (browser sessions), `RegistryLock` (credentials) and the SDK's session `Lease` each unlock on drop for that reason, and `control.rs` has a test that reproduces the shape with `dup` rather than a fork to race against.
- One gateway per stage and instance is enforced three times over, and each layer catches what the one above it cannot. launchd allows one loaded service per label, and the label carries the stage and instance. The per-label reconciliation flock in `Library/Application Support/Nessa/gateway-locks/` serializes two hosts reconciling the same label. The credential registry's own lock — taken with `try_lock_exclusive` and held for the life of the store, over a registry that is itself per stage and instance — refuses any second gateway process, including a hand-started `nessa server` that launchd knows nothing about. That refusal has its own exit code (`alreadyRunning`), because reported as a registry fault it reads as corruption when it is the exclusion working.
- An update never runs two gateways at once. A stale managed service is asked to retire over `SIGUSR2`, must durably acknowledge with matching identity before anything else happens, and is only then booted out; the replacement is bootstrapped after that. A retirement that is not acknowledged returns an error with the old service still running, rather than booting out on a hope.
- `startup.rs` reads `launchctl print`'s exit fields in the shapes launchd actually prints, checked against it rather than assumed: `last exit code = 0`, `(never exited)`, a bare number, a sysexits number annotated as `78: EX_CONFIG`, `last terminating signal = Segmentation fault: 11` (which replaces the exit code line rather than joining it), and `last exit reason = JETSAM_…`. A missing program is launchd's own `78: EX_CONFIG`, not the 126 or 127 a shell would report, so that is what names an unlaunchable runtime. A signal outranks an exit code, and a signal line that cannot be read resolves to unknown rather than falling back to a code it contradicts.
- Readiness stops waiting once three consecutive half-second checks agree the process exited and was not replaced, well inside launchd's five-second restart throttle, so a crash loop reports in about a second and a half instead of at the seventy-five-second deadline. A live process may take sixty seconds to answer and still succeeds. The port, launchd and the clock reach it through `ServiceWatch`, so the timing is tested rather than asserted: a fake advances a virtual clock when the loop sleeps and records the instant of every `launchctl print`. That covers a slow-but-healthy start keeping its whole deadline, a crash loop giving up inside two seconds, a process returning between deaths restarting the count, and the subprocess staying spaced at the liveness interval rather than running every poll. Changing any of the three constants fails those tests. The panel gets one sentence, naming the cause when the server named one, and the exit status, log tail and readiness message go to the app's log. An exit line the host cannot read resolves to unknown, which never shortens the wait; the deadline is unchanged for a process that is alive.
- `src-tauri/src/gateway/infrastructure/macos/staging.rs` copies the bundled runtime to private immutable per-label/fingerprint directories, removes removable bundle-supplied extended attributes, syncs both cloned and byte-copied files, and verifies full-tree parity with the packaging digest before the exclusive rename. A published generation is validated before any service change. An unpublished generation is launched from the bundle first; the server advertises that launch's fingerprint only when the tree digest matches it. Its copy is published after that service is up, once the empty-cleanup `stage-runtime` plan is accepted, and surface readiness does not wait for the copy to finish. The copy is one `clonefile` of the source tree, then one thread sealing each directory (mode `0700` and the same extended-attribute normalization as a file) and each file, then `sync_all`; a volume that cannot clone copies one file at a time. Progress counts files whose `sync_all` has returned and is a host event separate from gateway startup. The host retains the latest report, and a bundled window that subscribes afterwards reads that snapshot. The injected launchd adapter remembers a successful validation only for the exact path, fingerprint and private root directory filesystem identity, so later reconciliation does not hash the full tree again; a different or replaced generation is validated normally. Existing versions are retained. A published generation's launchd arguments name that directory; an unpublished generation launches from the bundle, and its copy starts only after the data directory is prepared and the empty-cleanup `stage-runtime` plan is accepted. No search path derives from it — the gateway addresses `nessa`, `node`, the ACP entry and `nessa-mcp` absolutely, so the staged directory is on neither the service's `PATH` nor the agent's. Tests cover cache identity, cross-language Unicode/framing parity, private permissions, symlinks, rejected special entries, normalized file and directory metadata, corrupt/existing versions and interrupted attempts.
- `src-tauri/src/gateway/infrastructure/macos/pruning.rs` collects the staged versions nothing can be running, under the same per-label lock, once the service has advertised its identity and been reported ready. `removable` is the whole rule and is pure: a published fingerprint directory goes only when it is neither the registered nor the running version and neither an unanswered retirement request nor an unacknowledged fence names it. `RetirementEvidence` carries `retired` for exactly that distinction: admission fencing needs only a recorded cause, while collection needs to know whether the old gateway finished and was booted out. An interrupted `.staging-` attempt goes because holding the lock means nobody is staging; every other name is left alone. `RuntimeVersions` is the directory seam, so the rule is tested without a filesystem and the real `LabelDirectory` revalidates each entry as a directory this user owns before removing it. No single entry can stop the pass: a refused removal, an entry the directory will not yield, and an entry with no valid text name are each reported and stepped over while the recognised versions beside them are still collected. Only a directory that cannot be listed at all ends the pass. What is reported is typed rather than a message string, so each line says what actually happened: a path appears only for an entry a removal was really attempted on, and a lossy rendering of an unusable name is never presented as somewhere to look. Failures are reported with their path and never reach registration's result. Reconciliations that return an error collect nothing, because the version they were replacing may still be running.
- `crates/nessa-conversation/src/desktop_runtime/` owns validated upgrade correlation, the admission-and-cleanup retirement use case; its private request/result/audit files are in `crates/nessa-conversation-local/src/desktop_runtime/`. A managed old gateway stays alive until it has durably acknowledged retirement; launchd performs replacement only after that acknowledgement.
- `crates/nessa-server/src/composition/desktop.rs` bootstraps private local access and injects bundled provider paths. Before desktop health is published, the configured fingerprint must be both the manifest field and the packaging digest of the tree being served. Managed OpenCode launch resolution remains live in `composition/current_agent.rs`.
- `settings.stopAgentsOnQuit` controls agent cleanup on desktop exit; launchd owns gateway lifetime independently.
- `settings.onboarding.completed` records that first-run setup finished. `src-tauri/src/lib.rs` opens the setup window only when it is false. `panel::finish_setup` owns the whole handoff and its order — summon Nessa Panel (`ToPanel::SetupFinished` on the link, which launches the panel app when it is not running and waits until the message is on the connection), record completion, close the setup window — in the Nessa process that outlives that window; a panel that cannot be reached abandons the handoff and writes nothing, while a refused write is logged and the close still happens. `src/host/window.ts`'s `finishSetupWindow` is a single invoke of it, carrying only whether setup was finished or left (`isOnboardingCompleted`), and maps the reported steps onto the `SetupHandoff` outcomes. `src/onboarding/application/setup-recovery.ts` decides what the setup window shows when it is still there afterwards: a panel that never came up offers the handoff again, a panel that came up over a window that would not close offers only that window's close. The `Destroyed` handler in `lib.rs` is a safety net for dismissal and crashes, not the handoff's cleanup path. The debug-only tray item, in Nessa Panel, asks Nessa (`ToNessa::RestartSetup`) to clear the flag through `panel::restart_onboarding`.

### Updating the app itself

- `src-tauri/src/updater.rs` asks the release endpoint in `tauri.conf.json`
  (`plugins.updater`) when Nessa starts and then again and again, as
  `design/features/host/updates.md` says, spawned from the end of `main.rs`'s `setup`
  so it cannot delay the panel or first-run setup. Its `offer` is the whole rule
  and is pure: only a newer published version produces anything, while being
  current and a check that did not complete both produce nothing at all. A failed
  check is expected (an offline machine) and goes to the log, never to the screen.
- The panel is the only surface, and the tray has no update item at all. A found
  release is kept in `updater::Announced` and sent to the panel window alone
  (`host::UPDATE_AVAILABLE`); the panel also asks for it on mount through
  `updater::available_update`, because the check can finish before that page has
  listeners — or while the panel is closed, in which case the update simply waits
  there. Both read the one value the host holds. No dialog, prompt, or window is
  involved, and setup is a different window, which is what keeps the check safe
  to run while setup owns the screen.
- `src/panel/application/update-surface.ts` owns everything the panel decides:
  the notice above the composer, the tab the install opens, the download's line,
  and the dismissal. It is pure and tested beside itself. Dismissal is scoped to
  a version and to a launch — it lives in the panel's own memory and is never
  written down, so a newer version notices again and the same one does not until
  the app restarts. `src/panel/adapters/use-update.ts` is the wiring: three host
  subscriptions, the question on mount, and the invoke that starts the download.
- The check, the download, and the install all run in the host process, so the
  webview neither calls the updater nor reaches the endpoint: `install_update`
  is an app command, so no capability grant and no `connect-src` entry exist for
  it. `src-tauri/capabilities/` stays as it was.
- Progress comes from the plugin's own chunk callback, throttled by
  `updater::worth_reporting` to one event per whole percent — or, when the server
  declares no length, one per 256 KiB — so a real artifact does not send
  thousands of IPC messages at a bar with a hundred positions. A download the
  server did not measure draws an unmeasured bar rather than a made-up
  percentage.
- A refused install is the one update failure that reaches the screen, because it
  is the one somebody asked for: `host::UPDATE_FAILED` turns the tab's line into
  a plain statement and a retry, and the update goes back in its slot so the
  retry has something to download. A refused *check* stays on stderr.

#### Watching the update flow locally

One recipe. It publishes nothing and needs no release build.

- **`NESSA_FAKE_UPDATE=<version> pnpm app` — the decision, with no network.**
  A debug build reads the variable and answers the check from it instead of
  asking the endpoint, so the panel's notice offers 9.9.9 within a second of
  launch, with no server, no artifact, and no signing key. It is the inner loop
  for `updater::offer`, the notice, the tab, and the dismissal.
  `updater::simulated` is the whole rule: a `major.minor.patch` of digits is
  announced, an unset or empty value is an ordinary run, and anything else is
  reported on stderr and falls through to the real endpoint — the value becomes
  the notice's own text, and "Update available / banana" claims something no real
  check could have found.

  Nothing is faked beyond the answer. There is no release behind the offer, so
  taking the install downloads nothing, installs nothing, and restarts nothing;
  it travels the same `UPDATE_FAILED` path a refused download does, so the tab
  says so rather than sitting at nought per cent. Everything this path needs
  — `SIMULATED_UPDATE`, `simulated`, `SimulatedReleases`, `SimulatedUpdate`, and
  the two call sites — is `#[cfg(debug_assertions)]` and is not compiled into a
  release build at all, the same shape as `tray.rs`'s `SHOW_SETUP_ITEM`. A
  shipped app that can be told an update exists is one an attacker can tell that
  to. The tests are gated the same way; `cargo clippy -p nessa-app --all-targets
  --release -- -D warnings` is what proves the release arm still builds clean
  with none of it present.

  It does not touch the endpoint, the manifest, the download, the signature, or
  the install. It is the panel and the decision, nothing else — including the
  tab's refused state, which is the one part of a real download it can show.

#### Verifying the updater before a release exists

This needs a gate, because the updater has one failure that cannot be repaired after
shipping: if `plugins.updater.pubkey` is not the public half of the key releases
are signed with, every shipped build rejects every update forever and the only
remedy is a manual reinstall by every person who installed it. No later release
can fix it, because no later release can be installed.

- `src-tauri/tests/updater_key_pairing.rs` is the key-pair gate, and it is fast
  and automatic. It signs a fixture with the release private key through
  `pnpm tauri signer sign`, then verifies that signature against the pubkey read
  out of `tauri.conf.json` — read, not copied, so the gate cannot drift from what
  ships. It verifies through `minisign-verify`, a `[dev-dependencies]` entry and
  the same crate `tauri-plugin-updater` resolves to at runtime, decoding the
  base64 wrappers and allowing legacy signatures exactly as the plugin's
  `verify_signature` does; a pass is the real verifier saying yes. Nothing about
  it is compiled into the app. `scripts/desktop/config.test.mjs` still checks the
  key's *shape*, which a well-formed key from the wrong pair passes.

  A *mismatch* fails everywhere, unconditionally. The private key is absent from
  an ordinary `cargo test`, and that prints a loud multi-line skip naming what
  went unverified rather than a quiet pass. Wherever the key is present — above
  all the release workflow, which holds it as `TAURI_SIGNING_PRIVATE_KEY` — set
  `NESSA_REQUIRE_UPDATER_KEY_PAIRING=1` and the absence becomes a failure too, so
  a release cannot be built on a runner where the secret silently went missing.
  A release job must run this test with that variable set before it bundles.

- `scripts/desktop/updater-manifest.mjs` holds the `{os}-{arch}` target key the
  plugin looks up, the manifest fields and the artifact locations.

  Redirection is a build-time `--config` merge and nothing else. The shipped
  `tauri.conf.json` keeps the GitHub endpoint and gains no switch: a setting that
  redirects the updater is a setting an attacker can redirect it with.

  `APPUPDATE-001` runs the download, signature check, install and restart in the
  packaged Linux app. On macOS they are tried by hand: run `pnpm app:build`, then
  `node verification/eval/desktop/native-app/update-harness.ts`, which signs and
  serves that build and prints the command for the older one. Its `--check-only`
  serves a manifest with nothing behind it for a dev run.

  What the gate does not cover: that the release workflow signs with the key the
  gate was run against (run the gate *in* that workflow), and GitHub's release
  hosting, redirects, and TLS, which only a published release exercises.

The first update from a gateway that predates retirement acknowledgement uses a
single explicit legacy bootout after its sole listening PID matches the exact
loaded launchd service PID. A listener
found only by port is never stopped. Later updates exchange correlated records in
`gateway-upgrade/` under the running gateway's namespace, fence new conversation
commands, join admitted commands, close owned agents, record the transition, and
then replace the service definition. Failed or contradictory acknowledgement
preserves the old process. An admitted retirement cause fences admission even when cleanup or audit fails;
that evidence forces a stale-service retry and, with one exception, never
authorizes bootout. A result that did not retire names why, as `refusal` from
`protocol/defaults/gateway-retirement-refusals.json`. The exception is
`data_missing`: nothing the gateway started still holds resources, by the SDK's
own cleanup fact, and the gateway's conversation data is gone. The host then stops the
old service itself: launchd unloads it under its own plan,
`unload-unretirable-service`, and systemd stops the unit with its ordinary stop
step (ADR 221). A pending
request for the live instance/generation also forces retry if result publication
failed; stale requests for other instances or generations do not. Successful
results retain the original validated lifecycle principal, cause, and correlation as durable retirement fences;
fresh requests never delete them, and the host syncs a correlated success before
bootout. Installation failure preserves the desired registration and any loaded
replacement for forward recovery, without restoring an old definition or stopping
an unretired new process. UI retry starts reconciliation again rather than
reusing an earlier startup error.

### Automated dependency guard

`pnpm architecture` checks frontend vertical imports and explicit Rust imports and
qualified references in SDK, auth, server, MCP, and desktop gateway
domain/application modules. Domain references cannot reach application DTOs,
adapters, runtime libraries, or OS effects; application modules
cannot reference concrete infrastructure/composition. Imports, expressions, types,
and attributes use the same boundary policy; comments and literals are masked.
The guard and its negative fixtures run in CI with bare Node. Standalone Tauri
discovery excludes local agent worktree copies. The retirement-refusal protocol
agreement test lives in `src-tauri/tests/gateway/infrastructure/retirement_refusal.rs`,
outside its domain value. This is a source-level path check, not a Rust module
resolver: macro expansion, names reached through aliases or transitive re-exports,
lifecycle ownership, and semantic DTO relationships still require compilation
and review.

`scripts/check-runtime-dependencies.mjs` separately follows Cargo's resolved
package IDs from the server, SDK, auth, local-storage, data, images, and MCP packages.
It rejects reachable Tauri desktop-framework packages under the default and
all-feature workspace configurations, including renamed and transitive edges,
while allowing the unrelated desktop application graph. Cargo metadata includes
dependencies for every target, with the features of every member joined. Each
package is therefore held to what `cargo tree` says it builds on its own, so a
feature only the server turns on, or another crate's test dependency, is not
counted against a client. The check and its Cargo fixture run once in the
platform-independent `gateway-contract` job with bare Node and Cargo.
`scripts/architecture/database-free-crates.mjs`, run by the same check, asks
Cargo about nessa-session-records alone and refuses a database, one of our I/O
tools or an adapter anywhere below it. It also refuses the session store
anywhere below nessa-sync-client.

### New-context layout from day one

Use `context/domain`, `context/application`, and `context/infrastructure` for new
Rust features. Application owns ports/DTOs and orchestration; infrastructure
translates external protocols and effects. Keep UI and transport entrypoints as
outer adapters. The existing TypeScript vertical uses `model`, `application`,
`adapters`, and `ui` for those responsibilities.

Create concrete owners and module maps even for a small first feature. Layout
is not a reason to invent a domain entity, generic runtime, or registry: a host
integration with no domain rules can begin with application and infrastructure.
Place each next real rule in its prescribed role rather than leaving everything
in one catch-all file. New MCP shell code is the small Rust example; the desktop
gateway context demonstrates an application port with native adapters. Older SDK
paths remain current until the coordinated TODO updates all consumers.

## Command-line surface

The panel and desktop CSS entrypoints compile Nessa UI's source with automatic
Tailwind scanning disabled. Their explicit `@source` roots include `src/`; the
shared package registers its components and composites. Backend writes therefore
do not enter the CSS watch graph. `scripts/tailwind-sources.test.mjs` exercises
the real Vite/Tailwind pipeline and HMR socket in disposable roots, checking
backend exclusion and positive app/shared UI updates in the existing script suite.
The post-hook fence orders Tailwind's direct full document reload; ordinary CSS
updates preserve document lifetime and are exercised explicitly alongside the
backend event. The UI-edit assertion matches the Vite-owned event timestamp and imported stylesheet
identity, so an earlier or unrelated module update cannot substitute for it. The
original intermittent packet remains unattributed.

Pinned UI preparation is owned by `scripts/ensure-nessa-ui.mjs`, with filesystem
and subprocess-seam regressions beside it in `scripts/ensure-nessa-ui.test.mjs`.
The calling checkout's `.vendor/nessa_ui` clone owns dependency installation and
package build artifacts. Preparation replaces a borrowed vendor link without
changing its target and refuses a symlinked `.vendor` parent before effects;
`nessa-ui-revision` remains the revision owner. The offline check reads the current
vendor and its nonempty regular package entry files derived from the pinned
manifests without preparing it. Missing entries direct the caller to the same
preparation owner; the check does not certify arbitrary content corruption or
private bundle chunks. See [the UI dependency](../../README.md#the-nessa-ui-dependency).

Developer worktree lifecycle is owned by `scripts/worktree.sh`. Manual sibling
worktrees and Claude Code's nested worktrees use different naming namespaces,
but both keep Cargo output in a real `target/` directory inside the checkout.
`scripts/worktree-target.test.mjs` covers creation, legacy migration, cleanup,
removal, invalid links, hook reopen behavior, and A/B/A artifact provenance.
The optional `sccache` process cache is the cross-checkout reuse boundary; Cargo
target directories are not shared by the recipe. `scripts/cargo-target.mjs` is
the one resolver used by scripts that build and then execute an artifact, so an
explicit `CARGO_TARGET_DIR` selects the same output for both steps.
It also owns reading Cargo's workspace description: the description grows with
the workspace and the checkout's path, so it is read with room beyond Node's
default 1 MiB output limit.
The worktree clean command separately resolves that effective value and permits
deletion only when it is the invoking checkout's ordinary local target.

The `nessa-server` crate builds the `nessa` executable. In `nessa-gateway-host`,
`cli/entrypoint/` parses commands, `cli/application/` coordinates token
requests through its gateway port, and `cli/infrastructure/` implements the
bounded local WebSocket adapter. nessa-server's `composition/cli.rs` wires the
adapter, clock, identities and stdout/stderr. `nessa doctor` adds `timings`
from `nessa-gateway`'s `core/local_timings.rs`, read from the log directory on this
machine and not sent. The gateway appends first-token samples
through `product/turn_timing.rs`.
`LISTCOST-001` records the chat list's WebSocket frames.
Tests mirror those responsibilities under `crates/nessa-gateway-host/tests/cli/`. `AUTHSMOKE-001` checks the
sign-in session, credentials and browser protection, and `TURN-001` drives a
conversation with attachments; both are stories in `verification/eval/`. Offline bootstrap
remains in `composition/auth_command.rs`; it requires explicit `--local` selection.
Cloud auth is reserved but not implemented. See [local auth](../guides/local-auth.md).

### Product wire generation

`protocol/product/meta.json` and `protocol/product/areas/{shared,people,machines,sessions,work,cloud,desk,services,databases,apis}/{schema,manifest,names,method-facts,surface-hints}.json`
own product transport shapes, `x-passiveReadTiming` phase budgets, method/event declarations,
names, method facts, and surface hints (with generated per-area `surface-catalog.generated.json`
files alongside each product area). `scripts/product-protocol/load-product.mjs` is the single
JavaScript loader that assembles the sharded files and rejects duplicate keys across areas.
Each `nessa-contract-<area>` crate embeds its own area's `schema.json`, `manifest.json`, and
`surface-catalog.generated.json` via `include_str!` under `nessa_contract_<area>::schema`.
`nessa-product-values::schema` embeds `meta.json` and `areas/shared/{schema,manifest}.json`
with pure zero-I/O assembly helpers, and `nessa-gateway::product::schema` assembles the full
merged `v1()`, `manifest()`, and `surface_catalog()` views across all areas.
Generation publishes the read/delivery phases and their sum with
the client allowance to both languages. The socket consumes those phases;
TypeScript passive APIs and the default Rust example consume the request floor.
Actual API/socket timing and larger-response correlation evidence lives in
`packages/nessa-client/src/presentation/passive-read-deadlines.test.ts`.
The generator and check
entrypoints in `scripts/` use `scripts/product-protocol/` for external Rust type
mapping and the resolved sync-engine's machine-readable `wire_contract` export.
`scripts/product-protocol/outputs.mjs` lists the generic and product outputs.
The generators use these paths to publish files, and the pre-push planner uses
the same inventory to select the drift check.
`wire-shape-schema.mjs` admits the reachable current wire grammar before
`rust-wire-shapes.mjs` emits Rust from admitted forms. Adjacent compiler tests
compare actual generated Rust with Ajv; generation fixtures enforce refusal
before publication. Both suites run in the existing product protocol check.
Annotated identifier byte caps derive from that owner; generator `--check`
refuses a stale schema. The adjacent core-contract tests run through the existing
product protocol check. Cargo's reported target directory owns artifact location;
the export builds in its `wire-contract` subdirectory.

`protocol/product/meta.json` (`names`) and `protocol/product/areas/*/names.json`
list every method, event and permission, the client
call of each method, and the words a name may use
([one set of names](../../design/features/gateway/product-names.md)). A method or
event without a row there fails the product protocol check.
`scripts/product-protocol/names.mjs` holds the rules, and `names-input.mjs` reads
what they compare.

`protocol/product/meta.json` (`manifest`) and `protocol/product/areas/*/manifest.json`
currently generate method-name constants, the
advertised ready-method list and grant lookup. It does not generate a closed Rust
method identity or prove gateway dispatch. [ADR 921](../adr/todo/921-close-product-method-classification.md)
proposes that identity while keeping routing, response lanes, execution capacity and paired-admission
shape in the gateway.

The pure `crates/nessa-product-codecs/src/owner_phone.rs` mapper is shared by
server phone routes and native preparation. It consumes Auth's immutable source,
context/request constructors and complete consent publication.
`nessa-auth-pairing`'s `application/pairing/owner_phone_private.rs` and
`adapters/pairing/private_state/owner_phone.rs` reserve and restore original keys
under the existing private directory/operation/publisher owner. The core
`pairing/owner_phone.rs` consumes these ports without network, preserving the
original signed proof and refusing missing/incomplete restoration. Matching
fixtures live in Auth `tests/adapters/private_state/owner_phone.rs`, core
`tests/pairing/owner_phone.rs` and `crates/nessa-product-codecs/tests/codecs/owner_phone.rs`.
Auth's `application/pairing/owner_phone_adoption.rs` publishes the explicit local
adoption port and independent acknowledgement/failure receipts.
`adapters/pairing/private_state/owner_phone/adoption.rs` validates the actual
original, binds its immutable public lineage, then publishes its pending/issued
record. One shared public-field codec and joint relationship checker govern cold
selection; cold getters acknowledge the named original, while adoption validates
all offered selectors before its first acknowledgement. Generic enrollment writers
remain excluded from original scopes. Actual storage regressions live in
`tests/adapters/private_state/owner_phone_adoption.rs`. These Auth owners implement
local historical adoption. Core `pairing/owner_recovery.rs` consumes the same
combined private owner for actual pinned compact recovery, complete original/echo/
disclosure correspondence, explicit settlement and actual saved-record correlation.
`retained/owner.rs` structurally separates failed recovery from completed remote
facts and later independent settlement/purge failures; `retained/device.rs` runs
both inside the existing physical worker/permit. Current reader/product selection
uses the same freshly reloaded, correlated issued record. Generated Apple bindings
and app Send remain consuming integration work.

### One type per gateway method

`crates/nessa-product-values` holds what a gateway method is: `Method`,
`ErrorCode`, `SharedRefusal`, `Applied`, `ProductLane` and `NoParams`. It has no
IO, no runtime and none of our own crates below it.
`src/methods.rs` in the method's area crate implements `Method` once per
manifest method, and `packages/nessa-client/src/generated/product-methods.ts` is
the client's static barrel aggregating the per-area method maps under
`packages/nessa-client/src/generated/areas/*/methods.ts`.
`scripts/generate-product-protocol.mjs` writes the generated Rust and TypeScript
files through `scripts/product-protocol/rust-contract.mjs` and
`scripts/product-protocol/ts-contract.mjs`, using `method-types.mjs` for method
row shapes, `method-facts.mjs` to check `protocol/product/areas/*/method-facts.json`
(what a method changes, what a repeat does, and which errors are its own) for
`product-method-rules.ts` and `areas/*/method-rules.ts`, `method-groups.mjs` for
which group and action each method is from `protocol/product/areas/*/names.json` (and
which a plugin may call) in `product-groups.ts` and `areas/*/groups.ts`, and
`method-errors.mjs` for the enum each handler takes its codes from: the error
type of a method that does not list its own, and the limit for one that does.
Rules: [method contract](../../design/features/gateway/method-contract.md).

### The product contract by area

The gateway's API is nine crates, one per area: `crates/nessa-contract-people`,
`-machines`, `-sessions`, `-work`, `-cloud`, `-desk`, `-services`, `-databases` and `-apis`. Each holds that area's
shapes and errors (`shapes.rs`), methods and their names (`methods.rs`), event names
(`events.rs`) and bounds (`limits.rs`). The TypeScript client mirrors the same
area split under `packages/nessa-client/src/generated/areas/{shared,people,machines,sessions,work,cloud,desk,services,databases,apis}/`
(`types.ts`, `shapes.ts`, `methods.ts`, `method-rules.ts`, and `groups.ts` per
product area), aggregated by static top-level barrels (`product.ts`,
`product-shapes.ts`, `product-methods.ts`, `product-method-rules.ts`, and
`product-groups.ts`). Every file in them is generated, so there is nothing to
edit there: change `protocol/product/` and run `pnpm protocol:generate`. No
area crate or area client module names another product area.

A shape goes to the area whose methods and events use it. One that two areas use goes
to `crates/nessa-product-values` and `packages/nessa-client/src/generated/areas/shared/`,
with what the connection itself speaks. `protocol/product/areas.json` places only
what use cannot: a shape no method names, a bound, and the connection's events.
A line there that says what use already says is refused.
`scripts/product-protocol/areas.mjs` decides, `rust-contract.mjs` writes the
Rust files, and `ts-contract.mjs` writes the TypeScript area files and static
top-level barrels.

`crates/nessa-gateway/src/product/method_list.rs` is the one list of all methods: the
decoded params, the grant each needs and what the gateway advertises.
`crates/nessa-product-codecs` holds the reads, the phone sign-in, and an app window's
name and its server's error, which several crates translate the same way. The close policy (`ConnectionOutcome`) stays in
`crates/nessa-protocol/src/product_contract/`; the frames in its `src/protocol/`.
The conversation's error codes are mapped once, in
`crates/nessa-conversation/src/application/error_code.rs`, and both wire responses and
MCP app audit records use that mapping. Rules:
[method contract](../../design/features/gateway/method-contract.md).

### Record read benchmark

`crates/nessa-server/examples/record_read_bench.rs` times SDK saves and cold
and warm reads through `NessaRecordReadSource` after a storage restart, printing
one JSON report. It is a measurement tool, not run in CI; the
[steps per admitted read](../design/bounded-terminal-discovery.md#steps-per-admitted-read)
cite its numbers.

### TypeScript client

`packages/nessa-client/src` is split into layers. `CLIENT_FOLDERS` in
`scripts/eslint/client-layers.mjs` says what each may import, and lint holds
source files to it. Tests may cross layers.

| Folder | Holds |
| --- | --- |
| `generated/`, `protocol/` | The wire types and their checks (`generated/areas/*` sharded by product area behind static `generated/product*.ts` barrels) |
| `domain/` | Rules and values that need no connection, such as targets, stages and the [step of one call](../state/services/client/call.md) |
| `ports/` | What the client needs from outside, and the errors an adapter may raise. `ports/testing/` has the fakes, and the wire tests that the fake and the WebSocket both pass |
| `application/` | Connecting, reconnecting, sign-in and what a refusal means |
| `transport/` | The WebSocket, HTTP and private file adapters |
| `presentation/` | `client-groups.ts` makes the [groups](../../design/features/client/groups.md) from the generated table. |
| `entrances/` | Picks the real adapters. The only folder that does |
| `exports/` | Per-area public re-export barrels (`shared`, `people`, `machines`, `sessions`, `work`, `cloud`, `desk`) aggregated statically by `index.ts` |

The two HTTP ports, `ports/attachment-upload.ts` and `ports/mcp-resource-fetch.ts`,
share these terms. An adapter rejects only when no answer arrived. The status
always comes back. An upload body comes back only when it was small JSON, and a
resource body only for a `200`, cut off one byte past `maxBytes`. The caller of the
port decides what either means. After an abort, the ticket may
or may not be spent. A ticket is a secret and is never logged.
`application/client-files.ts` is that caller, at `client.files`.

The client has four entrances. `entrances/session.ts` puts a connected session
together, and `entrances/connected-client.ts` makes the client from it: `connect` for
everyone, and `connectWindow` for our own windows, which adds what only they use.

| Import | File | For |
| --- | --- | --- |
| `@nessa/client` | `index.ts`, `entrances/connected-client.ts` | Programs outside Nessa, in any host: connecting, the groups, the contract's types and the errors. Reads no files. Needs a credential, or a source for one, and a URL outside `dev`. In `dev` the URL falls back to `defaultUrl` |
| `@nessa/client/node` | `entrances/node.ts` | Node: the same, and it finds the local gateway and its credential file. A plugin's own server gets this one as `@nessa/client` (`scripts/desktop/app-client-bundle.mjs`) |
| `@nessa/client/page` | `entrances/page.ts`, `entrances/page-client.ts` | A plugin's page. It speaks to its window only, has no socket, and stays under a size limit |
| `@nessa/client/internal` | `entrances/internal.ts`, `entrances/guest-reach.ts` | Our own apps in `src/` and the evaluation suite, which never import `@nessa/client`. All of `@nessa/client`, and the parts we don't promise to others: `connectWindow`, limits, guest reach and hosted sign-in. `scripts/eslint/client-entrance.mjs` holds each side to its entrance |

`defaultUrl` uses port 7421, the `dev` port in
`protocol/defaults/gateway-ports.json`. An installed Nessa owns 7420.
`entrances/connected-client.test.ts` holds the two together.

### Device client core

`crates/nessa-sync-client` owns native device enrollment and retained sync.
Its [module map](../../crates/nessa-sync-client/README.md) connects the pairing
client, `read_only_sync` layers, executable composition, and matching tests.
The gateway links this crate without its `cli` feature, which holds the
example's command line and the retained-sync composition behind it; gateway
tests enable it as a dev-dependency (ADR 483, amended). The portable package
gate refuses any client dependency path to `nessa-server`, including renamed
and transitive edges. Both ends depend on `nessa-protocol` for shared rules.

The public `product` library owns an independent bounded protected pump over the
same canonical pinned TLS/OpenProduct handshake. `src/protected.rs` and its
deadline stream own shared incremental framing; `src/product/ports.rs` supplies
injected socket, independent interrupt and versioned wake ports. The original
request/ticket and settlement handles in `src/product/session.rs` retain capacity
through physical completion and final observer release; `src/product/worker.rs`
is the sole serialized writer/reader. Matching real TLS evidence is under
`tests/product/`. Actual Ready methods gate admission; this transport grants no
new credential purpose and changes no method payload schemas or cached authority.

The public `retained` library selects owner-device or granted-peer catalogue reads
through the existing source authorizer. `retained/follow.rs` is the live
`sessions.followView` feed on a new pinned session to the same gateway; it does not write
the checkpoint `RetainedCache::read` still copies. `retained/saved.rs` maps saved scope,
catalogue pages and transcript/progress/deletion values through the existing
private cache and passive projection, with no CLI, second fold or receiver.
Scope discovery and each page have separate snapshots; pages carry their actual
scope/progress/generation for consumers to compare. `retained/device.rs` composes
the existing enrollment worker and purge policy, collecting status/purge effects
inside physical admission and exposing original durable purge receipts separately.
The native adapter below provides generated Swift binding and linked library
execution. `retained/phone.rs` is the phone publication lease and catalogue
presence: a stamp reads only its lease instance and bound receiver, and a missing catalogue row
is not a tombstone. `retained/artifact.rs` fetches one held file through the
existing range owner and reports local integrity separately from a gateway
confirmation. Busy-range retries wait on an injected pause; `ThreadPause` is
the operating-system wait, and session composition supplies it. The product iOS application is not in this repository.
`src/outbox/` keeps a typed phone
send before `sessions.send` and reads `sessions.getReceipt` before any
later send; its ordering is [phone outbox](../design/phone-outbox.md). The phone
application and the desktop saved-tabs caller are later.

### Retained read-only example

`crates/nessa-sync-client/examples/read_only_sync.rs` starts the standalone example
through `crates/nessa-sync-client/src/composition/mod.rs`. Its `profile.rs` child admits the
bounded private profile and opens the device's private enrollment state; its
`device.rs` child pairs and reads the pinned enrollment status. Its `online.rs`
child admits each run by that status, composes the protected native session's
facades and the private cache after actual authenticated discovery; the
existing finite drivers own work. For `follow` it also adapts that connection,
driver and cache to the session port of `application/follow.rs`, the bounded
loop of one `sessions.followView`, whose newest view the session keeps in
`infrastructure/gateway/view_follow.rs` and whose lines
`entrypoint/follow.rs` writes.
Paths in this module map are relative to `crates/nessa-sync-client/src/` unless
a crate is named. The `read_only_sync/entrypoint/`
owns argument parsing and JSON output; its `online.rs` presents separate captured
checks, confirmed durable progress, transport and core/cache refusal evidence; `online/causes.rs` owns their sanitized
typed JSON presentation. `application/driver.rs` schedules finite
core passes, `application/offline.rs` owns the saved-read port, and
`application/reset.rs` exposes attributed reset receipts, and
`application/device.rs` turns a pinned status into a read or, through the
record store it gives the enrollment client, a purge before the record goes. The private
SQLite adapter under `infrastructure/cache/` retains catalogue values, SDK
checkpoints, pending physical records and their atomic progress. Offline
transcript views use the shared bounded passive projection,
`nessa_projection::projection`; `infrastructure/cache/purge.rs` deletes a receiver's rows with the
receipt that fences it. Cache/command evidence lives under
`crates/nessa-sync-client/tests/read_only_sync/infrastructure/`; the [example design](../design/read-only-sync-example.md)
names ordering and resource evidence. Real paired-credential client/gateway
process, restart, output loss and authority-order evidence lives under
`crates/nessa-server/tests/composition/read_only_online.rs`, with canonical gateway provisioning and
client/encoder support in its `read_only_online/fixtures/` children. The
`read_only_online/semantic.rs` acceptance corpus uses `fixtures/semantic.rs` to
produce real SDK Agent decisions through the gateway service and its canonical
record/metadata stores. Its `semantic/storage.rs` child delegates the real writer
and captures only successfully confirmed producer candidates. Public fold replay
and checkpoint continuation compare with those independent snapshots; cached
committed reads separately check incremental/full parity. The public core follow
command resumes the rich prefix through passes woken by followed views. Independent native
core processes compare retained views,
progress, live suffixes and deletion after restart. Pure parser
and JSON presentation evidence lives under `crates/nessa-sync-client/tests/read_only_sync/entrypoint/`,
the status decision's and the follow loop's under `crates/nessa-sync-client/tests/read_only_sync/application/`,
the session's follow evidence in `crates/nessa-sync-client/tests/read_only_sync/gateway/session/follow_view.rs`, and the
code-line reader's in `crates/nessa-sync-client/tests/composition/read_only_device.rs`.
The five-mode saved-output race is in the client's
`tests/read_only_sync/infrastructure/saved_output.rs`, beside the private cache
hook and production formatter; the gateway retains a real public-API saved-output
check.
`tests/read_only_sync/gateway/session/random_reads.rs` runs the public retained
read over real connections to a stand-in gateway whose chats are added, edited,
deleted, taken away and given back between and during reads, with refusals, lost
connections and reopened files, and checks that the saved list and one chat's
records end up equal to the gateway's.
`crates/nessa-server/examples/protected_sync_bench.rs` is a non-CI harness that runs the same flow
against a real `nessa server` and real client processes and reports timings and
bytes on the wire as JSON. [Two-window chat latency](../design/multiplayer-latency.md)
records measured send-to-paint times on the owner and retained routes. `CHATSPEED-001`
times the owner route. `ENTLOAD-002` checks that two windows stay in step.
`crates/nessa-sync-client/examples/weak_link_measure.rs` prints the #262 schedule
report. `read_only_sync/domain/link.rs` decides who may copy; `read_only_sync/application/link.rs`
runs one page only after that decision. The example copies the records of
a session saved in a real store into the private cache, unpaced and at 8,000 payload bytes per second,
then reopens the cache. `tests/support/weak_link_records.rs` saves and reads them, so the
crate's own code names no record store. The table is [weak-link scheduling](../design/weak-link-scheduling.md).
One recorded run is [weak-link-measurements.json](../design/weak-link-measurements.json).

The client incoming wire admission uses `packages/nessa-client/src/protocol/unique-json.ts` for decoded object-key uniqueness before `parseWireMessage` delegates grammar/value conversion to JSON.parse.

### Durable creation command owners

`agent_execution/commands/creation.rs` owns immutable creation bindings and
progress in `nessa-agent-ports`, and their effect order in `nessa-agent-engine`. `commands/mutation.rs` owns the same
per-request stream for submit and exact-turn Stop. `infrastructure/session_storage/creation.rs`
implements that lease, one stream per principal and request, with the existing SQLite runtime; it does not
modify the conversation semantic record writer. The host consumers live under
`conversation/application/service/creating/creation.rs` and `service/sending/mutation.rs`, sharing
the existing creation helper, metadata/deletion authority and admission guard.
The socket admits `sessions.create`, `sessions.send`, `sessions.steer`,
`turns.stop` and read-only `sessions.getReceipt` through that store.
Tests mirror those owners under `nessa-session-store/tests/session_storage/creation.rs`,
`nessa-conversation/tests/conversation/creation_commands.rs` and
`nessa-conversation/tests/conversation/mutation_commands.rs`. The state table is in
[command creation](../design/command-creation.md). The phone send both sides share
is [phone send](../design/phone-send-contract.md).

Product shutdown is part of normal host cleanup in `composition/root.rs`. After
native pairing is signalled to stop, `cleanup_product` first calls
`ProductRouteState::close_sockets`, so every authenticated product socket closes
`temporary_unavailable` and its client may retry. It then closes review-notice
audit and MCP server admission, and polls the record and catalogue reader drains
and the review-audit drain under one shared deadline. Audit deadline
observation records an unconfirmed result without claiming physical release;
reader drains keep their existing physical joins. Composition then
carries their outcomes through conversation/storage, MCP and the native join
in the same `ShutdownReport` (one `Outcome` per cleanup owner and a derived
stage, in `core/shutdown.rs`). Interleaving tests are
`tests/composition/reader_shutdown.rs` and `tests/composition/review_notice_shutdown.rs`,
using `HostProductFixture` in `tests/product/socket/host_fixture.rs`; the MCP
stage through the same cleanup — `composition/mcp_servers.rs::stop` draining
stored-server changes before the servers stop — in
`tests/composition/mcp_shutdown.rs`. The separate-process replay-to-live tests,
with the example's own `follow` on two paired devices, are in
`tests/composition/read_only_online.rs`, with the gateway's `live` mode in its
`fixtures/gateway.rs`.

## CI test execution

[`scripts/cargo-test-parallel.mjs`](../../scripts/cargo-test-parallel.mjs) owns the
combined Cargo test build and bounded binary execution. The Windows server
library runs in a parallel job; its complement owns doctests. Linux/macOS keep
the complete selection. The [execution map and failure table](../../scripts/cargo-test-parallel/README.md)
link unit, real-process and workflow-contract coverage; `scripts/ci-result.mjs`
owns the required-check decision.

## Isolated Rust test completion

[`scripts/rust-test-support/`](../../scripts/rust-test-support/README.md) owns the
shared test-only direct-child watchdog used by SDK ownership-fault tests and
native-device owner-original preparation tests. Startup and test execution have
separate bounded deadlines; channel completion inside the child follows actual
work. Captured diagnostics, exact test execution and kill/wait remain parent
checks. This infrastructure changes no product lifecycle or statechart.

## Container process cleanup acceptance

[`scripts/process-cleanup/`](../../scripts/process-cleanup/README.md) owns the opt-in
Linux PID-namespace acceptance harness: pinned runtime image, direct-child
supervisor, four-case Docker orchestration and its substitute-runner tests.
The [cleanup state](../state/services/sdk/runtime/stop-cancels-owned-work-and-confirms-process-cleanup.md#linux-container-acceptance-630)
owns its ordering table. Production SDK cleanup remains in
`crates/nessa-acp/src/process.rs`.
