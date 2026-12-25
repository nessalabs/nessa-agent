# Model switching: one durable selection, live change or handoff

Issue: #2268.

## User intent

Picking another model in a chat — within one provider or across providers — must
end in exactly one durable outcome that every retry of the same request returns:
either the live session changed model, or the chat runs on in a new session
given the earlier turns (one handoff line), or a typed reason it did neither.
Every message runs only on the selection it was written for.

## Decisions

- **One pure decision (`nessa-conversation-core`).** Whether a live model change
  applies, falls back to a same-agent handoff, settles not applied, or enters
  recovery is decided by one zero-dependency pure function
  `selection::next_step(Facts { cause, evidence, idle, history }) -> Step`,
  proved with Kani (`proof_model_010`..`proof_model_014`).
- **One durable resolver (`metadata.selection(id, R)`).** A selection request
  lives in `model_requests` (M) and/or `agent_switches` (S) in exactly four
  valid shapes: native M only, direct same-agent handoff (`origin='set_model_direct'`),
  native fallback pair (`M.state='handed_off'` + `S.origin='set_model_fallback'`
  with agreeing fields), or cross-agent handoff (`origin='switch_agent'`). Any
  other combination is damaged metadata (`ConversationError::Metadata`). Both
  `sessions.setModel` and `sessions.setAgent` consult the resolver
  after authorization and before any journal write.
- **Public `sessions.setAgent` stays cross-agent.** Asking `switchAgent`
  for the conversation's current agent is refused `invalid_request` (checked
  after the resolver so settled retries still replay). Same-agent handoffs exist
  only inside `sessions.setModel`.
- **Approval mode on a switch (`target_mode`).** Resolved via
  `SessionAgentSource::resolve_for` before any write (stepping down to
  `ask` when `prior_mode` is `ApprovalModeUnavailable`), persisted on the
  pending `agent_switches` row, used to plan every opening, and verified after
  `Agent::open` before `Agent::start_after`. Because the SDK writes the
  `Switch` record only during attach, a saved `Switch` proves `target_mode`
  without changing SDK session storage.
- **Typed refusal survives lost answers.** On switch opening failure,
  `note_switch_failure` persists `failure_code` before `owner.value` is
  published (or before a live slot is released on attachment failure). If
  `note_switch_failure` itself fails, `diagnostic_persisted = false` prevents
  both opening completion and `carry_switch` from settling bare `NotApplied`,
  leaving S `pending` for retry/recovery. On fallback preflight definitive
  refusal (S5a), `finish_model_change` atomically writes `state = 'not_applied'`
  and `terminal_failure_code` while preserving the original native
  `failure_cause` for audit.
- **Initiation lock vs. lock-free settlement.** Initiating a selection,
  T-fallback, native control, or `recover_model_change` requires
  `SelectionHeld<'_>` (borrowing the conversation's `mode_changes` lock), so no
  turn is admitted between a refused live change and its handoff. Settling an
  already-admitted switch (`settle_switch`, `settle_if_saved`, `finish_switch`)
  takes no lock so background opening completion never deadlocks a foreground
  caller holding the lock.
- **Wire contract & desktop intent.** `sessions.send` and
  `sessions.steer` carry optional `ifSelection: { agent, model }`;
  `sessions.setModel` carries optional `agent`; `sessions.setAgent`
  returns `SessionsSetAgentResult { requestId, applied, approvalMode? }`
  with `applied = true <=> approvalMode` present. Desktop outbox entries capture
  immutable `selection: { agent, modelId }` at enqueue and fix
  `attempt: { requestId, method }` at first RPC, keeping it across `unknown` and
  minting a new attempt after `refused` or `selection_changed`.
- **Decisions kept (D1–D5).** D1: a JSON-RPC error is not proof of no effect.
  D2: dispatch-take migration deferred. D3: a staged pick waits for the running
  turn. D4: separate 5 s `MODEL_CHANGE_TIMEOUT` and `STEP_DOWN_TIMEOUT` budgets.
  D5: schema version 18 -> 19 requires explicit user sign-off before W3.

## Requirements

### Formal decision proofs (`nessa-conversation-core`)

- **MODEL-010** [provable]: `next_step(facts) == Step::Handoff` if and only if
  `idle && history && ((evidence == RefusedBeforeEffect && cause in {LiveChangeUnsupported, ProviderDeclined}) || (evidence == PriorVerified && cause == ProviderAnswer))`.
  Proof: `proof_model_010`
- **MODEL-011** [provable]: `next_step(facts) == Step::Recover` if and only if
  `evidence == Unverified || (evidence == RefusedBeforeEffect && cause in {ProviderAnswer, Persistence, Interrupted})`.
  Proof: `proof_model_011`
- **MODEL-012** [provable]: `next_step(facts) == Step::Applied` if and only if
  `evidence == RequestedCommitted`.
  Proof: `proof_model_012`
- **MODEL-013** [provable]: For every input outside `Applied`, `Recover`, and
  `Handoff`, `next_step(facts)` equals the exact `Step::NotApplied(reason)`:
  `Reason::TurnRunning` when eligible and `!idle`, `Reason::NoHistory` when
  eligible and `idle && !history`, and `Reason::Cause(facts.cause)` otherwise;
  excluded causes (`Audit`, `UnstartedWork`, `InvalidConfiguration`,
  `OtherContext`, `ToolsUnsupported`, `Persistence`, `Interrupted`) never yield
  `Step::Handoff`.
  Proof: `proof_model_013`
- **MODEL-014** [provable]: `next_step` is a total, complete partition of
  `Facts` that returns without panic and matches the full decision table.
  Proof: `proof_model_014`

### State-machine models

- **MODEL-020** [model]: Across native model changes, atomic T-fallback to a same-agent switch, S13 recovery of a `pending + refused` row (including after transient preflight failure S5b), usage-limit invalidation, and settled retries: every handed-off model request has its paired switch row; one selection performs at most one usage-limit invalidation; resuming a `pending + refused` row never replays native control; retrying a settled request reads the resolver first and answers as settled; and no agent opens on a model its history contradicts.
  Model rules: gateway-model-change-settle#HandedOffHasItsSwitch, gateway-model-change-settle#OneInvalidationPerSelection, gateway-model-change-settle#RefusedObservationNeverReplaysControl, gateway-model-change-settle#RetryAnswersAsSettled, gateway-model-change-settle#NoWrongModelOpen, gateway-model-change-settle#AppliedIsAnsweredApplied, gateway-model-change-settle#SettledAgrees
- **MODEL-021** [model]: Across cross-agent switches, same-agent model handoffs (`set_model_direct`, `set_model_fallback`), approval-mode resolution and verification, held initiators, and lock-free settlement: a saved switch was always prepared under the row's `target_mode` and settles to that mode; same-agent switches occur only via `setModel` origins and never via `switch_agent`; settling a saved switch never waits on the initiator's selection lock; and no turn is admitted between a refused live change and its T-fallback.
  Model rules: gateway-conversation-account#SwitchModeIsTheRowsMode, gateway-conversation-account#SameAgentSwitchOnlyBySetModel, gateway-conversation-account#SettlementNeedsNoInitiator, gateway-conversation-account#NoAdmissionBetweenFailureAndHandoff

### Selection state machine (§2.1, S1–S20)

- **MODEL-030**: A live-capable model change inserts pending M (S1), applies on acknowledgement (S4), falls back atomically via T-fallback on eligible refusal when idle with history (S5), settles `not_applied` with `terminal_failure_code` preserving native `failure_cause` on definitive fallback preflight refusal (S5a), stays `pending + refused` on transient preflight error (S5b), settles `not_applied` with cause `turn_running` when busy (S6), settles `not_applied` on ineligible refusal (S7), and enters recovery on uncertain effect or crash (S8, S8a).
  Required scenarios: s1-native-pending, s4-native-applied, s5-native-fallback, s5a-fallback-preflight-refused, s5b-fallback-preflight-transient, s6-fallback-turn-running, s7-ineligible-refusal, s8-uncertain, s8a-restart-interrupted
- **MODEL-031**: A direct same-agent handoff when `between` refuses `LiveChangeUnsupported` inserts pending S with `origin='set_model_direct'` when idle with history (S2), refuses `model_change_not_applied` without writing when history is absent (S2a), refuses with the opening's error when live change is supported but opening fails (S2b), and refuses `turn_running` without writing when busy (S3).
  Required scenarios: s2-direct-handoff, s2a-direct-no-history, s2b-live-open-failed, s3-direct-turn-running
- **MODEL-032**: Recovery of a pending model request settles `applied` when committed history holds the acknowledged change (S9), verifies prior configuration and runs T-fallback for eligible `provider_answer` when idle with history (S10), settles `not_applied` when prior is verified but ineligible or busy (S11), refuses submissions with `model_change_uncertain` when neither is established (S12), and decides `pending + refused` purely from the stored row without replaying native control, retiring, or re-attaching (S13).
  Required scenarios: s9-recover-applied, s10-recover-prior-fallback, s11-recover-prior-not-applied, s12-recover-uncertain, s13-resume-refused-from-row
- **MODEL-033**: A pending handoff settles `applied` once history holds its Switch and invalidation commits (S14), settles `not_applied` keeping `failure_code` when no running opening can save it (S15), resumes the same operation on retry or restart (S16), replays the saved outcome for a settled request (S17), refuses `request_reused` on reused `R` with different target, initiator, surface, or method (S18), settles a prior pending request before evaluating a new `R2` (S19), and refuses approval-mode changes with `request_reused` while a switch is pending (S20).
  Required scenarios: s14-handoff-applied, s15-handoff-not-applied, s16-resume-pending, s17-replay-terminal, s18-request-conflict, s19-settle-before-new-request, s20-mode-change-conflict
- **MODEL-034**: Every view of a chat says the selected `agent` beside `model`, from the same saved selection, also when the chat has no open agent and its model is no longer offered (`runtime` is then absent). A window reads the chat's agent and model only from there, so it never takes the default agent or model for the chat's own.
  Required scenarios: passive-view-says-agent, window-reads-view-agent, panel-reads-view-agent

### Durable store, resolver, and diagnostic persistence (§2.3)

- **MODEL-040**: The single resolver `metadata.selection(id, R)` accepts only the four valid M/S combinations with agreeing fields (including `M.agent == S.prior_agent` after subsequent agent switches), reports `Metadata` for any damaged combination, enforces `failure_code` persistence before slot publication (leaving S `pending` when `note_switch_failure` fails so neither `carry_switch` nor opening completion commits bare `NotApplied`), replays identical typed refusals on lost answers, and fires exactly one usage-limit invalidation per selection.
  Required scenarios: resolver-four-shapes, resolver-damaged-metadata, failure-code-before-slot-publish, diagnostic-not-persisted-stays-pending, lost-answer-replays-failure-code, one-invalidation-per-selection, fallback-atomic-fault-injection, s5a-replays-terminal-code-after-reopen

### Approval mode on a switch (§2.4)

- **MODEL-050**: A switch resolves `target_mode` through `resolve_for` before any write (stepping down to `ask` when `prior_mode` is unavailable), persists `target_mode` on S, verifies `settings().approval_mode()` and `settings().model()` after `Agent::open` before `Agent::start_after`, and commits `target_mode` on settlement without re-resolving if catalog offerings change later.
  Required scenarios: full-to-ask-only-step-down, crash-after-attach-settles-target-mode, catalog-drops-target-before-save, catalog-drops-target-after-save, catalog-restores-prior-ignored, verify-mismatch-clean-close, verify-mismatch-cleanup-uncertain

### Initiation lock and lock-free settlement (§2.5)

- **MODEL-060**: Initiation (`select_model`, `begin_selection_handoff`, `carry_switch`, `recover_model_change`, `recover_scheduled_selection`) holds `SelectionHeld<'_>` without release-and-reacquire, while settlement (`settle_switch`, `settle_if_saved`, `finish_switch`) is lock-free so competing completion, dropped callers, and scheduled deliveries never deadlock or admit a turn between failure and handoff.
  Required scenarios: opening-fails-while-initiator-holds-guard, initiator-dropped-after-insert, competing-settlement-one-invalidation, scheduled-delivery-meets-pending-fallback, scheduled-delivery-meets-s13, no-submission-between-failure-and-handoff

### Wire contract (§2.6)

- **MODEL-070**: `sessions.send` and `sessions.steer` accept optional `ifSelection` and refuse `selection_changed` against the reloaded record (while replaying already-held submissions); `sessions.setModel` accepts optional `agent` and refuses `selection_changed` when stale; `sessions.setAgent` returns `SessionsSetAgentResult` enforcing `applied = true <=> approvalMode` present across schema, gateway, and client while leaving `SessionMutationResult` and its other users unchanged.
  Required scenarios: switch-agent-result-applied-and-not-applied, selection-changed-send-steer-set-model, schema-rejects-invalid-switch-result, client-decodes-switch-result-and-mutation-users

### Desktop intent, attempt identity, and retry (§2.7)

- **MODEL-080**: Desktop outbox entries capture immutable `selection: { agent, modelId }` at enqueue, fix `attempt: { requestId, method }` at first RPC from `selection.agent` vs. the chat's current `agent`, send `ifSelection` on every send and steer, preserve approval-mode guards, and handle busy waiting, queued pick-less messages, `turn_running` vs. terminal S6, `unknown` retry, `refused` retry, `selection_changed` retry, repick while waiting, late answers, removed entries, and session close. A bad personal refresh leaves the queue asleep. The chat dialog, Decisions and transcript Retry share answer flights. A lost send acknowledgement stays uncertain when the ask disappears. Queued answers retain their original ask through dispatch. A live selection waiter protects publication until it settles or expires. The client reports whether admission is uncertain. Direct, queued and retried answers use the same receipt or transcript retirement to check the original decision on the chat's owning gateway, even after a lost acknowledgement. A connection failure before submission permits Retry. A competing dialog refresh cannot replace the confirmation response. The displayed list is the newest-asked read that succeeded, and a failed read changes only the state of the newest read asked. Check both completion orders in the answer-delivery regression.
  Required scenarios: selection-matches-no-rpc, send-while-turn-runs-waits, queued-pickless-inherits-selection, turn-running-waits-s6-refuses, retry-unknown-reuses-attempt, retry-refused-mints-attempt, retry-selection-changed-retargets, repick-while-waiting, late-answer-dropped, waiting-entry-removed, session-closed-forgets, retry-invalid-snapshot-keeps-queue, chat-answer-flight, transcript-answer-flight, answer-admission-unknown, queued-ask-replaced, queued-ask-confirmation, selection-waiters, answer-delivery

## Verification

- **Kani proofs (`crates/nessa-conversation-core`)**: `proof_model_010`..`proof_model_014` in `crates/nessa-conversation-core/src/selection_proofs.rs` (W3).
- **TLA+ models & negative probes**:
  - `docs/state/tla/services/gateway/ModelChangeSettle.tla` (`gateway-model-change-settle`), probes in `scripts/state-docs/probes/gateway-host.mjs` and `scripts/state-docs/probes/model-change-settle.mjs`.
  - `docs/state/tla/services/gateway/ConversationAccount.tla` (`gateway-conversation-account`), probes in `scripts/state-docs/probes/conversation-account.mjs`.
- **Rust spec tests (`spec_model_<n>_<scenario>`)**: `crates/nessa-sdk`, `crates/nessa-conversation`, `crates/nessa-gateway` (W1–W3).
- **TypeScript / Playwright spec tests (`[MODEL-n|test|scenario]`)**: `packages/nessa-client`, `src/desktop/workspace`, `verification/eval/` (W4–W5).
