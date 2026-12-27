# Notes on the server and gateway modules

What the opening comments of these modules explained and no other page did. Each
section was moved here when the comments left the source (#1518); the code and its
tests are what holds.

## `crates/nessa-gateway-host/src/core/ending.rs`

How a run of this process ends, for whatever is supervising it.

An exit status is a number with one meaning for a person reading a script
and another for launchd, which is told `KeepAlive: { SuccessfulExit: false }`
and therefore reads zero — and only zero — as "do not start me again". That
makes the status a decision rather than a formality for the service launchd
supervises, and nothing at all for a `nessa` command someone typed. Both
endings are decided here, together, from `super::Launch`.

```text
                     managed by launchd            standalone
 served, asked to    non-zero: come back unless     0: what a command
 stop                the job was unloaded              that worked exits
 failed, retrying    the table's code               the table's code
 could help
 failed, retrying    0 — but only once the reason   the table's code
 cannot help         is durably recorded
```

## `crates/nessa-gateway-host/src/core/launch.rs`

Who started this process, and therefore what its ending is allowed to mean.

Three things in this binary behave differently for the desktop's background
service than for a `nessa` command someone typed: whether a failure may exit
zero to stop launchd relaunching it, whether the recovery record beside the
log may be written, and whether it may be removed. All three are the same
question, so they are answered once, here, from one fact.

That fact is not sniffed out later from an environment variable at the point
of use. It is resolved at the process edge, from the command launchd is
configured to run (`server --desktop-runtime <tree>`) together with the
service generation only the desktop host's plist sets, and handed down. A
process that cannot establish both is standalone, which is the answer that
changes nothing: its failures keep the exit codes the shared table gives
them, and it leaves another registration's recovery evidence alone.

```text
launchd ──► server --desktop-runtime + NESSA_SERVICE_GENERATION
                       │
                 Launch::Managed(generation, logs)
                       ├─ may bound its own log
                       ├─ may publish a record for its generation
                       └─ may forget one its generation wrote

anything else ──► Launch::Standalone ── touches none of that
```

## `crates/nessa-gateway-host/src/env/mod.rs`

Runtime configuration — sole gateway for process env and stage policy.

Nothing else in the crate reads `std::env` or `env!` for config. Stage drives
runtime behavior. Serving requires the local auth registry in every stage;
Tests inject config via `MockEnv` instead of mutating the real environment.

The listen port comes from the stage unless `NESSA_PORT` names one; the
stage → port table lives in `protocol/defaults/gateway-ports.json` and is
read by `stage_port`.

```text
NESSA_STAGE / NESSA_HOST / NESSA_PORT
       │
       ▼
  Environment::load(source)
       │
       ├──► composition (bind addr, stage log)
```

## `crates/nessa-gateway-machines/src/agent_warm_up/mod.rs`

One-time preparation of the agent runtime, off the request path.

The first launch of a freshly installed or updated runtime is scanned by the
operating system before it can run. Paying for that inside a user's first
message is what made the first message fail; this context pays for it once,
in the background, as soon as the gateway is listening with an agent
configured.

```text
composition -> AgentWarmUp::start   (one self-owned background run)
                   |
                   |-> AgentProvider  open -> close   (a real session)
                   |-> WarmUpRecords  completion in the data directory
                   |-> WarmUpAudit    evidence for that transition
                   |
ConversationService -> RuntimeReadiness::wait ---^  (joins the same run)
```

Arrows show calls. The conversation service waits on the run already in
flight rather than starting a second cold launch. The terminal keeps the
preparation result, physical ownership, audit delivery and completion-record
delivery separate. Composition may retry a released failure, while uncertain
physical ownership remains fenced. A warm-up failure never becomes the
conversation result: its freshly resolved provider reports its own outcome.

## `crates/nessa-gateway-machines/src/agents/infrastructure/mod.rs`

Asking this machine about the agents installed on it. Filesystem and
keychain effects live here; what the answers mean does not.

```text
  local.rs  ──asks──▶  vendors/claude/probe ─┐
     │  (order of sources,  vendors/codex ─┤
     │                      vendors/kiro ──┴─▶ credentials.rs
     │   what an unanswered  (each vendor's      (what a credential
     │   source means)        own conventions)    variable and file are)
     └──────────────reads a named file through────────▶
  launched_provider.rs ──reads──▶ agent_credentials.rs ──▶ keychain
  native_hooks.rs ──writes──▶ native-hooks.json and audit/native-hooks
```

The arrows point one way: an agent's module knows nothing about how its
answers are combined, and `local.rs` knows nothing about where any agent
keeps a sign-in — it is handed the path each vendor module resolved, and
reads it through the same shared rule they all answer by, which is the
second edge above. A third agent gets its own sibling module rather than a
branch inside an existing one.
The lower edge is separate from vendor sign-in discovery: it defines a
Nessa-owned source and the one launched provider composition builds.
Its macOS reader refuses any read that would require keychain UI.

## `crates/nessa-gateway-machines/src/agents/infrastructure/vendors/codex/mod.rs`

How Codex itself reports being signed in.

Codex keeps its sign-in in places OpenAI chose, and in more than one of
them: a credentials file under `CODEX_HOME`, and — where
`cli_auth_credentials_store` says so — the operating system's own credential
store. So the file is not the whole answer, and an absent file is not a
signed-out machine.

An API key in *this server's* environment is not among them, however much it
looks like one. The app-server the adapter runs builds its authentication
with the environment key switched off, so the key is never read as a
credential: `codex login status` answers "not logged in" on a machine where
`CODEX_API_KEY` or `OPENAI_API_KEY` is the only thing set. Nessa still hands
those variables to the agent it starts, because they are the operator's to
set and a later Codex may want them, but it does not count them as a
sign-in — the launch would not agree.

Which store is in use is Codex's own decision, made from its own
configuration, and reimplementing that decision here would be a copy of it
that goes stale. Codex is asked instead, through the same launch this server
would start it with.

`local.rs` orchestrates: it decides the order sources are asked in and what
an unanswered source means. What makes a variable a credential and a file a
sign-in is the same for every agent and lives in `credentials.rs`. What is
true of Codex specifically is here.

Nothing here reads a secret. Every question is whether a credential exists.

## `crates/nessa-gateway-machines/src/agents/mod.rs`

Which coding agents can actually run here, and what is stopping the rest.

Setup offers a choice of agent, and an offer the runtime cannot honour is
worse than no offer: it fails later, somewhere the person cannot connect
back to the choice they made. So the choice is made against what this server
is configured to launch, and what is installed and signed in on this machine
— different facts, and only the last two are changed by anything the person
does here.

The server answers rather than the desktop shell, because the server is the
process that would actually launch the agent — what it can see is what will
be true when the agent runs. It answers *before* authentication, because
this is the question asked while setting Nessa up, when there is no session
yet and nothing to authenticate with.

Nothing here reads a secret. It asks whether a credential exists, never
what it is.

## `crates/nessa-gateway/src/core/local_timings.rs`

Durations kept on this machine, and nowhere else.

Two files in the stage log directory, beside `host.log` and `gateway.log`:
`launch-to-gateway-ready-ms` (the desktop host, process start to gateway
ready) and `message-to-first-token-ms` (this gateway, a send accepted to
the first reply text in a view). Each line is one duration in
milliseconds. `nessa doctor` reads the last `SHOWN` of each and prints
the latest and the median. Nothing in here is sent off the machine.

```text
desktop host ──append──▶ launch-to-gateway-ready-ms ──read──▶ nessa doctor
gateway      ──append──▶ message-to-first-token-ms  ──read──▶ nessa doctor
```

Arrows are local file writes and the doctor's local read. There is no
network hop.

## `crates/nessa-gateway/src/product/passive_read/mod.rs`

Passive read socket deadlines, and the grant each read asks Cedar for.

The shared transport conversion and capped response encoder both ends of
the socket use live in `nessa_protocol::product::passive_read`; the record
and catalogue codecs consume it there. The product schema publishes phase
budgets and the passive request floor. `deadlines` converts generated
phases to Durations for the socket; default example composition consumes
the generated floor for its client-owned deadline. `grants` answers the
application `PassiveReadGrants` port from the generated method mapping, so
admission does not import that mapping itself.

```text
manifest -> action_for_method -> grants -> PassiveReadGrants -> admission
```

Arrows are the grant's path into the read being admitted.

## `crates/nessa-gateway/src/product/turn_timing.rs`

How long a send waited for the first reply text, on this machine only.

The read path does not open a file. It asks `FirstTokenStore`, and the
file work runs on a blocking thread. Composition builds the store: a file
in the log directory, or an unavailable one. Tests substitute a store that
is slow, failing, or unavailable. Nothing is sent off the machine.

```text
conversation read ──ask──▶ FirstTokenStore
                               │
                   blocking thread ──record──▶ message-to-first-token-ms
```

The arrow is the duration handed to the store. The file is the one
`nessa doctor` reads.

## `crates/nessa-gateway/src/server/mod.rs`

Transport layer — HTTP and WebSocket entrypoints.

Owns how clients reach the server (Axum routes, upgrade, socket loop) but not
feature business rules. The WebSocket loop decodes protocol messages and
delegates to `connect` and `health` entrypoints.

```text
Client
  │  GET /health ──────────────► health::entrypoint (HTTP probe)
  │  WS  /      ──upgrade──► entrypoint::ws::handle_socket
  │                              │
  │                              ├── protocol::decode_client_request
  │                              └── dispatch → connect | health
  ▼
JSON frames on the wire
```

## `crates/nessa-server/src/composition/agent_budgets.rs`

Agent startup budgets, read from `protocol/defaults/agent-startup-budgets.json`.

That file is the one table. The client writes its delete deadline from the
table's `deletion.worstCaseMs`, and its own test checks the two agree,
because a client that gives up before the gateway has finished deletes its
request and drops the typed answer when it arrives — the user is then told
"command failed" for an outcome the gateway had described exactly.

These are the values composition injects into `AcpConfig`, and the
deletion budgets it gives the conversation service. Nothing reads them at
request time.

Compiled where its consumers are: the provider these configure needs Unix
process supervision, and so does the conversation service the deletion
budgets are given to, so on other platforms this would be code nothing can
reach, which `-D warnings` rejects.

## `crates/nessa-server/src/composition/backup/outbox.rs`

The device outbox and the environment outbox, read while admission is held.

```text
pin (admission still held)
  create the lock parent if absent, then outbox.lock shared for the whole read
  directory absent ──▶ watermark absent, no rows
  not a directory, a symlink, a short read, a file past the artifact
  bound, more files or bytes than one lease may keep, or a name this
  cut cannot keep ──▶ fail the source
  each regular file ──▶ open without following a link, read the
  length just recorded, keep those bytes
  watermark = outbox_watermark(identity, length)
  outbox.lock released
```

Arrows are the pin's steps. A failure here aborts the cut before deletion
fences are appended and before anything is published. The lock is the
sibling `outbox.lock` (`environment/outbox` → `environment/outbox.lock`).
`FileOutbox` holds that same file exclusively across a stage, a discard,
a lease close, and the sweep when serving starts, so this read does not
observe a copy in progress or a row removed halfway through.
`an_environment_outbox_cut_waits_for_the_writer_lock`.
The files and bytes kept are at most what one lease may keep
(`OUTBOX_FILES`, `OUTBOX_BYTES`); past that the source fails before those
bodies are read. `an_outbox_past_the_lease_budget_aborts_the_cut`.
