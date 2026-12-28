# Notes on the conversation modules

What the opening comments of these modules explained and no other page did. Each
section was moved here when the comments left the source (#1518); the code and its
tests are what holds.

## `crates/nessa-conversation-local/src/mcp_servers/infrastructure/config_store.rs`

The stored servers in `config.json`: read, and rewritten as a whole under
`config.json.lock`, with only the `agents.mcpServers` block changed.

```text
ConfigJsonStore ──read / publish / try_lock──▶ ConfigFiles (OsConfigFiles: the file, its lock)
                ──check──────────────────────▶ the runtime configuration's own parse and bound
                ──now / sleep_until──────────▶ Clock (the lock's bounded wait)
                ──stored_revision────────────▶ ConfigurationKey (this process's, the stand-ins' too)
```

Arrows are calls. A configuration that does not pass the check, before or
after the edit, is refused and never repaired
(`s8_a_configuration_that_does_not_parse_is_refused_and_never_repaired`).
The check is composition's
(`RuntimeConfig`), so this holds no second reading of the file.

A write re-serialises the whole file from its parsed value: the gateway
owns `config.json`, so after a write its layout and key order are the
gateway's — pretty-printed, or compact when only that fits the 64 KiB
bound, which is on the bytes written — and everything outside
`agents.mcpServers` keeps its value, not its spelling (`a_save_is_published_then_replaces_the_live_set_and_is_audited_both_sides`).

## `crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/mod.rs`

Conversation access, in Cedar: composition builds
`CedarConversationAccessPolicy` once and injects it as the application's
`ConversationAccessPolicyEvaluator`; nothing else names Cedar.

```text
composition ──▶ CedarConversationAccessPolicy::new()
                  loads and strictly validates schema.json with
                  ownership.cedar + shares.cedar + readers.cedar,
                  every policy carrying an @id
application ──▶ ConversationAccessPolicyEvaluator::evaluate(AccessAsk)
                  evaluator.rs: the subject ──▶ a Person, ReviewRecipient,
                  Reader or GrantHolder entity; the resource ──▶ a Conversation or
                  Catalogue entity; the capabilities held, the request's shape
                  and a share's target ──▶ the context
                  ──▶ Cedar Authorizer ──▶ Allow, with the @ids that
                  allowed it | Deny: Forbidden by @ids, or NotPermitted
                  ──▶ an error on any step: logged, Deny Unavailable
```

Arrows are construction and calls. Cedar sees facts only: who the
subject is and whom it signed in as, its current membership role, the
conversation's organization,
owner and deletion, the capabilities a grant holds as stored, what a command
carries, and what a share target holds. Which capability allows an action, ownership and the
method rules are the policies'. A bundle that does not validate fails
construction; an entity, a request, or an evaluation that errors is
logged and denies.

## `crates/nessa-conversation-stores/src/infrastructure/gen_ai_telemetry.rs`

The SDK's GenAI spans (the agent's turn, each model call, each tool
call), also told as telemetry, inside the turn's own span.

```text
ACP worker ──▶ TraceRecorder ──finished span──▶ LocalTraceStore (kept for views)
                                                      │ its one extra exporter
                                                      ▼
                                                GenAiTelemetry ──emit──▶ Telemetry
```

Each span becomes one whole span in the turn's trace: `invoke_agent`
under `nessa.turn`, and each `chat` or `execute_tool` under the
`invoke_agent` it belongs to. The SDK measures a span on its binding's
clock, from that clock's origin; the same clock says what wall time that
was. Message text, tool arguments and tool results are never forwarded,
even when the store was built to capture them. A capturing store may also
name a tool by a title built from its arguments, which this cannot tell
apart from a name, so composition installs this only on a store with
capture off.

## `crates/nessa-conversation-stores/src/infrastructure/mod.rs`

Private local metadata and audit adapters implement application-owned ports.

`LocalThreadReports` keeps the thread reports waiting for a turn to finish
(`ThreadReportStore`) in their own private SQLite dataset,
`conversations/thread-reports.sqlite3`, so a gateway restart keeps them.

`catalogue_changes` publishes coalesced payloadless notices after visible
metadata transactions commit; final publisher drop closes remaining handles.
Registration/head recheck belongs to its consuming authorized application.

Ports and local files:

```text
  ConversationRepository ─┐
  ConversationSummaries  ─┼─▶ LocalConversationStore ─▶ metadata.sqlite3
  ConversationListing    ─┤                              conversations ◀─ deletions
  WatchCatalogue         ─┤
  ConversationCatalogue  ─┘                                            ◀─ summaries
                                                              catalogue_owners / identity
                                                                       ◀─ mode requests
```

Left arrows are the ports it implements; right, the file it owns; the
arrows inside the file are foreign keys. A record is written once, a summary
is replaced on every turn. A deleted conversation's tombstone stays; its
summary is removed, and its deletion record joins the other audit records,
which nothing removes. `BindingSessionEraser` carries an agent binding's
answer about its own record of a session into the deletion, unchanged.
`DurableExecutionAudit` serializes admitted physical writes through the shared
local-storage Worker; its injected `ExecutionAuditFileWriter` owns private-file
commit/sync. Observer loss retains the physical slot through input cleanup.
`audit_diagnostics` preserves phase, I/O kind and raw OS error in the existing
stderr log without audit contents, path strings or error Display text.
`DurableConversationModeAudit` keeps application and recovery evidence in
separate immutable files keyed by the conversation, request and phase.
`DurableMcpAppAudit` does the same for each step of an MCP App's call, keyed
by the conversation, the app's mount, the gateway's call id and the phase.
`audit_context_drops` is the one recorder of every held MCP App context
dropped unsent: the conversations' apps report each drop to it, through a
channel, as they make it, and it writes the record on a task of its own.
`InProcessEnvironment` is the `Environment` every conversation runs in:
agents run as children of this gateway, and of a lease it is asked about
after a restart it can say only that it holds nothing for it (ADR 1417:
every gateway runs only its own agents). `FilePlaces` reads where a
conversation was placed before remote places were retired, so one placed
elsewhere is refused rather than run here.
`CedarToolPolicyEvaluator` answers the `ToolPolicyEvaluator` port: may a
turn's initiator call a tool (`tool_policy/cedar/`). Beside it in the same
bundle, `CedarAppCallPolicyEvaluator` answers `AppCallPolicyEvaluator` (may an
MCP App reach a server, call a tool on it).
`CedarConversationAccessPolicy` answers `ConversationAccessPolicyEvaluator`
(`access_policy/cedar/`): who may locate, act on, read, comment in, drive
or share a conversation, and receive its review notices. The store asks it inside
the transaction that writes a share grant.
`DurableReviewNoticeAudit` acknowledges private immutable selection records
after file sync and create-only publication, with directory sync where
supported (the adapter module documents platform durability). Its one physical
worker retains submitted writes when async observers disappear; UI queues
never own that evidence.
`DurableDriveToolAudit` keeps each of the tool policy's decisions on the
gateway's own tools for a Drive turn, one immutable file per conversation,
call, tool and outcome.
`PermissionMemory` keeps an owner's remembered permission rules in
`permission-rules.sqlite3` and answers them through
`CedarPermissionRuleEvaluator` (`permission_rules/cedar/`). A miss asks
the person. A rule change and its audit row commit in that file together.
The same memory is the board a waiting review notifies, and clears when
the review ends.
`CedarOwnerPhonePolicyEvaluator` decides whether a paired phone still is its owner.
`CedarUsageLimitPreferencePolicy` owns who may change the gateway usage-limit
preference.
`LocalScheduledMessages` owns `scheduled_messages.sql`: continuations,
preference receipts, history fences, and per-model-request usage-limit
invalidations. Invalidation, open-row cancellation, and their audit share
one transaction; `accept` checks the retained causal invalidation.

## `crates/nessa-conversation-stores/src/infrastructure/tool_policy/cedar/mod.rs`

The turn policies answered by Cedar (slice J4 of #707, ADR 803 step 4,
gate 18): which tools a turn may call, and what an MCP App may ask.

Composition builds each evaluator once and injects it behind its
application port. Callers pass typed facts and get a typed decision that
names the policies behind it; Cedar stays in this directory. The two
share one bundle, one schema, and one way of asking (`request.rs`).

```text
composition ──▶ Cedar…PolicyEvaluator::new()
                    │ bundle.rs loads and strictly validates
                    ▼
              schema.json + tools.cedar + apps.cedar
              (every policy has a unique @id)

ToolPolicyEvaluator    ──▶ evaluator.rs          ──┬─▶ request.rs: entities + request
AppCallPolicyEvaluator ──▶ app_evaluator.rs      ──┘        │
                                                             ▼
                              Cedar Authorizer ──▶ Allow / Refuse with the deciding @ids
```

The facts are what is true, never a verdict.

**Tools** (`tools.cedar`): the initiator (the owner, or a grant with its
preset's name), and the tool's name with who named it. Which names a
preset allows is written in `tools.cedar`; a grant's own allow and deny
patterns become policies scoped to that grant, built as Cedar JSON from
the stored text (`grant_rules.rs`), so a pattern is never read as policy
syntax. Each `*` in a pattern matches any run of characters, and every
other character is itself. A forbid wins over a permit, and a call no
policy permits is refused. When a grant's rules allow nothing by name,
every tool its deny patterns leave is permitted (`tool.rules.unlisted`).
A pattern matches a name from any source, so a deny list is not "no
shell": `Bash` does not deny the gateway's `run`. The checked-in ids are
`tool.owner`, `tool.reads`, `tool.edits` and `tool.preset.*`; a grant's
are `tool.rules.allow.<i>`, `tool.rules.deny.<i>` and
`tool.rules.unlisted`, where `<i>` is the pattern's place in its list.
An id under `tool.rules.` is never checked in.

**MCP Apps** (`apps.cedar`): the app with the server whose tool call drew
it, the server it names, and the tool as that server listed it, with
whether its visibility includes apps. An app reaches its own server
(`app.own_server`) and no other (`app.other_server`), and calls its own
server's tools that are visible to apps (`app.visible_tool`) and no other
server's (`app.other_server_tool`). Whether it is an app at all, whether
the tool was listed, the arguments' size and a person's review of a
destructive tool stay in Rust: lookups, capacity and a prompt.

More policy sets join this bundle: a set adds its actions and entity types
to `schema.json`, its policies as a file listed in `bundle.rs`, the id
prefix of any policies it builds from stored data to `bundle.rs`'s
reserved list, and its own port and evaluator beside `evaluator.rs`. Entity
types are shared: a set that needs another fact of a grant adds it to
`Nessa::Grant`, and `request.rs`'s `grant` builds the entity for every
evaluator with every fact its caller holds. Every policy is validated with every other when the bundle loads.

A bundle that does not validate, a grant's rules that do not, and any
evaluation error are `ToolPolicyUnavailable`, which every caller refuses:
Cedar skips a forbid whose condition errors, so an error never lets a
decision stand.

## `crates/nessa-conversation-stores/src/infrastructure/turn_origin_audit.rs`

Durable evidence of where each attempt at a submission came from,
committed before the submission is admitted.

```text
  submit ──record──▶ this adapter ──▶ <root>/turn-origins/<name>.json
     │                                          │
     └── refuses the submission on failure      └── one file per attempt,
                                                    private, named from a
                                                    digest of the identity
```

One record per conversation, submission and attempt, so a retried attempt
reconciles with the record it left, and one attempt that came back
claiming another origin fails closed. An attempt whose origin could not
be read is recorded apart (`-unread`), so reading it on a retry adds a
record rather than contradicting one. The name is derived, never copied
from input: the submission and request identities are whatever a caller
sent.

## `crates/nessa-conversation/src/application/app_call_policy.rs`

The question an MCP App's call answers before anything reaches its
server: may this app reach this server, and call this tool on it? (#348,
ADR 803 step 4.)

Answered by Cedar (`infrastructure::tool_policy::cedar`, `apps.cedar`)
from what is true: the server whose tool call drew the app, the server it
names, and the tool as that server's session listed it. Nothing here
compares servers or reads a tool's visibility.

```text
app_calls ──▶ known_app (Rust: is it an app at all?)
          ──▶ admit_app_question(Reach)     ──▶ Cedar: app.own_server / app.other_server
          ──▶ listed_tool (Rust: did its session list the tool?)
          ──▶ admit_app_question(CallTool)  ──▶ Cedar: app.visible_tool / app.other_server_tool
          ──▶ admit_listed_call (Rust: argument size; destructive asks a person)
```

Each refusal is one of the protocol's existing codes: another server is
`mcp_server_mismatch`, a tool no policy lets the app call is
`mcp_tool_not_for_app`. A policy that could not be evaluated refuses as
the question it was asked would have: a server it could not confirm as
the app's own, or a tool it could not confirm the app may call.

## `crates/nessa-conversation/src/application/audit_records.rs`

One loop for an audit record that outlives the command that caused it.

A ticket's unredeemed end and a held context's drop are both that shape:
the command returns, the record is still owed, and no command's future —
cancellable, budgeted, or unwinding — holds it. Each owner keeps its own
channel, its own log line, and this loop.

```text
  already queued, stop also ready ──▶ write the record, then look again
  stop, and nothing is waiting    ──▶ return
  every sender is gone             ──▶ return
  the write fails                  ──▶ the owner's log, then the next record
```

The first row is `biased`: a record already sent is written before stop
is taken. The write's failure is the closure's to log; this loop only
waits for it and continues. Callers bound how long the drain may take.

## `crates/nessa-conversation/src/application/catalogue.rs`

Owner-scoped current conversation metadata for bounded linked readers.
The repository owns revisions; this port exposes no receiver progress.

```text
paired catalogue read ──▶ ConversationCatalogue::page | resolve
                            rows narrowed in SQL to the receiver's
                            grants: an index, each row with the capabilities held
                      ──▶ CatalogueEntryAdmission::admits(descriptor)
                            ──▶ ConversationAccessPolicyEvaluator
                                (catalogue.entry, a PairedReader)
                            ──▶ Shown | Dropped (logged) | Undecided
```

Arrows are calls. The index finds what a reader may be shown; the access
policy decides each entry it found, and an entry it refuses is left out.

## `crates/nessa-conversation/src/application/service/records.rs`

What this run keeps about each conversation, apart from its live agent
(`Slot`): one record per conversation, in one table behind one lock.

A record holds the conversation's gates — the per-conversation locks that
put one kind of work on it in turn — and what this run still owes it: a
model plan to commit, a failure retry, a fork seed, and its MCP Apps.
Keeping them together means one lookup finds all of a conversation's
state, and nothing about one conversation can sit in a map another part
of the service forgot to clear.

The table's lock is a plain mutex held only for a lookup or a small
change, never across an await, and nothing done under it reaches back into
the table. The gates themselves are async locks, each its own, so taking
one never waits behind another kind of work on the same conversation, nor
behind any work on another conversation
(`summary_writes_of_one_conversation_do_not_wait_for_another`).

## `crates/nessa-conversation/src/application/tool_policy.rs`

The question a turn's tool policy answers: may the person this turn runs
for call this tool? (Slice J4 of #707, gate 18.)

The owner's turns and a Drive grant's turns ask the same port. The port
is answered by Cedar (`infrastructure::tool_policy::cedar`); nothing here
compares names, presets or patterns. A decision names the policies that
made it, so a refusal can be audited with its rule.

```text
caller ──(initiator, call)──▶ ToolPolicyEvaluator ──▶ Allow { rules }
                                                   └─▶ Refuse { rules }
                                                   └─▶ ToolPolicyUnavailable
```

`Allow` is not an approval: it leaves the call to the conversation's
approval mode, so a person is still asked where that mode asks. A caller
treats `ToolPolicyUnavailable` as a refusal; the port never stands in for
an answer it could not give.

## `crates/nessa-conversation/src/application/turn_telemetry.rs`

Nessa's telemetry for turns: the events a turn's life is told as, in the
generic shape `nessa-telemetry` carries.

A turn is one span, `nessa.turn`, in a trace of its own named by its
conversation and execution, so any part of the gateway can name it
without holding it. Execution ids are the caller's, unique only within a
conversation, so both are needed. The SDK's `Finished` record names the
provider's session, not the conversation: `ObservedExecutionAudit` finds
the conversation from the turn's admission.

```text
submit (fresh) ──turn_submitted──▶ span starts, with the origin
  execution audit: queue_admitted ──▶ point `nessa.turn.admitted` (mode, model, effort)
  execution audit: left the queue to run ──▶ point `nessa.turn.dispatched`
                   (only a turn that waited in the queue has this record)
  execution audit: finished ──▶ span ends, with outcome (`completed`, …, or `failed` and its cause)
  execution audit: settled / cancelled / injected before it ran ──▶ span ends, with outcome and cause
submit refused before admission ──turn_refused──▶ span ends, outcome `refused`
resume: successor queued ──turn_resumed──▶ the successor's span starts, linked
```

A turn sent from another turn (an agent's message, a thread's report, a
resume, a usage-limit continuation) links to that turn's span. Nothing
here carries what anyone wrote: ids, kinds, names and counts only.
The names an origin is told by are `TurnOrigin::kind` and
`Device::name`, the same ones its audit record and
`read_turn` use.

## `crates/nessa-conversation/src/domain/value_objects/channel.rs`

A channel: a named place a person's conversations live in, with the
folder their agents work in, the model new ones start on, the person's
notes, and the files and folders the person attached to it.

```text
Channel ─▶ id (ch_ + 10 base32), owner, name
       ├─▶ folder (absolute; `made` when the gateway made it under channels/)
       ├─▶ defaults a new conversation starts with (agent, model, approval mode)
       └─▶ notes, resources (absolute paths) ─▶ every agent's instructions
```

The folder is the one place a request may name a path, and only when a
channel is made: a conversation names its channel, never a folder, so what
a request can select stays a choice between places the owner already made
(`composition/agent.rs`). Every value here is checked when it is made and
when it is read back; a stored row that is not one is not a channel.
