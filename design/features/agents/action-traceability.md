# Feature: Agent action traceability, rule citations, origin steers, and chat details scorecard

## User intent

Nessa wraps external agent loops (Claude Code, Codex, Kiro, Antigravity, OpenCode, and Standard ACP) so people and the meta-harness can inspect what happened during every turn and across a conversation without guessing from coarse error buckets or wall-clock spans polluted by human wait time:

1. **Raw action traceability (Phase 1):** Persist when and how each permission review was answered (`PermissionAnswered` with arrival timestamp and decision basis), separate human approval wait from active tool execution time, preserve built-in tool names alongside secret-free target fingerprints and typed failure classes (`ToolOutcomeClass`), and retain terminal live context window occupancy and provider cost on durable turn records even when OpenTelemetry is off.
2. **Verified project-rule usage citations (Phase 1):** Instruct agents in `PROJECT_RULES_PREAMBLE` to append a trailing `[nessa-rules: id@rev, ...]` line when confirmed project rules shaped a turn; strip that machine trailer from visible assistant messages, validate every cited `(id, rev)` against the turn's admitted rule snapshot, and record verified uses (`turn | ask_owner | helper`) in `metadata.sqlite3`.
3. **Origin-distinguished, batch-queryable steers (Phase 1):** Steers and overrides can originate from a person (`Person`, `Grant`), another `Agent` (`thread`, `execution`), a `Workflow`, an external `Event`, `DecisionHelper`, `AutoPick`, an MCP `App`, a `Plugin`, a `Nudge`, or `Internal` automation. Both pure trace folds and the batch-queryable steer index (`scorecard.listSteers`, `scorecard.listMoreSteers`, and `projects.markSteersEvaluated`) keep steer origins explicitly typed so non-human automation or multi-agent handoffs are never miscounted as human disagreement.
4. **Pure metrics engine and scorecard backend/client source (Phase 2):** Compute a conserved 6-way timeline breakdown, tool volume/reliability/thrash metrics, origin-partitioned steer counts, and cited project rules in a zero-I/O `crates/nessa-trace-core` crate, and answer `#3385`'s `ScorecardSource` from the gateway and `scorecardGateway` without cluttering every turn in the main chat transcript.

Sources:

- [Scorecard of a chat](../desktop/chat-scorecard.md): `ScorecardSource` contract and scorecard UI components (`#3385`).
- [Tool-trace waterfall live and settled disclosure](../desktop/tool-trace.md): per-turn tool waterfall in the chat stream (`<ToolTrace>`).
- [Project rules](project-rules.md): confirmed project rules `(id, rev, text)` injected per turn (`PRUL-004`, `PRUL-011`, at most 128 in force) and rule-basis validation (`PRUL-005`).
- [Decision helper screens asks and answers the easy ones](decision-helper.md): screening window (`asked_at_ms..shown_at_ms`), `shown_at_ms` surfacing, `AutoPick`, and `ChangeOfPlan` follow-ups (`DHLP-002`, `DHLP-003`, `DHLP-012`).
- [Reviews and questions an agent puts to the person](reviews-and-questions.md): tool permission reviews, remembered rules, deadlines, and native/`ask_owner` questions (`REVIEW-001`..`REVIEW-011`).

## Scope fence

### In scope (Phase 1 and Phase 2)

- **Durable SDK, ACP, and MCP traceability (`SCHEMA_VERSION = 7` unchanged):**
  - `ExecutionUpdate::PermissionAnswered` (`Update::PermissionAnswered`) carrying `{ id, tool_id, effect, basis }` (`Person`, `Rule { rule_id }`, `Mode`, `Hook { index }`, `Deadline`) stamped via the injected arrival/commit clock, and shifting `TraceRecorder` `execute_tool` spans to post-approval execution.
  - Optional `tool_name`, `ToolOutcomeClass`, and secret-free 64-bit `target_fingerprint` on `ToolCallUpdate` / `snapshot::tools::Tool` populated across vendor profiles and `nessa-mcp-client`.
  - Terminal `context_used`, `context_size`, and `cost` retained from ACP `usage_update` onto `PromptUsage` / `SavedUsage`.
  - Zero-latency `[nessa-rules: id@rev, ...]` citation instruction in `crates/nessa-acp/src/executions/prompt_content.rs` (`PROJECT_RULES_PREAMBLE`).
- **Zero-I/O pure metrics core (`crates/nessa-trace-core`):**
  - Conserved 6-way sweep-line timeline fold (`timeline.rs`), tool outcome & bounded ring-buffer thrash tracker (`tools.rs`), origin-distinguished steer classification & fold (`steers.rs`), trailing `[nessa-rules: id@rev, ...]` parser & admitted-snapshot validator (`rule_citations.rs`), and generic-ID Kani proofs (`*_proofs.rs`).
- **Gateway persistence, RPC, projection, and `ScorecardSource` client adapter:**
  - `metadata.sqlite3` schema v29 tables `conversation_steers`, `steer_send_requests`, and `project_rule_uses` (`turn | ask_owner | helper | steer`) governed by `CedarScorecardPolicy` and queried via `scorecard.*` and `projects.markSteersEvaluated`.
  - `nessa-projection` -> `nessa-session-view` (`SessionView`) attaching trailer-stripped assistant display text, folded session/turn traceability summaries, and grouped scorecard tool sections/timelines.
  - Pure desktop view-model (`src/desktop/workspace/model/chat-activity.ts`) and `scorecardGateway` (`src/desktop/workspace/adapters/gateway/scorecard-gateway.ts`) implementing `#3385`'s `ScorecardSource`.

### Out of scope (deferred / strictly fenced)

- **Desktop `.tsx` / `.css` mounting & browser UI evaluation story (`#3379`):** mounting `ScorecardRow` and `ScorecardFocus` in `.tsx` views and the browser evaluation story stay in `#3379`'s UI wiring PR so this backend + client-source change touches zero `.tsx` or `.css` files.
- **Phase 3 Decisions v2 UI (DO NOT TOUCH):** `src/desktop/workspace/ui/decisions/**`, `src/desktop/workspace/ui/channels/channel-settings-sheet.tsx`, and `src/desktop/settings/ui/decision-settings-rows.tsx` are strictly excluded to avoid colliding with concurrent Decisions v2 UI work.
- **Phase 4 autonomous self-evolving meta-harness loops:** automated prompt rewriting, autonomous rule creation without person confirmation (`PRUL-002`), and `World.metrics` cross-run benchmark grading remain deferred to Phase 4.
- **Inline per-turn chat transcript scorecards:** metrics do not render below every assistant turn in the main message list; `<ToolTrace>` keeps its concise single-line disclosure there while the scorecard is served on demand through `ScorecardSource`.
- **Subagent SQLite ownership timestamps:** adding `at_ms` columns to `SqliteOwnershipStore` (`nessa-session-store/src/ownership.rs`) is deferred; parent turns already bound subagent tool invocations through `SubagentTool` call intervals.

## Single-authority table (Gate 13)

| Fact or decision | Single owner (path) | Other processes / layers |
| --- | --- | --- |
| Turn scheduling timestamps, `PermissionAnswered` (`observed_at_ms`, `basis`), tool `tool_name` / `outcome_class` / `target_fingerprint`, and `SavedUsage` (`context_used`, `context_size`, `cost`) | `crates/nessa-session-records/src/snapshot/` (committed via `crates/nessa-session-store`) | `TraceRecorder` (`crates/nessa-agent-ports/src/agent_execution/traces/recorder.rs`) is an observational span sink only, never read as durable state |
| Conserved 6-way turn/session timeline partition and unclipped gross user-wait unions | `crates/nessa-trace-core/src/timeline.rs` (`fold_turn_timeline`, `SessionTimeline`) | `nessa-projection` calls `nessa-trace-core`; `chat-activity.ts` formats pre-folded millisecond buckets with largest-remainder percentages and never re-sweeps raw events |
| Tool outcome partition (`Ok` vs `executed_faults` vs `governance_blocks` vs `cancelled_calls`), peak concurrency, and bounded ring-buffer thrash (`consecutive_fail_streak`, `edit_oscillation_count`) | `crates/nessa-trace-core/src/tools.rs` (`ToolOutcomeClass`, `ToolTracker`, `fold_session_tools`) | ACP/MCP adapters classify wire outcomes into domain `ToolOutcomeClass`; UI reads projected counts only |
| Steer origin classification (`SteerOriginKind`, `is_human`), signal classification (`SteerSignalKind`, `own_words` vs `against_recommended`), and origin-partitioned session fold | `crates/nessa-trace-core/src/steers.rs` (`SteerOriginKind`, `SteerSignalKind`, `SteerAccumulator`) | Turn origin attribution remains owned by `TurnOrigin` in `crates/nessa-conversation/src/application/service/sending/turn_origins.rs` and maps into `SteerOriginKind` |
| Trailing `[nessa-rules: id@rev, ...]` stripping and admitted-snapshot `(id, rev)` validation | `crates/nessa-trace-core/src/rule_citations.rs` (`extract_rule_citations`, `filter_admitted_citations`) | Rule lifecycle and CAS revision validity remain owned by `crates/nessa-conversation-core/src/project_rules.rs` |
| Cross-conversation batch-queryable steer index (`conversation_steers`), send idempotency (`steer_send_requests`), and `scorecard.listSteers` / `scorecard.listMoreSteers` / `scorecard.sendSteers` / `projects.markSteersEvaluated` | `crates/nessa-conversation-stores` (`metadata.sqlite3` v29) exposed by `crates/nessa-conversation` after `CedarScorecardPolicy` admission | Read/send wire handlers in `crates/nessa-gateway-scorecard` and `scorecardGateway` |
| Verified project-rule usage ledger (`project_rule_uses` across `turn`, `ask_owner`, `helper`, `steer`) | `crates/nessa-conversation-stores` (`metadata.sqlite3` v29) written on verified turn settlement, `ask_owner` rule basis admission, and helper verdict | Read via `scorecard.listRules` and `scorecard.getOverview` |
| Pure workspace activity formatting and `ScorecardSource` gateway client translation | `src/desktop/workspace/model/chat-activity.ts` and `src/desktop/workspace/adapters/gateway/scorecard-gateway.ts` | Consumed by `#3385`'s `ScorecardSource` port (`src/desktop/scorecard/application/ports.ts`) |

## Wait and failure matrix (Gate 15)

| Boundary / wait | Concurrent event or fault while waiting | Deterministic outcome |
| --- | --- | --- |
| Permission review open (`PermissionRequested` emitted, awaiting answer) | Parallel tool call is already actively executing in the same turn | Conserved sweep-line attributes overlapping milliseconds to higher-priority `tool_exec_ms` (keeping 6-bucket sum equal to `settled_ms - submitted_ms`), while `gross_permission_wait_ms` records the full unclipped permission wait |
| Permission review or question open | Turn is stopped (`Cancelled`), deadline expires, or runtime shuts down before tool runs | Open wait window closes at `settled_ms` (`Deadline` basis on timeout; `CancelledByStop` on tool stop); no post-approval `ToolExec` window opens, and `CancelledByStop` increments `cancelled_calls` rather than `executed_faults` |
| `OwnerAsk` screened by decision helper (`asked_at_ms..shown_at_ms`) | Person answers in chat before helper verdict, or 20s screening deadline surfaces the ask | `asked_at_ms..min(shown_at_ms, settled_at_ms)` folds into `waiting_on_helper_screening_ms`; any post-surface wait `shown_at_ms..settled_at_ms` folds into `waiting_on_user_question_ms`; late helper verdict is dropped (`DHLP-002`) |
| Live assistant text streaming | Final chunk temporarily holds partial `[nessa-rules: r1` before closing `]` or contains malformed `[nessa-rules: ???]` | Unclosed or syntactically malformed markers are left untouched (never corrupting surrounding prose or Markdown brackets); once the valid trailing line completes, projection strips it cleanly |
| Turn in flight with admitted rules snapshot `[(r1, 2)]` | Person edits `r1` to `rev 3` or retires `r1` mid-turn, or model hallucinates `r1@99` / `unknown@1` | Trailer validation checks against the turn's admitted snapshot `[(r1, 2)]`: `r1@2` is accepted for that turn, `r1@99` and `unknown@1` are dropped from `project_rule_uses`, and the machine trailer is still stripped from visible chat text |
| Clock skew or zero-length timestamps in saved/imported records | `settled_ms <= submitted_ms`, `started_ms` outside `[submitted_ms, settled_ms]`, or `window.end_ms <= window.start_ms` | `started_ms` clamps into `[submitted_ms, settled_ms]`, non-positive intervals are ignored, all durations use `saturating_sub`, and the 6 conserved buckets still sum identically to `settled_ms.saturating_sub(submitted_ms)` |
| `metadata.sqlite3` index write on turn settlement (`conversation_steers`, `project_rule_uses`) | Replay/recovery re-processes an already-indexed execution or SQLite write fails | Composite primary keys make replays idempotent; a survivable index error logs diagnostics without rolling back committed `nessa-session-records` (`Gate 7`) |

## Time and space complexity

- **`timeline::fold_turn_timeline`:** `O(E log E)` time and `O(E)` auxiliary space for `E` intervals in a turn (`O(1)` stack space with zero heap allocation when `E <= 7`, sorting up to 16 stack sweep endpoints before running the single shared sweep pass). **`SessionTimeline::record_turn`:** `O(1)` time and `O(1)` space per turn.
- **`tools::ToolTracker` & `fold_session_tools`:** `O(C log C)` time and `O(C)` space across `C` active tool windows in a turn for peak concurrency; `O(1)` time and `O(1)` fixed stack space (`16` `(tool_key, target_fingerprint)` slots for failure streaks and `16` path slots x `4` recent distinct blob hashes for `A -> B -> A` edit oscillations) with zero unbounded growth across long sessions.
- **`steers::SteerAccumulator` & `fold_steers`:** `O(S)` time across `S` steer signals (`O(1)` per event) and `O(1)` fixed space.
- **`rule_citations::extract_rule_citations`:** `O(L + K * A)` time where `L` is the trailing line length (`O(1)` early exit when trimmed text does not end with `]`), `K` is cited tokens on the trailing line (`K <= 128`), and `A <= 128` (`MAX_RULES_IN_FORCE`) is the turn's admitted rule slice; `O(min(K, A))` output space and zero heap allocations when no valid trailer is present.
- **`scorecard.listSteers` / `scorecard.listMoreSteers`:** `O(R + log N)` indexed SQLite scan bounded by page limit (`<= 200`) and `MAX_PAYLOAD_BYTES` (`65,536`).

## Requirements

- **ATRACE-001** [provable]: For every turn with arbitrary `u64` timestamps and overlapping parallel intervals, the 6-way timeline fold (`queue_wait_ms`, `tool_exec_ms`, `waiting_on_user_permission_ms`, `waiting_on_user_question_ms`, `waiting_on_helper_screening_ms`, `agent_compute_ms`) is non-negative and sums identically to `settled_ms.saturating_sub(submitted_ms)` under strict priority (`queue_wait > tool_exec > permission_wait > question_wait > helper_screening > agent_compute`), while unclipped `gross_permission_wait_ms` and `gross_question_wait_ms` satisfy `waiting_on_user_permission_ms <= gross_permission_wait_ms <= total_ms` and `waiting_on_user_question_ms <= gross_question_wait_ms <= total_ms`.
  Proof: `proof_atrace_001_timeline_conserved`, `proof_atrace_001_parallel_tool_dominates_waits`, `proof_atrace_001_session_sum_conserved`
- **ATRACE-002** [provable]: `SteerOriginKind` partitions all 11 steer origins without overlap or loss into `human_steers` (`Person | Grant`, matching `is_human()`), `agent_steers` (`Agent`), `workflow_steers` (`Workflow | Event`), and `system_steers` (`DecisionHelper | AutoPick | App | Plugin | Nudge | Internal`), separates `own_words` custom answers from `against_recommended` choice overrides (`ask_overrides == own_words_overrides + against_recommended_overrides`), and `ToolOutcomeClass` partitions every call into `ok_calls + executed_faults + governance_blocks + cancelled_calls == total_calls` while tracking bounded `consecutive_fail_streak` and `A -> B -> A` `edit_oscillation_count`.
  Proof: `proof_atrace_002_steer_origin_partition_conserved`, `proof_atrace_002_ask_override_split_conserved`, `proof_atrace_002_tool_outcome_partition_conserved`, `proof_atrace_002_edit_oscillation_detects_aba_cycle`
- **ATRACE-003**: Durable `nessa-session-records` (`SCHEMA_VERSION = 7`) persists `ExecutionUpdate::PermissionAnswered` (`observed_at_ms` and decision `basis`) so `TraceRecorder` and turn folds exclude human review wait from active `tool_exec_ms`, persists built-in `tool_name`, `ToolOutcomeClass`, and secret-free 64-bit `target_fingerprint` without raw secret arguments, and retains terminal ACP `context_used`, `context_size`, and `cost` on `PromptUsage` / `SavedUsage`.
  Required scenarios: permission-wait-separated-from-tool-exec, tool-outcome-and-secret-free-fingerprint
- **ATRACE-004**: `PROJECT_RULES_PREAMBLE` instructs trailing `[nessa-rules: id@rev, ...]` citations when confirmed project rules shaped a turn; `extract_rule_citations` strips only syntactically valid trailing `[nessa-rules: ...]` lines without altering prose or Markdown brackets, deduplicates `(rule_id, rev)`, and drops unknown IDs or mismatched revisions not in the turn's admitted `(id, rev)` rule snapshot before recording verified uses (`turn | ask_owner | helper`) in `metadata.sqlite3` (`project_rule_uses`).
  Required scenarios: trailing-rule-citations-stripped-and-validated, unadmitted-or-stale-rule-revisions-dropped
- **ATRACE-005**: `metadata.sqlite3` schema v29 indexes origin-distinguished steers (`conversation_steers`), send idempotency keys (`steer_send_requests`), and verified rule citations (`project_rule_uses`) under Cedar authorization (`CedarScorecardPolicy`), `nessa-projection` projects turn/session traceability summaries and grouped tool sections, and pure `src/desktop/workspace/model/chat-activity.ts` formats 100%-conserved largest-remainder time breakdowns, genuine tool reliability separated from denials/thrash, origin-distinguished steers (`human`, `agent`, `workflow`, `system`), and deduplicated cited rules.
  Required scenarios: chat-details-scorecard-and-origin-steers
- **ATRACE-006**: The gateway scorecard service (`nessa-conversation`, `nessa-gateway-scorecard`) and `@nessa/client` / `scorecardGateway` adapter implement `#3385`'s `ScorecardSource` across `scorecard.getOverview`, `scorecard.listTools`, `scorecard.listMoreTools`, `scorecard.listRuns`, `scorecard.listMoreRuns`, `scorecard.listRules`, `scorecard.listSteers`, `scorecard.listMoreSteers`, `scorecard.sendSteers`, and `projects.markSteersEvaluated`, preserving human permission wait exclusion, `not_run` denials, `moved` cursor signalling, and idempotent steer sends while leaving `.tsx` and `.css` views untouched for `#3379`'s UI mounting change.
  Required scenarios: gateway-scorecard-overview-tools-rules-and-steers, scorecard-gateway-client-source

## Plan

- [x] `trace-core` Create zero-dependency `crates/nessa-trace-core` (`timeline.rs`, `tools.rs`, `steers.rs`, `rule_citations.rs`, and `#[cfg(kani)]` `timeline_proofs.rs` + `steers_proofs.rs`) registered in `scripts/architecture/crate-layers.json` as `{ "layer": "domain", "only": [] }`.
- [x] `sdk-records` Persist `PermissionAnswered`, built-in `tool_name`, `ToolOutcomeClass`, secret-free `target_fingerprint`, terminal `PromptUsage` context/cost, and `PROJECT_RULES_PREAMBLE` rule-citation instructions across the 7 SDK crates (`SCHEMA_VERSION = 7`).
- [x] `ui-model` Build pure zero-I/O `src/desktop/workspace/model/chat-activity.ts` and `checkReachable` / unit tests in `chat-activity.test.ts`.
- [x] `gateway-and-projection` Add `conversation_steers`, `steer_send_requests`, and `project_rule_uses` to `metadata.sqlite3` under `CedarScorecardPolicy`, expose `scorecard.*` and `projects.markSteersEvaluated`, project tool groups and timelines in `nessa-projection`, and implement `#3385`'s `ScorecardSource` in `src/desktop/workspace/adapters/gateway/scorecard-gateway.ts`.
- [ ] `drawer-and-eval` Mount `ScorecardRow` / `ScorecardFocus` in `.tsx` desktop views and add the desktop UI evaluation story (tracked on `#3379` alongside [chat-scorecard.md](../desktop/chat-scorecard.md)).

## Checks

| Rule | Scenario / Proof | Check |
| --- | --- | --- |
| ATRACE-001 | Kani proofs & conservation tests | `proof_atrace_001_timeline_conserved`, `proof_atrace_001_parallel_tool_dominates_waits`, `proof_atrace_001_session_sum_conserved`; `spec_atrace_001_timeline_conserved`, `spec_atrace_001_parallel_tool_dominates_waits`, `spec_atrace_001_out_of_order_and_zero_length_bounds` |
| ATRACE-002 | Kani proofs & steer/tool partition tests | `proof_atrace_002_steer_origin_partition_conserved`, `proof_atrace_002_ask_override_split_conserved`, `proof_atrace_002_tool_outcome_partition_conserved`, `proof_atrace_002_edit_oscillation_detects_aba_cycle`; `spec_atrace_002_steer_origin_partition_conserved`, `spec_atrace_002_ask_override_separates_own_words_from_against_recommended`, `spec_atrace_002_tool_outcomes_and_bounded_thrash_rings` |
| ATRACE-003 | permission-wait-separated-from-tool-exec, tool-outcome-and-secret-free-fingerprint | `spec_atrace_003_permission_wait_separated_from_tool_exec`, `spec_atrace_003_tool_outcome_and_secret_free_fingerprint`, plus SDK round-trip and `TraceRecorder` tests |
| ATRACE-004 | trailing-rule-citations-stripped-and-validated, unadmitted-or-stale-rule-revisions-dropped | `proof_atrace_004_admitted_filter_sound`; `spec_atrace_004_trailing_rule_citations_stripped_and_validated`, `spec_atrace_004_unadmitted_or_stale_rule_revisions_dropped`, plus `prompt_content` & store tests |
| ATRACE-005 | chat-details-scorecard-and-origin-steers | `spec_atrace_005_chat_details_scorecard_and_origin_steers`, Vitest `[ATRACE-005\|test\|...]` in `src/desktop/workspace/model/chat-activity.test.ts`, and `scorecard_store` / `nessa-projection` tests |
| ATRACE-006 | gateway-scorecard-overview-tools-rules-and-steers, scorecard-gateway-client-source | `spec_atrace_006_gateway_scorecard_overview_tools_rules_and_steers` in `crates/nessa-conversation/tests/conversation/scorecard.rs` and `[ATRACE-006\|test\|scorecard-gateway-client-source]` in `src/desktop/workspace/adapters/gateway/scorecard-gateway.test.ts` |
