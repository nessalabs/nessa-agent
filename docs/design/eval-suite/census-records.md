# Eval suite census: records

Read at nessa-agent ea562d80 (2026-12-07). Part of the [evaluation suite](../eval-suite.md) contract. Areas named turns, enterprise, sharing, issues, apps, devices and window below map to the four suite folders: sharing goes to `enterprise/`; apps, devices and window go to `desktop/`.


Paths are relative to `/home/user/nessa-agent`. `crates/` is left off crate paths: `nessa-conversation/src/...` means `crates/nessa-conversation/src/...`.
I read every file:line here unless it is marked **(unverified)**. "Visible when" says when a reader can first see the fact.

Common stores (named once, then used by name below):

- **REC**: the conversation record stream. It is an `event-stream` SQLite runtime at `local_records(namespace)/records.sqlite3` (`nessa-server/src/composition/leader.rs:508,598,690`), or Postgres. Each conversation is one stream. A fact is one `SessionChange` (`nessa-agent-ports/src/agent_execution/sessions/storage.rs:478`).
  - **Order key:** `CommittedEventCursor {session, incarnation, position, change_index}` (`nessa-agent-ports/src/agent_execution/sessions/events.rs:41-46`).
  - **Visible:** when the whole outer save commits (`docs/design/semantic-record-writer.md`, "Commit boundaries").
- **META**: `conversations/metadata.sqlite3` (`nessa-conversation-stores/src/infrastructure/store_reset.rs:11`), with schema `nessa-conversation-stores/src/infrastructure/schema.sql`.
- **GRANTS**: `access-grants.sqlite3`, attached as `grants` (`nessa-conversation-stores/src/infrastructure/store/grant_database.rs:1-4`), with schema `store/grants.sql`.
- **EXEC-AUDIT**: one JSON file per record at `<agent dir>/audit/<recordId>.json` (`nessa-server/src/composition/agent.rs:1613`, `nessa-conversation-stores/src/infrastructure/audit.rs:192-240`). The variants are listed at `nessa-agent-ports/src/agent_execution/executions/audit.rs:623-663`.
  - **Order key:** `(writerId, sequence)`. `writerId` is a fresh UUID for each process (`audit.rs:182-184`), and `sequence` is an `AtomicU64` that starts at 0 (`audit.rs:230`). So the order holds only inside one process lifetime.
- **FILE-AUDIT(x)**: files written once, at `conversations/audit/<x>/<id>.json` (`nessa-server/src/composition/local_auth.rs:1916-2270`). They carry `observedAtMs` and **no sequence number**.
- **Read today**: `client.conversation.read` (`nessa-gateway/src/product/conversation.rs:332`) returns `ConversationView` (`nessa-protocol/src/product/generated.rs:1570`). `subscribeEvents` returns `ConversationEvent {cursor, kind, executionId, status, outcome}` (`generated.rs:4958`, event kinds at `:4932`). The CLI equivalent is `nessa call <method> --params` (`nessa-gateway/src/cli/entrypoint/arguments.rs:76`).

## Turns

| fact | owning record (file:line) | store | ordering key | visible when | how a test reads it today |
|---|---|---|---|---|---|
| input accepted (exact request, actor, mode, receipt) | `SessionChange::InputAccepted` storage.rs:504 | REC | cursor position | save commit, before dispatch | `conversation.read` `messages[]`; `subscribeEvents` `turn.accepted` |
| turn lifecycle edge (dispatched / cancelled / injected) | `SessionChange::SchedulingTransition` storage.rs:508 | REC | cursor position | save commit | `subscribeEvents` `state.changed` (status); chaos check reads it at `verification/desktop/scripts/conversation-chaos.mjs:704-713` |
| turn outcome (settlement) | `SessionChange::LocalSettlement` storage.rs:566; `ProviderReport` storage.rs:557 | REC | cursor position | save commit | `subscribeEvents` `turn.ended` `outcome`; `messages[].status` (`turnEnded` at `scripts/mcp-test-server/evidence.mjs:13`) |
| host's word on how a turn ended (budget) | `SessionChange::TurnOutcome` storage.rs:626, `TurnOutcomeRecord` `nessa-sdk/.../sessions/turn_outcomes.rs:35` | REC | cursor position | save commit | `conversation.read` (projection `budget_refusals`, `nessa-projection/src/projection.rs:663`) |
| who started a turn, and from where | turn-origin audit `nessa-conversation-stores/src/infrastructure/turn_origin_audit.rs:1-20` | FILE-AUDIT(turn-origins) (local_auth.rs:1935) | none (`observedAtMs`); one file per (conversation, submission, attempt) | committed before submission is admitted | reads the files directly: `turnOrigins` at `verification/desktop/scripts/lib/stress-shared.mjs:700`; agent tool `read_turn` (`conversation_tools.rs:1126`) |
| queue membership / order / withdrawal | `SessionChange::QueueDecision` storage.rs:506; also EXEC-AUDIT `QueueAdmitted` / `QueueSettled` / `QueueReordered` (audit.rs:627-633) | REC + EXEC-AUDIT | REC position; audit `(writerId, seq)` | REC: save commit before dispatch | `conversation.read` `pending[]`, `queueComplete`; `conversation.reorder` |
| steer delivered | EXEC-AUDIT `SteeringAcknowledged` audit.rs:631; message `status: injected` with `steeringTarget` | EXEC-AUDIT + REC | as above | provider ack | `messages[].status=='injected'` (`answeringTurn`, evidence.mjs:21) |
| stop of a queued turn | `SessionChange::StopDecision` storage.rs:550 | REC | cursor position | save commit | `subscribeEvents` `state.changed:cancelled` |
| stop of a dispatched turn | `ProviderReport` "plus first dispatched local stop" storage.rs:557 | REC | cursor position | save commit | `turn.ended` outcome |
| stop command receipt (the swarm plan's "phase 0 names the exact record") | command mutation progress on the per-request **control stream** `nessa-session-store/src/creation.rs:65-67`; receipt type `commands/mutation.rs:124` | REC (separate stream per principal+request) | control-stream position; **not ordered against the conversation stream** | durably acknowledged progress | `conversation.receipt` (conversation.rs:709) |
| parent stop (recursive) | root + child Stop bindings on the same command ledger, `nessa-conversation/src/application/service/ending/parent_stop.rs:1-12` | control streams | per-stream | admission held | `conversation.receipt`; `lib/stress-parent-stop.mjs` |
| tool call sent / result (agent side) | acp-recorder frames `scripts/mcp-test-server/acp-recorder.mjs:39-41` | `acp.jsonl` / `mcp.jsonl` (`lib/gateway-stack.mjs:94,150`) | **line order only**: no time and no seq; per-launch file `${target}-${Date.now()}-${pid}.jsonl` (:83) | written by the wrapper | `parseRecording` (evidence.mjs:33) |
| tool status | `SessionChange::ProviderObservation` storage.rs:539 | REC | cursor position | next save boundary (fragments stay live until then) | `subscribeEvents` `tool.updated`; `view.tools[]` |
| open permission review | live aggregate only: `nessa-agent-domain/src/agent_execution/permissions/authority.rs:1` | **in memory** | none | while the turn lives; lost on restart | `view.permissions[]` (keys), then `conversation.permissionReview` (conversation.rs:981); `withReviews` `scripts/conversation-smoke/reviews.mjs:9` |
| review answered / cancelled / declined | EXEC-AUDIT `Answered` / `Cancelled` / `ReviewDeclined` audit.rs:645-650 (`PermissionAnswerRecord` `permissions/audit.rs:31`) | EXEC-AUDIT | `(writerId, seq)` | before effects | files only; no protocol method |
| review notice shown to host | review-notice audit `nessa-conversation-stores/src/infrastructure/review_notice_audit.rs:60-115` | FILE-AUDIT(review-notices) (local_auth.rs:1093) | `review-notice-<ns>-<sequence>`, per writer | file sync | window: `window.__fakeHostNotices` (`stress-shared.mjs:1712`) |
| remembered rule | `permission_rule` table, `revision` per rule; `permission_rule_audit` `nessa-conversation-stores/src/infrastructure/permission_rules/store.rs:22,35` | `permission-rules.sqlite3` | rule `revision`; audit ordered only by `observed_at_ms` | transaction commit | `conversation.permissionRules`, `revokePermissionRule` |
| agent question | EXEC-AUDIT `QuestionAnswered` / `QuestionRefused` audit.rs:652-655; open question live | EXEC-AUDIT + memory | `(writerId, seq)` | — | `view.questions[]`, `conversation.questionReview` (conversation.rs:1006) |
| ask_owner ask + outcome | `owner_decisions` schema.sql:187 (PK conversation, ask_id; ordered by **rowid**, per the comment at :178-186); copy in `summaries.ask` schema.sql:155 | META | rowid | same transaction as summary write | `conversation.decisions` (conversation.rs:1131); list `ask` |
| approval mode change | `mode_requests` schema.sql:63; `conversations.approval_mode` :42; mode audit `mode_audit.rs:60-83` (phase Application / RecoveryRestored / RecoveryApplied, ports.rs:202); `SessionChange::ConfigurationChanged` storage.rs:482 | META + FILE-AUDIT(approval-mode) + REC | `conversations.change_revision` (META); audit has none | META commit | `view.approvalMode`, `approvalModeChange`; `conversation.setApprovalMode` |
| model switch | `model_requests` schema.sql:78; `conversations.model` :41; `SessionChange::ModelChanged` storage.rs:480 | META + REC | `change_revision`; REC position | META commit (state pending → applied / not_applied) | `view.model`, `modelChange`, `modelChangeEffect`; `conversation.setModel` |
| agent switch | `agent_switches` schema.sql:108; `conversations.agent` :40 (UPDATE at `store/agent_switches.rs:192`) | META | `change_revision` | META commit | `conversation.switchAgent`; `view.selection` |
| effort change | EXEC-AUDIT `EffortLevelChanged` audit.rs:635; `ConfigurationChanged` storage.rs:482 | EXEC-AUDIT + REC | — | — | (unverified which method) |
| fork / handoff | `SessionChange::Handoff` storage.rs:618 in the new conversation; creation audit `creation_audit.rs:52-53` | REC + FILE-AUDIT(creation) | REC position | creation commit | `conversation.fork` (conversation.rs:458); `view.handoffs[]` |
| resume after restart | EXEC-AUDIT `TurnResumed` audit.rs:662 (stable id for Declined, audit.rs:200-210); `unfinished_turns` schema.sql:164 (work list only; "history, not this table, decides") | EXEC-AUDIT + META | — | startup sweep | no method; view status |
| usage limit continuation | `message` table scheduled_messages.sql:52 (status scheduled … delivered); `audit` :125 (`id` INTEGER PK, `at_ms`); `history_fence` :102; `usage_limit_invalidation` :113 | `scheduled-chat-messages.sqlite3` | `audit.id` (rowid); fence `(incarnation, position, generation)` | transaction commit | `conversation.setUsageLimitAutoContinue`; `view.usageLimitAutoContinue` |
| sign-in expired | `SignInEvidenceStore` `nessa-gateway-machines/src/agents/application/sign_in_evidence.rs:8-22`, fed from the settled turn's `scheduling.at_ms` (`nessa-conversation/src/application/service/sending/sign_in.rs:30-35`) | **memory**, "nothing kept across a restart" | **`settled_at_ms` (wall clock)** | after settle (spawn_blocking) | `/onboarding/agents` readiness (`stress-shared.mjs:1355`); `agents.describe` |
| note (message to a running conversation) | `SessionChange::Note` storage.rs:608 | REC | position | save commit | `conversation.messageStatus` (conversation.rs:816) |
| plan | `SessionChange::Plan` storage.rs:622 | REC | position | save commit | `view.plan` |
| artifacts | `SessionChange::Artifact` storage.rs:589 | REC | position | save commit | `view.artifacts[]` + `files.read` (chaos check :675-688) |

## Swarms / threads

| fact | owning record | store | ordering key | visible when | read today |
|---|---|---|---|---|---|
| thread created (parent → child) | `OwnershipSnapshot.spawns` / `lifetimes` `nessa-agent-domain/src/agent_execution/subagents/values.rs:641-652` | `ownership.sqlite3`, **single-row snapshot body** (`nessa-session-store/src/ownership.rs:47`; path from local_auth.rs:2177) | **none**: the whole body is replaced | snapshot write | view `parentId` fields (generated.rs:306/6866, unverified which view); agent tool result |
| source decision on agent tool | agent-tool audit `nessa-conversation-stores/src/infrastructure/agent_tool_audit.rs:24-35`, record `application/agent_tools.rs:55-70` | FILE-AUDIT(agent-tools) (local_auth.rs:2096) | none; id = sha(source, call, tool), so it joins recorder frames by call id | before effects | files only |
| thread limit / later refusals | tool result text `THREAD_LIMIT` `nessa-conversation/src/mcp_servers/conversation_tools.rs:755` | recorder frames only | frame order | — | `mcp.jsonl` |
| report waiting for delivery | `waiting_reports` `nessa-conversation-stores/src/infrastructure/thread_reports.sql:4` (row removed once delivered) | `thread-reports.sqlite3` | none | before send is submitted | none (row is deleted) |
| report delivery state | `ReportRow.state: DeliveryState` values.rs:615-635 | `ownership.sqlite3` snapshot | none | snapshot write | none |
| report reached parent | report turn in parent's REC (`thread_reports.rs:1-24`) | REC | parent position | save commit | `conversation.read(parent)`; `awaitThread` stress-shared.mjs:1046 |
| thread closed / parked | `closed_threads` schema.sql:174 | META | none | commit | none (unverified) |
| subscription (agent `subscribe` tool) | no record: reads committed events by cursor (`conversation_tools.rs:1001-1030`) | REC | cursor | — | — |
| ownership transition | ownership audit `ownership_audit.rs:39` | FILE-AUDIT(ownership) | none | — | files |
| owner transfer of a conversation | `owner_transfers` schema.sql:215, PK uses `departure_revision` | META | `departure_revision` | commit | `owner.transfer` |

## Safety / access

| fact | owning record | store | ordering key | visible when | read today |
|---|---|---|---|---|---|
| committed access mode | `conversations.approval_mode` schema.sql:42 (+ the other places in the Turns table) | META | `change_revision` | commit | `view.approvalMode` |
| requested vs committed vs recovery | mode audit mode_audit.rs:60-83 | FILE-AUDIT(approval-mode) (local_auth.rs:1920) | **`observedAtMs` only** | file sync | files only |
| directory grant | `directory_grants` + `directory_grant_changes.sequence` `nessa-conversation-stores/src/infrastructure/directory_grants/schema.sql:14,28` | `directory-grants.sqlite3` | change `sequence`; row `revision` | commit | `directory.grants` |
| directory decision (allow/refuse, policy ids) | `directory_decisions.sequence` schema.sql:44 | same | `sequence` | written before the call is answered | SQL only |
| share grant, epoch | `share_grants.policy_revision` → `share_grant_changes.sequence` grants.sql:13,46 | GRANTS | `sequence` | commit | `grants.page`, `grants.subscribe` |
| per-receiver grant log | `grant_log (receiver_id, position)`, `grant_streams.head` grants.sql:101,109 | GRANTS | `position` | commit | `grants.subscribe` → `GrantsChanged.cursor` (generated.rs:4631) |
| refusal of an issue thread action | `policy_decisions.seq` issues.sql:196 | issues.sqlite3 | `seq` | before answer | SQL only |
| connector use / changes / drive tools / settings / window control / MCP apps | `*_audit.rs`, local_auth.rs:2100-2270 | FILE-AUDIT(connector-use, changes, drive-tools, settings, window-control, mcp-apps) | **`observedAtMs` only** (settings_audit.rs:5 says so) | file sync | files only |
| session sign-ins/outs | session journal `session_journal.rs:49-57`, file name `session-<observedAtMs>-…` | FILE-AUDIT(sessions) (local_auth.rs:468) | **wall-clock file name** | file sync | files |

## Enterprise access

| fact | owning record | store | ordering key | visible when | read today |
|---|---|---|---|---|---|
| people, memberships, credentials, groups, group members, offers, guest admissions | `Registry` JSON `nessa-auth/src/adapters/local/registry.rs:300-337`; persisted whole at `persist` :1481 | registry JSON file (local); Postgres `registry_documents(scope, revision)` + `registry_fence.epoch` (`nessa-postgres/src/registry.rs:24-31`) when hosted | document `revision` (:304); `transitions` (:314), `group_transitions` (:322, last `KEPT_GROUP_TRANSITIONS = 512`, `registry/groups.rs:35`), `offer_transitions` (:331) in append order | whole-file replace | `group.list` / `group.members`, `person.membership`, `share.offers`, `credential.list` |
| team profiles / connectors / model accounts | `documents(organization, kind, revision, body)` `nessa-conversation-stores/src/infrastructure/agent_profiles/mod.rs:30-35` | `team-profiles.sqlite3` (leader.rs:55) or Postgres | `revision` per (org, kind) | commit | `profile.list` (`team_profiles.rs:300`), `connector.list`, `modelAccount.get` (`model_accounts.rs:243-250`) |
| change requests for those | `requests` agent_profiles/mod.rs:36, keeps the last `KEPT_REQUESTS = 1024` (:71) | same | `revision` | commit | none |
| profile bound to a chat | `bindings(conversation → profile)` agent_profiles/mod.rs:44 | same | **none** | commit | `profile.list` `conversationProfileId` |
| connector credential | `credentials(revision)`; `revocations(version, due_ms)` `nessa-mcp-authorization/src/infrastructure/connector_credentials.rs:36,42` | sqlite / Postgres | `revision` | commit | `connector.list` |
| agent accounts | `agent_accounts.revision`; `agent_account_changes.sequence` `nessa-gateway-machines/src/agents/infrastructure/accounts/schema.sql:4,60`; `agent_account_processes.sequence` :92 | accounts sqlite | `sequence` | commit | `agentAccount.list` |
| agent account folders | `accounts/<agent>/<id>/` under the gateway's `auth` folder (`DiskAccountFolders`), mode 0700 | disk | (agent, id) | made at add, deleted at removal or by the start sweep | `agentAccount.list` |
| person links (paired credentials) | `person_link_changes.sequence` grants.sql:84 | GRANTS | `sequence` | commit | SQL |
| org links | `org_link_changes.sequence` grants.sql:164 | GRANTS | `sequence` | commit | `org.linkStatus` |
| registry refusals | `registry_refusal_audit.rs` (unverified format) | — | — | — | — |

## Enterprise turns (TTURN, TTOKEN, BUDGET)

| fact | owning record | store | ordering key | visible when | read today |
|---|---|---|---|---|---|
| token usage per request | `model_usage(seq UNIQUE, run_epoch, store_incarnation)` `nessa-model-egress/src/infrastructure/ledger.sql:1-17`; global counter `ledger_sequence` :24 | egress ledger (Postgres / sqlite) | `seq` (global) | commit at admit; `settled_at_ms` at settle | `modelUsage.list`, `usage.summary` |
| budget limit | `cost_limits.revision`, `limits_revision` ledger.sql:26-32; `limit_requests` :33 | same | `revision` | commit | `budget.list` / `budget.set` |
| budget account balance | `budget_accounts.version` :34 | same | `version` per account+period | commit | `budget.list` (unverified) |
| permit | `budget_permits.seq` :38 | same | `seq` | commit | SQL |
| budget refusal | `budget_refusals` :41, PK (incarnation, conversation, turn), **`at_ms` only** | same | **none** | commit | SQL; plus the copy in REC (see the last section) |
| turn revoked (key removed) | `turn_revocations(run_epoch, at_ms)` :45 | same | `run_epoch` per turn | commit | SQL |
| egress leader | `egress_holder(holder, until_ms)` :22 | same | **`until_ms` (wall clock)** | commit | — |
| provider reconciliation | `provider_days` `provider_days.sql:1` | same | `day` + `checked_at_ms` | commit | `usage.summary` (unverified) |

## Issues

All in `issues.sqlite3` (`nessa-server/src/composition/issues.rs:52`), schema `nessa-issues/src/infrastructure/issues.sql`.

| fact | owning record | ordering key | visible when | read today |
|---|---|---|---|---|
| issue state | `issues` :10, `version` (+1 per change), `change_seq` :33-34 | `version`; `change_seq` per owner (`issue_meta.change_seq` :57) | commit | `issue.read`, `issue.children`, `issue.follow` → `place` and `IssueFollowed.issue.changeSeq` |
| store identity | `store_meta.incarnation` :63 | incarnation | creation / restore | — |
| assignment (lead/helper) | `assignments.assignment_id` AUTOINCREMENT :72 | `assignment_id` | commit | `issue.read` |
| timeline entry | `entries.seq` :88-89 | `seq` | commit | `issue.read` |
| note owed to lead | `issue_note_outbox` :104 (state owed / left / recall / dead) | **none** (`updated_at`) | commit | SQL |
| lead brief | `issue_lead_briefs.generation` :219 | `generation` | commit | SQL |
| policy decision | `policy_decisions.seq` :196 | `seq` | before answer | SQL |
| source/mirror | `project_sources.source_version` :131-140; `issue_links` :173 | `source_version` | commit | `issue.readSource` |

## Sharing / teams

| fact | owning record | store | ordering key | visible when | read today |
|---|---|---|---|---|---|
| resource share (chat/channel/issue) | `resource_shares.revision` → `resource_share_changes.sequence` grants.sql:118,133 | GRANTS | `sequence` | commit | `share.list`, `conversation.shares` |
| share end | `resource_shares.ends_at_ms` grants.sql:125 | GRANTS | **wall clock decides "ended"** | the clock passing it | `share.list` |
| channel coordinator | `channel_coordinator_replacements.generation` `nessa-conversation-stores/src/infrastructure/channels.sql:41-47` | `channels.sqlite3` | `generation` | commit | `channel.list` |
| channel transfer | `channel_transfers.at_ms` channels.sql:109-119 | same | **`at_ms` only** | commit | — |
| group-owned conversation | `conversations.owner_kind/id`, `catalogue_owners.head` schema.sql:20-28 | META | owner `head` / `change_revision` | commit | `conversation.list`, `catalogueHead` |

## Sandboxes / hosted

| fact | owning record | store | ordering key | visible when | read today |
|---|---|---|---|---|---|
| sandbox state | `sandbox_records.revision`, global `sandbox_revision.last` `nessa-sandbox/src/infrastructure/sql_store.rs:18-25`; body has `Generation`, `InstanceNonce` (:12) | sqlite / Postgres | `revision` (global) | commit | `view.sandbox`; `conversation.resetSandbox` |
| work lease for a turn | `SessionChange::Lease(LeaseRecord)` storage.rs:585; `LeaseRecord::Issued` / `Refused` with `LeaseRevision` `nessa-sdk/.../sessions/leases.rs:31-50` | REC | `LeaseRevision` + position | save commit | `view.lease` |
| deployment leader | `deployment_lease(epoch, deadline timestamptz)`, `leader_route.epoch` `nessa-postgres/src/lease.rs:16-37` | Postgres | `epoch` (expiry is the Postgres clock) | commit | `server.health` / `server.activity` (unverified) |
| placement | `placement_sequence.epoch`, `cells.epoch`, `deployments.epoch` `nessa-postgres/src/placement.rs:18-42` | Postgres | `epoch` | commit | — |
| org tenancy | `org_tenancy` `nessa-postgres/src/tenancy.rs:12`; `nessa-sql/src/tenancy.rs:16` | Postgres / sqlite | (unverified) | — | `nessa cell tenancy` |
| Postgres operator audit | `audit_events.sequence bigserial` `nessa-postgres/src/audit.rs:10` | Postgres | `sequence` | commit | SQL |
| cloud boxes | `FileCloudBoxStore` `cloud-boxes/` + `cloud-boxes-audit` (local_auth.rs:307,385) | files | (unverified) | — | `cloud.boxes.list` |

## Apps / MCP

| fact | owning record | store | ordering key | visible when | read today |
|---|---|---|---|---|---|
| installed app | `installed_apps`, `installed_app_assets` `nessa-app-package/src/infrastructure/installed_store.sql:1-6` | sqlite | **none** | commit | `apps.installed` |
| app audit | FILE-AUDIT(apps) `nessa-server/src/composition/installed_apps.rs:32` | files | none | — | files |
| MCP server config | `agents.mcpServers` block in `config.json`; `revision` = keyed hash of the block (`nessa-conversation/src/mcp_servers/infrastructure/stored_servers.rs:230`, `config_store.rs:1-20`) | config.json | **hash, so it has no order** | file rewrite under lock | `mcpServers.list` |
| MCP server audit | `conversations/audit/mcp-servers` (local_auth.rs:1706) | files | none | — | files |
| MCP app calls | FILE-AUDIT(mcp-apps) (local_auth.rs:1926) | files | none | — | files |

## Terminals

| fact | owning record | store | ordering key | visible when | read today |
|---|---|---|---|---|---|
| terminal saved record / resume | one file per terminal with `generation` (helper revision) `nessa-gateway-desk/src/terminal/resume_store.rs:1-20`, `record.rs:23` | private folder | `generation` | file write | `terminal.list`, `terminal.resumeSettings`, `terminal.history` (`nessa-gateway-desk/src/terminal_methods/shapes.rs`) |
| live terminal output | socket events `terminal.output` | memory | per-socket event sequence (`product/event_sequence.rs:1-6`) | on send | subscription frames |

## GitHub / webhooks

| fact | owning record | store | ordering key | visible when | read today |
|---|---|---|---|---|---|
| relay events | `events(user, repo, sequence)` `nessa-gateway/src/github_relay/infrastructure/schema.sql:10-20`; `bindings.cursor`, `generation` :1-6 | `github-relay/inbox.sqlite` (composition/github_relay.rs:40) | `sequence` per repo | commit | `github.liveEvents`, `nessa github events` |
| relay audit | `audit(before_cursor, after_cursor, observed_at)` :23; `binding_audit` :36 | same | cursors | commit | SQL |
| webhook delivery | `deliveries(registration, conversation, incarnation, position)` `nessa-webhooks/src/infrastructure/outbox/schema.sql:45-56`; `cursors.position` :35 | `webhooks.sqlite` (composition/webhooks.rs:67) | REC `(incarnation, position)` | commit | `conversation.webhook.cursor` |
| webhook audit | `audit(id TEXT, published)` :61, trimmed after publish to `webhook-audit/` (webhooks.rs:81) | sqlite, then files | **none** | — | files |
| github connect | FILE-AUDIT(github) (composition/github.rs:60) | files | none | — | `github.status` |

## Onboarding / backup / store reset

| fact | owning record | store | ordering key | visible when | read today |
|---|---|---|---|---|---|
| agent readiness | HTTP `/onboarding/agents` (`nessa-gateway/src/server/entrypoint/http.rs:25`) built from probe + `SignInEvidenceStore` | memory | none | on request | `readiness()` stress-shared.mjs:1355 |
| backup inventory decision | `backup/inventory-decisions.jsonl`, line `inventory-decision-N` `nessa-backup/src/infrastructure/decision_audit.rs:1-20,49,73` | file | `N` | whole-file replace + sync | file |
| backup snapshot content | `event_streams` / `event_records` `nessa-backup/src/infrastructure/snapshot.rs:564-577` | snapshot file | stream positions | at capture | `nessa-server` backup verify bin |
| accepted restore | `backup/accepted-restore.txt` (local_auth.rs:1612-1614) | file | none | — | file |
| store reset | conversations folder moved aside when a store is older (`store_reset.rs:1-26`) | filesystem | none | startup | (docs/state/services/storage/conversation-store-reset.md) |
| vault | `vault.status` | (unverified) | — | — | `vault.status` |

## Devices / pairing

| fact | owning record | store | ordering key | visible when | read today |
|---|---|---|---|---|---|
| paired receiver + access epoch | `receivers.access_epoch`, `receiver_transitions.sequence` `nessa-conversation-stores/src/infrastructure/receiver_authority.sql:3-30`; `receiver_policy.revision` :33 | receiver authority sqlite | `sequence`; `access_epoch` | commit | `devices.list`; `conversation.recordsHead` / `recordsPage` take `access_epoch` (socket.rs:5411-5416) |
| pairing / credential | `Registry.pairings`, `credentials` registry.rs:308-310 | registry JSON | registry `revision` | whole-file replace | `pairing.status`, `pairing.pending` |
| phone outbox | `phone_intent`, `phone_intent_event` `nessa-client-core/src/outbox/infrastructure/schema.sql:1,22` | client sqlite | (unverified) | — | phone side only |
| paired reader cache | `transcript_records`, `catalogue_entries`, `grant_rows`, … `nessa-client-core/src/read_only_sync/infrastructure/cache/schema.sql:1-143` | client cache | source positions | after sync | `lib/stress-paired-catalogue.mjs` |

## Window-visible state (what the desktop reads)

| fact | owning record | ordering key | visible when | read today |
|---|---|---|---|---|
| conversation view | projection `nessa-projection/src/projection.rs`; `view.revision = "{epoch}:{counter}"` (`bump` :1407-1410; epoch is a transient UUID, :811-817) | `ConversationViewed.cursor {incarnation, position}` (generated.rs:4508, 4537) | subscription frame | `conversation.subscribe`; the window drops frames behind the applied cursor (`src/desktop/workspace/adapters/gateway/gateway-source.ts:30-35`) |
| conversation list rows | `summaries` schema.sql:149 + live `running` | **none**: "its list rows carry none, so this adapter counts" (gateway-source.ts:30-33); rows carry `updated_at_ms` | `conversation.listed` frame | `conversation.subscribeList`; `conversation.list` |
| waiting-review notices to host | `permission.reviewWaiting` event (generated.rs:4928) on the socket sequence | per-socket sequence (`event_sequence.rs`) | on write | `hostNotices` stress-shared.mjs:1712 |
| grants / issues / agents | `GrantsChanged.cursor`, `FollowsChanged.place` of the issues, `FollowsChanged` of the agents (no place) | as named | frame | subscriptions |

## Process / at-rest state (the checks that exist today)

| check | file:line | what it reads | ordering / end condition |
|---|---|---|---|
| conversation-stress "at rest" | call site `verification/desktop/scripts/conversation-stress.mjs:893-901`; body `lib/stress-shared.mjs:1822-1862` | `readWithReviews` → `conversation.read` + `permissionReview` (`untilView` :137); every `messageEnded` (evidence.mjs:27), `pending.length==0`, `permissions.length==0`; text has no "Denied automatically" / "display limit"; host notices `syncs>0 && up.length==0` (:1849-1852) | polling with `Date.now()` deadlines (60 s, 15 s); no head position |
| conversation-chaos `check()` | `conversation-chaos.mjs:650-850` | `whole(view)` (transcriptState complete, :530); no running / pending / permissions / `approvalModeChange` / `modelChange` (:651-672); artifacts fetchable (:675-688); `allEvents` replay (:617-647); each sent turn settled exactly once (`turn.ended`, or `state.changed:cancelled`) (:700-758); `messageStatus` of notes (:802-815); title in list == read (:816-844); followers' event ids equal replay (`lib/stress-followers.mjs:517-580`); gateway log has no panic (:848) | replay end = **"no event for `quietMs` 1.5 s"** (`Date.now`, :617-641), not the stream head |
| settle before check | `conversation-chaos.mjs:545-614` | re-reads moving conversations until a confirming pass changes nothing | `SETTLE_MS` wall time |

## Facts with more than one owner or no ordering key

**More than one owner:**

1. **Approval mode is kept in four places.**
   - `conversations.approval_mode` (schema.sql:42), written by `store.rs:1683` and `store/model_changes.rs:281`.
   - `mode_requests` (schema.sql:63).
   - The mode audit files (mode_audit.rs:60-83).
   - `SessionChange::ConfigurationChanged` in REC (storage.rs:482).

   Desktop reads take the mode from the META row (`nessa-conversation/src/application/service.rs:4013-4017`, `:2865-2869`). The paired-reader `retained_view` takes it from the REC snapshot instead (`selection_of_snapshot`, projection.rs:879-899), and defaults to `ask` when the fold has none. So two readers can show different modes.
2. **The model is kept in four places.**
   - `conversations.model` (schema.sql:41).
   - `model_requests` (schema.sql:78).
   - `SessionChange::ModelChanged` (storage.rs:480) and `snapshot.provider.model_id()` (projection.rs:897).
   - A copy in `history_fence.agent/model` and `message.agent/model` (scheduled_messages.sql:107-108, 68-69).

   It has the same desktop-vs-paired-reader split as item 1.
3. **The agent** is kept in `conversations.agent` (schema.sql:40), `agent_switches`, the REC `provider.name()` (projection.rs:880), and `history_fence.agent`.
4. **Budget refusal** is in `budget_refusals` (ledger.sql:41) and is also written onto the turn as `SessionChange::TurnOutcome` / `TurnOutcomeRecord.budget_exhausted` (storage.rs:626; `nessa-agent-launch/src/protocol.rs:119`). The view reads the REC copy (projection.rs:663).
5. **Thread reports** are in `waiting_reports` (thread_reports.sql:4) and in `OwnershipSnapshot.reports[].state` (values.rs:615-635). The delivered report is then a turn in the parent's REC. `thread_reports.rs:13-16` says both are durable when ownership is composed.
6. **Owner ask** is in `summaries.ask` (schema.sql:155) and `owner_decisions.ask` (:191). Both are in one META transaction (comment schema.sql:178-186), so the risk is low.
7. **Pairing** is in `Registry.pairings` / `credentials` (registry JSON, registry.rs:308-310) and in `receivers` / `receiver_transitions` (receiver_authority.sql). They are split by concern (credential vs access epoch), but a check must pick one. Needs a decision.
8. **Queue and steer** are in REC `QueueDecision` (storage.rs:506) and in EXEC-AUDIT `QueueAdmitted` / `Reordered` / `SteeringAcknowledged` (audit.rs:627-633). The audit is evidence; REC is the state.
9. **Webhook audit** goes to the sqlite `audit` table (outbox/schema.sql:61), is projected to `webhook-audit/` files, and the published rows are trimmed (:75-77).

**Ordered only by timestamps, or not ordered:**

1. **EXEC-AUDIT `sequence`** is per process (`writerId` is a fresh UUID and the counter starts at 0; audit.rs:182-184, 230). Across a restart, only `observedAtMs` orders it.
2. **Every FILE-AUDIT dir** is ordered only by `observedAtMs`. This covers turn-origins, approval-mode, agent-tools, connector-use, changes, settings (settings_audit.rs:5 says this outright), window-control, ownership, drive-tools, mcp-apps, creation, deletion, apps, github, voice, and the sessions journal. The sessions journal also puts the wall-clock ms in the file name (session_journal.rs:51). The swarm plan's ±2 ms band applies to these.
3. **Sign-in evidence:** the newest is chosen by `settled_at_ms` (wall clock) across conversations, kept in memory only (sign_in_evidence.rs:8-22; sign_in.rs:30-35).
4. **`ConversationView.revision`** is `epoch:counter` with a transient UUID epoch (projection.rs:811-817, 1407-1410). It cannot be compared across processes or projections; use the subscription cursor `{incarnation, position}`.
5. **List rows have no gateway ordering key.** The window mints its own counters (gateway-source.ts:30-35). The rows carry `updated_at_ms` (summaries schema.sql:149-153).
6. **acp-recorder** frames have no time and no sequence (acp-recorder.mjs:39-41). Order is line order inside one per-process file. The swarm plan's "time field in microseconds" does not exist yet.
7. **Stop receipt** is on its own control stream (creation.rs:65-67). It has no order against the conversation stream's cursor.
8. **Ordered only by time or rowid:**
   - `permission_rule_audit`: `observed_at_ms`, text PK (store.rs:35-49).
   - `budget_refusals` (`at_ms`).
   - `channel_transfers` (`at_ms`).
   - `issue_note_outbox` (`updated_at`).
   - scheduled `audit` (`id` rowid + `at_ms`).
9. **No order at all:**
   - `ownership.sqlite3`: one snapshot body replaced whole, no revision (ownership.rs:47-50).
   - `profile bindings` (agent_profiles/mod.rs:44).
   - `installed_apps`.
   - MCP config `revision` (a hash, stored_servers.rs:230).
10. **Expiry decided by the wall clock:**
    - `resource_shares.ends_at_ms` (share end).
    - `egress_holder.until_ms`.
    - `deployment_lease.deadline` (Postgres clock).
    - `message.fence_until_ms` / `due_at_ms`.
11. **Open permission reviews and questions** have no durable record (authority.rs:1). Only their settlement reaches EXEC-AUDIT.
12. **The at-rest checks** end on quiet windows and `Date.now()` deadlines (stress-shared.mjs:137-150; conversation-chaos.mjs:617-641; stress-followers.mjs:526-545). They never compare against a stream head, even though a head exists (`conversation.recordsHead`, socket.rs:5411, for paired readers; and the REC cursor).
