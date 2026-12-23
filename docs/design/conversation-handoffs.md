# Conversation handoffs: switching agents, starting fresh and forking

A person can carry a conversation on under another agent ("switch": Claude
to Codex, say, from the composer's model picker), or start a new
conversation from a copy of one's turns ("fork", from a session row's More
menu), or go on in a new session of the same agent when that agent refused
to reopen the saved one ("restart", the person's Start fresh,
[start-fresh](../../design/features/agents/start-fresh.md)). All three are one idea: **the conversation's agent runs on in a new native
session that has not seen the turns before it**. So all three are one record and
one mechanism:

- The SDK history records a *handoff* (`SessionChange::Handoff`,
  `sessions/handoffs.rs`): a switch names the provider identity before and
  after it; a restart names the identity it goes on under; a fork names the conversation it was copied from and the copied
  turns (`CarriedHistory`: input text with its agent origin when present, and
  the agent's final reply, kept within the text and turn bounds).
- The first turn after the latest handoff *takes* it
  (`InvocationRecord.handoff`). At dispatch that turn is given the turns
  before it, the fork's copy and then the conversation's own, as one JSON
  text block placed first in the prompt (`history_before`,
  `prompt_content.rs`). A later turn is the new session's own, so it is
  given nothing. A restart (Start fresh, or the one new session opened by
  itself) is never taken when a turn is saved: the first turn whose dispatch
  the provider owns after it takes it, and that take is saved as its own
  journal change (`SessionChange::HandoffTaken`, `handoffs::dispatch_take`,
  `SessionManager::record_take`), so a replay reads who took it instead of
  guessing. A turn refused before anything was sent leaves it for the next;
  a take lost to a crash before its save gives the next turn the history
  again.
- The view lists each handoff (`ConversationView.handoffs`,
  `ConversationHandoff::of`), and every transcript draws it as one line
  (`TranscriptDivider`): a switch after the turn it followed, a fork's copied
  turns first and its line after them. A side chat's fork is not listed: the
  view names its source as `sideOf` instead. Copied agent input retains its source
  label, including a report pill whose heading agrees with that source.

The SDK history is the one authority for whether a handoff happened. The
gateway's own record of a switch, its journal, only says what was asked and
follows the history.

## Switch

`conversation.switchAgent {conversationId, requestId, agent, model}` carries a
conversation across agents (`origin='switch_agent'`). A model of the same agent
is `conversation.setModel`'s, so asking `switchAgent` for the agent the
conversation already runs on is refused `invalid_request` (checked after the
single selection resolver `metadata.selection(id, R)` so settled retries still
replay). Same-agent handoffs exist only inside `conversation.setModel`
(`origin='set_model_direct'` when live change is unsupported, or
`origin='set_model_fallback'` via atomic T-fallback after an eligible live
refusal).

In an established personal chat the desktop captures the composer's
`selection: { agent, modelId }` on each outbox entry as the guard for send
or steer. The next message takes the staged pick. A follower that saw the
same pick inherits only the guard. A new pick or an explicit retry can
request a change. At the first RPC the window compares the target agent
with the current agent to choose `setModel` or `switchAgent`.
An applied receipt confirms that request. Before releasing the queue the
window requests a fresh subscription snapshot without a cursor and uses the
latest accepted transcript for the current agent and model. The original
message still carries its captured `expectedSelection`
([model-switching](../../design/features/agents/model-switching.md)).

```mermaid
sequenceDiagram
    participant W as Window
    participant G as Gateway (service/moving/handoffs.rs)
    participant J as agent_switches (metadata)
    participant L as Usage-limit schedule store
    participant A as Agent being left
    participant B as New agent (SDK)
    Note over W: picker stages selection; the committed agent determines the first RPC
    W->>G: conversation.switchAgent(agent, model, requestId)
    G->>G: authorize, take SelectionHeld (mode_changes lock)
    G->>J: metadata.selection(id, R): same request already? answer as it did
    G->>G: settle any prior pending selection (S19), refuse same agent / busy
    G->>G: resolve target_mode via resolve_for (stepping down to ask if needed)
    G->>J: begin: pending (origin, agents, prior identity, catalog target, prior/target mode)
    G->>G: record Requested
    G->>A: stop (suspend), release the exact prior slot
    A-->>G: release confirmed
    G->>G: record PriorStopped and authorize this opening
    G->>B: open on the requested agent with target_mode and HandoffIntent::Switch
    B->>B: verify the prior identity under the exclusive history lease
    B-->>G: prepared agent and history writer
    G->>G: retain both with the switch initiator before saving Issued
    alt opening succeeds
        G->>G: verify catalog identity and approval mode
        G->>J: save the bound target identity or verify the one already recorded
        G->>B: authorize attachment and save the handoff
    else opening fails after issuance
        G->>G: retain diagnostic and close the exact lease as Closed
        G->>G: retry missing release or evidence before retiring the slot
    end
    G->>G: lock-free settle: does committed history hold the handoff?
    G->>B: not yet: stop every agent of the requested provider, then ask again
    G->>L: if made, commit one causal invalidation (Agent, R)
    G->>J: finish: applied (agent + model + approval_mode = target_mode) or not applied (keeping failure_code)
    G-->>W: {requestId, applied, approvalMode?}
    opt switch applied
        W->>G: request a fresh conversation subscription
        G-->>W: send the current conversation view
        W->>W: accept the transcript before releasing the queued message
        W->>G: next message (with expectedSelection)
        G->>B: first admitted turn takes the handoff, given the earlier turns first
    end
```

A new handoff records the prior identity from committed history and the
catalog target before stopping the old agent. The SDK checks the prior
identity under the exclusive history lease before preparing the switch.
The opening checks the new catalog resolution against the admitted target,
then records the actual provider identity supplied by the execution environment
before authorizing attachment. A native fallback already has this bound
identity from its original request. A later opening must match it. Recovery
compares the saved switch with both bound identities, including provider,
model and context, without consulting the current catalog. The slot
owner confirms release. A pending journal entry alone proves neither that
release nor delivery of the audit records. The selection owner checks for a
saved handoff first. Otherwise it records `Requested`, suspends any retained
prior slot, and records `PriorStopped` only after confirmed release. Only
then does it authorize one opening for the exact pending request.
That opening (`opening_plan`) runs the requested agent under
`target_mode` with the same switch intent, verifies the prepared agent's
approval mode and provider identity before `authorize_attachment`, and settles lock-free
when that opening ends. On opening or attachment failure, `note_switch_failure`
tries to persist `failure_code` before slot publication or release so first
answers and retries replay the same typed refusal. If that write fails, the
switch stays pending. A failed opening keeps the request and diagnostic in
the slot so recovery can retry that write before releasing the slot.
A history that does not hold the switch then
is asked again only after every agent of the requested provider has stopped:
until then another attach could still save it, and a switch settled not made
but saved after would leave the history on one agent and the conversation on
another. The handoff's id is made from the request (`HandoffId::of`), so the
opening that carries it on records the same handoff the first one would have,
never a second.

An applied switch also follows the selection-invalidation and newer-turn
admission ordering in [usage-limit continuation](usage-limit-continuation.md#agent-switching-and-selection-invalidation).
Its pending request retains the original caller; an invalidation failure keeps
the switch pending and prevents admission of a newer turn until settlement.

## Fork

`conversation.fork {conversationId, requestId, sourceConversationId, title?, side?}`. The
source must be the caller's own: a fork copies everything it said, so the
same admission as acting on it, not only reading it. The target must be a
conversation this request creates; any other is `request_conflict`, never
reopened as if it were the fork. The new conversation is created by
the ordinary creation command, on the source's agent, model, approval preset
and environment placement, so a retry of one request answers as the first
did. Its seed, the fork intent with the copied turns, waits in memory
(`Inner.forks`) for the opening that creation runs, which records it first in
the new history. The seed is not saved: creation answers only after that
opening saved the fork, so a gateway that stops before then has answered
nothing, and the caller's retry of the same request seeds it again. The summary is the source's, as of the fork
(`ConversationSummary::after_forking`), so the list shows it at once, under
`title` when the request gave one. The title follows `conversation.rename`'s
rule, and one that breaks it is refused before anything is copied. A retry does
not rename the fork. A fork given a title is listed by it even when its source
has no summary, and a retry lists one that a stop left unlisted. A side chat's
summary has no preview, since the last words are the source's. `side` makes it a side chat of the source: the fork record
keeps that (`HandoffKind::Fork::side`), its agent is given the copied turns as
any fork's is, and its views and earlier pages leave them out
([side chat](../../design/features/desktop/side-chat.md), SIDECHAT-003).

```mermaid
sequenceDiagram
    participant W as Window
    participant G as Gateway
    participant S as Source history
    participant N as New conversation (SDK)
    W->>G: conversation.fork(sourceConversationId, conversationId)
    G->>G: admit, source is the caller's own, target new or this request's
    G->>S: carried_history() of the committed snapshot
    G->>G: seed Inner.forks[conversationId] = Fork{source, history}
    G->>N: create_command(source's agent, model, preset, placement)
    N->>N: prepare: history records the fork first
    G->>G: drop the seed, copy the source's summary
    G-->>W: {conversationId}
    W->>W: open it: copied turns, then the fork line
    W->>G: first message
    G->>N: first turn takes the fork, given the copied turns first
```

## Restart (Start fresh)

`conversation.startFresh {conversationId, requestId}`. Opening a used chat
asks the agent to resume its saved session. When the agent answers
`session/resume` with an error, or offers no resume, the SDK worker fails the
open with `AgentError::ContextNotRestored`. The session manager then opens
once more in the same opening without a restore, with a restart intent whose
actor is Nessa (`nessa` / `automatic_fresh`), and saves the restart record
with the new session id, so the waiting message goes on. Only if that open
fails too does the attachment fail with code `context_not_restored`. While it
has, a new message is refused with `context_not_restored` before it is
accepted, so no turn fails and the agent is not relaunched again behind the
person's back (restoration invariant 4).

Any JSON-RPC error answer during resume is the refusal, internal error
(-32603) included, since that is how agents answer a session they no longer
have.

Start fresh is admitted only from that failure, under the submission lock,
and is refused while an agent switch is pending. It leaves the restart intent
in memory (`records.restart`) before it stops the failed agent, so whichever
opening follows the stop, its own or a window's read, takes it; that
opening's prepare opens a fresh native session
of the same provider; attach saves `HandoffKind::Restart { identity }` with
the new session id in the same save. A repeat of the same request answers
`applied` from the saved restart record. Nothing is journaled in metadata: the agent
and model do not change. A gateway restart forgets the intent; a fresh opening
that fails leaves that failure on the chat, and the next message asks the
agent to resume once more.

| Row | State or ordering | What happens | Test |
| --- | --- | --- | --- |
| R1 | Agent refused the saved session | Attachment failed `context_not_restored`; a send is refused and opens nothing; no handoff | `a_refused_resume_waits_for_start_fresh_which_carries_the_turns_on`, `restore_failures_never_create_a_replacement_conversation` |
| R2 | Start fresh from that failure | Fresh native session of the same provider, one restart handoff in the same save, the next turn given the earlier turns | `a_refused_resume_waits_for_start_fresh_which_carries_the_turns_on`, `a_restart_opens_a_fresh_session_of_the_same_provider_and_carries_the_turns` |
| R3 | Start fresh repeated, from any other state, or with no turn or another provider | The same request answers `applied`; any other is `invalid_request`; the SDK refuses a restart with no turn (`InvalidInput`) or of another provider (`IdentityMismatch`) | `a_refused_resume_waits_for_start_fresh_which_carries_the_turns_on`, `a_restart_without_a_turn_or_for_another_provider_is_refused` |

## States and orderings

Each row has at least one test (gate 15).

### Switch (W)

| Row | State or ordering | What happens | Test |
| --- | --- | --- | --- |
| W1 | Idle conversation, another agent asked | Journal pending, old agent stopped, new agent opened, history holds the handoff, journal applied, row takes the agent and model | `spec_model_033_s14_handoff_applied` |
| W2 | Same agent asked, or a turn running, waiting, or owed after a restart | `invalid_request`, or `turn_running`; nothing journaled, the agent stays | `a_switch_is_refused_to_the_same_agent_and_while_a_turn_runs`, `a_switch_is_refused_while_a_restart_left_a_turn_owed` |
| W3 | Gateway stopped with a switch pending | A request that can open an agent resumes the same switch and settles it | `spec_model_033_s16_resume_pending` |
| W3a | An app message or named-file nudge reaches a pending switch after its opening ended | Use only the live slot. With no slot, refuse before asking a provider and leave recovery pending. | `app_messages_leave_a_stopped_switch_pending`, `named_file_nudges_leave_a_stopped_switch_pending` |
| W3b | A restored Switch matches the actor and request but either provider identity differs | Report an identity mismatch before opening, invalidating a limit or committing the selection and approval mode. Leave the request pending. | `restored_switch_requires_both_admitted_provider_identities` |
| W4 | The same request again, after it settled or while pending | Answers as it did (including `approvalMode` when applied, or `failure_code` when refused); a pending one is carried on first. Another selection request while one is pending settles the pending one first, re-reads, and evaluates from S1 (S19); cannot settle -> `model_change_uncertain` | `spec_model_033_s14_handoff_applied`, `spec_model_033_s19_settle_before_new_request` |
| W5 | The new agent's history does not hold the handoff (it failed to open, or stopped before saving) | Journal not applied (keeping persisted `failure_code`), the conversation stays on its agent, any agent of the requested provider is stopped, its next turn runs there given nothing; first answer and replay return the same typed refusal | `spec_model_033_s15_handoff_not_applied`, `spec_model_040_lost_answer_replays_failure_code` |

An approval-mode change begun while a switch is pending is refused
`request_conflict` (S20, `store.rs`). A new `setModel` or `switchAgent` while
another selection request is pending settles the pending request first and then
evaluates the new request (S19).

### Model selection state machine (S1–S20)

Each row maps to a `spec_model_*` check in `design/features/agents/model-switching.md`
(`MODEL-030`..`MODEL-033`), with the pure eligibility step proved by Kani
(`proof_model_010`..`proof_model_014` in `nessa-conversation-core`) and
interleavings checked by `ModelChangeSettle.tla` and `ConversationAccount.tla`.

| # | State | Event | Next | Durable write (one SQLite `Immediate` transaction each) | Check |
| --- | --- | --- | --- | --- | --- |
| S1 | none | `between` allows a live change; session attached | native pending | M insert `pending` | `spec_model_030_s1_native_pending` |
| S2 | none | `between` refuses `LiveChangeUnsupported`; history present; idle; `target_mode` resolved | handoff pending | S insert `pending`, `origin='set_model_direct'` | `spec_model_031_s2_direct_handoff` |
| S2a | none | as S2, history absent | refused, nothing written | none — typed `model_change_not_applied`; a retry re-evaluates | `spec_model_031_s2a_direct_no_history` |
| S2b | none | live change is supported but opening fails (any cause, with or without history) | refused, nothing written | none — the opening's own typed error | `spec_model_031_s2b_live_open_failed` |
| S3 | none | as S2, not idle | refused, nothing written | none — `turn_running` | `spec_model_031_s3_direct_turn_running` |
| S4 | native pending | requested configuration acknowledged | **Applied** | M `applied` + `conversations` (model, mode) | `spec_model_030_s4_native_applied` |
| S5 | native pending | refusal before effect, cause eligible, idle, history present, `target_mode` resolved | handoff pending | **T-fallback** (M `handed_off` + S `pending`, `origin='set_model_fallback'`) | `spec_model_030_s5_native_fallback` |
| S5a | M `pending` + `application='refused'` (from S5, S10, or S13) | fallback preflight definitive refusal (`ModelUnavailable`, `ApprovalModeUnavailable` even on Ask, `AgentUnsupported`, or history absent) | **NotApplied** | atomic `finish_model_change`: M `not_applied` + `terminal_failure_code`, preserving native `failure_cause` for audit | `spec_model_030_s5a_fallback_preflight_refused` |
| S5b | M `pending` + `application='refused'` (from S5, S10, or S13) | fallback preflight transient failure (metadata/storage/IO error) | stays `pending` + `refused` | none — retry/recovery re-enters S13 | `spec_model_030_s5b_fallback_preflight_transient` |
| S6 | native pending | as S5, not idle | **NotApplied** | M `not_applied` + cause `turn_running` (answers `model_change_not_applied`, distinct from unjournaled S3 `turn_running`) | `spec_model_030_s6_fallback_turn_running` |
| S7 | native pending | refusal, cause not eligible | **NotApplied** | M `not_applied` + cause | `spec_model_030_s7_ineligible_refusal` |
| S8 | native pending | effect uncertain | recovery pending | M `application='uncertain'` + cause | `spec_model_030_s8_uncertain` |
| S8a | native pending, no observation | process restart (crash after S1, before or during native call) | recovery pending | M `application='uncertain'`, cause `interrupted` | `spec_model_030_s8a_restart_interrupted` |
| S9 | recovery pending | committed history holds this request's acknowledged change | **Applied** | M `recovery='requested_committed'`, `applied` + `conversations` | `spec_model_032_s9_recover_applied` |
| S10 | recovery pending | prior configuration verified on fresh attachment; cause `provider_answer`; idle; history present; `target_mode` resolved | handoff pending | M `application='refused'`, `recovery='prior_verified'`, then T-fallback (preflight failures take S5a/S5b) | `spec_model_032_s10_recover_prior_fallback` |
| S11 | recovery pending | prior verified; cause not eligible, or not idle | **NotApplied** | M `not_applied` | `spec_model_032_s11_recover_prior_not_applied` |
| S12 | recovery pending | neither established | recovery pending | none — `model_change_uncertain`, submissions refused | `spec_model_032_s12_recover_uncertain` |
| S13 | M `pending` + `application='refused'` (crash after observation, before T-fallback or `not_applied`) | a request allowed to recover the selection | S5/S5a/S5b/S6/S7 or S10/S11 decided **from the row** | as that row; **no native control, no retire, no re-attach** | `spec_model_032_s13_resume_refused_from_row` |
| S14 | handoff pending | history holds this request’s Switch with both recorded identities and the invalidation has committed | **Applied** | S `applied` + `conversations` (agent, model, `approval_mode = target_mode`) | `spec_model_033_s14_handoff_applied` |
| S15 | handoff pending | nothing running can save it and history does not hold it | **NotApplied** | S `not_applied` (keeps `failure_code`) | `spec_model_033_s15_handoff_not_applied` |
| S16 | any pending | retry of `R` / restart then a request allowed to open a session | resumes the same operation | none new | `spec_model_033_s16_resume_pending` |
| S17 | terminal | retry of `R`, same method and target | saved outcome | none | `spec_model_033_s17_replay_terminal` |
| S18 | any | `R` reused with another target, initiator, surface, or method | `request_conflict` | none | `spec_model_033_s18_request_conflict` |
| S19 | another request pending | new request `R2` | settle pending first, re-read, evaluate `R2` from S1; cannot settle -> `model_change_uncertain` | — | `spec_model_033_s19_settle_before_new_request` |
| S20 | switch pending | approval-mode request | `request_conflict` | none | `spec_model_033_s20_mode_change_conflict` |

### Approval mode on a switch (M)

| Case | Outcome | Check |
| --- | --- | --- |
| Full chat -> Ask-only agent | `target_mode = ask`; metadata, view, and receipt say Ask together. The shield reports Ask without guessing why | `spec_model_050_full_to_ask_only_step_down` |
| Attached and Switch saved, crash before metadata settles | Next opening is planned from the row, passes verification, `settle_if_saved` commits `target_mode` (S14) | `spec_model_050_crash_after_attach_settles_target_mode` |
| Catalog stops offering `target_mode` between admission and recovery, Switch **not** saved | Opening's `resolve_for` fails `approval_mode_unavailable` before SDK is touched -> `failure_code` noted -> S15 NotApplied with that code; row is never re-resolved | `spec_model_050_catalog_drops_target_before_save` |
| Same, Switch **already** saved | `settle_if_saved` needs no opening: Applied with `target_mode`; later openings fail `approval_mode_unavailable` until the person changes access | `spec_model_050_catalog_drops_target_after_save` |
| Catalog starts offering `prior_mode` again after admission | Ignored; `target_mode` stands | `spec_model_050_catalog_restores_prior_ignored` |
| The writer commits Issued then panics before returning | The slot already owns the prepared agent, writer and switch initiator. LiveLease closes that exact lease. While Ended cannot be saved the request stays Pending. Retry saves the accounting before NotApplied without opening another target. | `issuance_panic_after_commit_keeps_the_original_owner` |
| The metadata file has the old draft v19 switch table without provider identities | Refuse to open it in place. Do not infer missing identities from the catalog. | `the_draft_v19_switch_without_identity_evidence_is_refused_in_place` |
| The environment adapts the catalog provider for a direct switch or a native fallback | Record the bound identity before attachment. Recovery checks the same identity. | `adapted_handoffs_bind_the_executable_target` |
| The prior identity differs before any Switch is saved | Leave the selection pending. The SDK refuses under the exclusive history lease before writing a switch or opening a provider. | `a_changed_prior_identity_prevents_a_new_handoff`, `a_switch_checks_its_prior_identity_before_preparation` |
| The provider context changes after admission but before opening | Refuse attachment before the provider starts. Keep the old selection and replay the refusal. | `changed_context_cannot_attach_a_pending_switch` |
| An issued target fails Opened, verification or Verified | The opening keeps the switch initiator for issuance and close. LiveLease records Ending (Closed) and Ended before NotApplied. No Switch or provider start. Retry returns the original diagnostic. | `spec_model_050_verify_mismatch_clean_close` |
| The lifetime seals before attachment authorization | The SDK refuses attachment. The opening closes the issued lease with the original actor before releasing its slot. | `attachment_authorization_refusal_ends_the_issued_lease` |
| Release goes unanswered after issuance | The same slot keeps the agent, lease and writer. Stop retries that owner and accounts for interrupted cleanup before settlement. | `spec_model_050_verify_mismatch_cleanup_uncertain` |
| Physical release succeeds but saving the evidence fails | The diagnostic survives independently. The same writer must flush the end records before the slot retires and NotApplied can commit. | `issued_cleanup_retries_the_evidence_writer` |
| Recording the opening diagnostic returns an error or panics after issuance | The failed slot keeps the cause through cleanup. Recovery saves that cause before releasing the slot. | `failed_opening_keeps_its_diagnostic_until_recorded` |

### Initiation lock and lock-free settlement (L)

| Case | Forces | Expects | Check |
| --- | --- | --- | --- |
| Opening fails while initiator holds guard (including completion paused right after slot publication) | Barrier in fixture agent's open and right after `owner.value` publication | `failure_code` is durable before `owner.value` is published; foreground waiter or completion settles NotApplied lock-free keeping `failure_code`; initiator returns same code; guard released; next send admitted | `spec_model_060_opening_fails_while_initiator_holds_guard` |
| Initiating caller disappears | Drop caller's future after S insert | Supervised task finishes; S terminal; retry of `R` reads saved outcome | `spec_model_060_initiator_dropped_after_insert` |
| Competing settlement | Completion's `settle_if_saved` and foreground `settle_switch` released together | One `finish`; both answer same state; one invalidation | `spec_model_060_competing_settlement_one_invalidation` |
| Scheduled submission meets pending fallback | S `set_model_fallback` pending, gateway restarted, scheduled row due | Permit taken, opening carries switch, S Applied before row eligibility is classified; one invalidation (`Agent`, `R`) | `spec_model_060_scheduled_delivery_meets_pending_fallback` |
| Scheduled submission meets `pending + refused` (S13) | Crash injected between `observe` and T-fallback | No native control; T-fallback then S14, or `not_applied`, by the row's cause | `spec_model_060_scheduled_delivery_meets_s13` |
| No submission between failure and handoff | Second caller blocked on `mode_changes` lock during fallback | Admitted only after S is terminal | `spec_model_060_no_submission_between_failure_and_handoff` |

### Recovery and admission ordering

| Ordering | Authority and decision | Regression |
| --- | --- | --- |
| Requested audit fails and SQLite also rejects the failure code | The slot registry still owns the prior agent. Recovery waits for that slot’s release before recording `PriorStopped` or preparing the target. A general opener cannot supply either proof. | `spec_model_060_retry_stops_retained_prior_before_audit`, `a_parked_chat_cannot_open_the_target_while_requested_audit_waits` |
| Only the Requested audit fails and NotApplied commits | The settled journal supplies both answers, including `details.selectionOutcome` and the saved diagnostic. | `spec_model_070_requested_audit_refusal_replays_the_same_details` |
| An organization edits the bound profile while a guarded turn aligns | The profile registry supplies one authorized profile snapshot. Admission checks the current owner and binding again, verifies the committed runtime against the guard, and records the revision that selected that runtime. The next turn reads the edited profile. | `spec_model_070_guarded_send_aligns_to_the_bound_profile_once` |
| A newer choice holds the selection lock when an admitted send or steer is retried | The SDK command coordinator checks access and binding and returns the settled receipt. Its read lease ends before a fresh command waits for selection. The socket reads the invocation from committed history without opening an agent. | `spec_model_070_socket_replays_admission_during_a_pending_selection` |
| The admitted execution or its settlement is beyond the first history read | Replay follows the same incarnation through the first observed head. A growing head does not extend the target. Display reads remain incremental. | `spec_model_070_socket_replays_admission_during_a_pending_selection`, `submission_replay_waits_for_settlement_through_the_first_head` |
| Progress stalls, the incarnation changes, history disappears after a prefix, freshness is unknown or the read bound expires | The lookup answers unavailable. A partial prefix proves neither absence nor the final disposition. | `incomplete_history_cannot_prove_absence` |
| A native acknowledgement (S9) or saved Switch (S14) lies beyond a cold prefix | Recovery reads through the first head before restoring the prior model or deciding S15. | `cold_history_recovers_the_saved_selection` |
| A saved approval change lies beyond the first page at recovery or before changing a parked conversation | Read the acknowledged configuration through the first observed head. Recover without replay, then advance the retained SDK configuration when the person asks for a different preset. | `cold_history_keeps_the_acknowledged_approval_mode` |
| A later selection or schedule outage precedes a terminal native retry | The native journal answers the original request. Only recovery retries reconciliation owed by the original transition. | `spec_model_040_applied_replay_ignores_the_new_selections_broken_schedule`, `a_failed_model_reconciliation_is_retried_when_nothing_is_pending` |

### Wire contract checks (C)

| Case | Check |
| --- | --- |
| Gateway: `switchAgent` applied carries `approvalMode`, not-applied carries none, for both first answer and replay | `spec_model_070_switch_agent_result_applied_and_not_applied` |
| Gateway: `selection_changed` for `send`, for `steer`, and for `setModel` with a stale `agent` | `spec_model_070_selection_changed_send_steer_set_model` |
| Schema fixture: rejects `{applied: true}` without `approvalMode` and `{applied: false, approvalMode}` | `spec_model_070_schema_rejects_invalid_switch_result` |
| Client (`conversation-api.test.ts`): rejects both invalid switch result pairs and decodes the other fifteen `ConversationMutationResult` users unchanged | `[MODEL-070\|test\|client-decodes-switch-result-and-mutation-users]` |

### Desktop intent, attempt identity, and retry (D)

| Case | Behaviour | Check |
| --- | --- | --- |
| Entry's `selection` equals the session's selection, nothing unknown | No selection RPC; sent with `expectedSelection` | `[MODEL-080\|test\|selection-matches-no-rpc]` |
| Send with a pick while a turn runs or waits | Held locally, shown waiting; asked when idle; later entries queue behind it in order, none is steered | `[MODEL-080\|test\|send-while-turn-runs-waits]` |
| Queued follower inherits B, then the change is refused or unknown | Keep the follower unsent with the same reason. A later deliberate pick, even of B again, has its own place in the queue. | `[MODEL-080\|test\|queued-pickless-inherits-selection]` |
| B applies, C becomes current, and the first submission succeeds or returns `selection_changed` | Leave the follower unsent with its B guard. Only an explicit “Send on B” can request B for that row after refreshing. | `[MODEL-080\|test\|queued-pickless-inherits-selection]` |
| `turn_running` from the gateway | Unjournaled S3 `turn_running`: not terminal; entry waits; `attempt` kept. Terminal S6 refusal on a durable M row answers `model_change_not_applied` (`refused`), so Retry mints a new `requestId` | `[MODEL-080\|test\|turn-running-waits-s6-refuses]` |
| Retry after `unknown` (timeout, lost connection, `model_change_uncertain`) | Same `requestId`, same method, same target (S16/S17) | `[MODEL-080\|test\|retry-unknown-reuses-attempt]` |
| Retry after `refused` | New attempt on the person's Retry: new `requestId`, method chosen again from the view | `[MODEL-080\|test\|retry-refused-mints-attempt]` |
| Existing team chat with a picked or bound profile | Resolve the outgoing selection alongside the binding through the profile picker. A lost binding reply reuses the binding request. No model control competes with the profile | `profile-commands.test.ts` |
| Queued A → B → A′, B receipt before or after its view | Refresh the subscription after the receipt. Compare the deliberate A′ pick with the latest accepted transcript. If B is current on another agent, switch back even when A′ is A. | `[MODEL-080\|test\|repick-while-waiting]` |
| Another window changes Auto to Ask before a switch that keeps Ask | The shield reports only the confirmed mode, without attributing the change or inferring support | `model-commands.test.ts` |
| Retry after `selection_changed` (from `send`, `steer`, or `setModel`) | Refresh the existing conversation subscription first. A failed refresh leaves the row unsent. Old receipt is not replayed; Retry starts a new attempt for the entry's own `selection` (new `requestId`, method chosen again; no RPC if current again), then sends with the same `expectedSelection` | `[MODEL-080\|test\|retry-selection-changed-retargets]` |
| Repick C while M (target B) waits | M keeps B; C stages for the next message | `[MODEL-080\|test\|repick-while-waiting]` |
| Retry reads an idle snapshot with a missing or inconsistent personal selection while a sibling waits | Reject the snapshot before publication. Keep the failed row, sibling and prior transcript unchanged. | `[MODEL-080\|test\|retry-invalid-snapshot-keeps-queue]` |
| Pick a different model before sending | Show a pending switch beside the composer with the current and staged models and their provider marks. A new pick replaces the preview. Picking the current model clears it. Send initiates the switch. | `[MODEL-033\|test\|s14-handoff-applied]` |
| A message initiates a staged switch or explicitly retries selection | Show the outgoing bubble immediately. While switching, show the target mark and “Switching to” above the bubble. The saved handoff supplies “Switched to” and the destination mark. A refusal leaves the bubble with its recovery controls. | `[MODEL-033\|test\|s14-handoff-applied]` |
| Preference refresh supersedes a pending selection read, then a snapshot lacks a usable selection | Reject both reads before publication or sibling dispatch. | `[MODEL-080\|test\|selection-waiters]` |
| Selection read rejects or expires, then a preference refresh receives a snapshot without a selection | The preference publishes. Only a live selection waiter requires a usable selection. | `[MODEL-080\|test\|selection-waiters]` |
| Two selection reads overlap and one expires, then an invalid snapshot arrives | The surviving waiter still prevents publication. | `[MODEL-080\|test\|selection-waiters]` |
| Startup deadline or lost acknowledgement, both reported as unavailable | The client’s definite refusal allows Retry with the same ask, ID and words. An uncertain submission stays unconfirmed. | `[MODEL-080\|test\|answer-admission-unknown]` |
| Gateway routing or connection fails, or the call expires before the submit callback runs | The adapter knows the answer did not go. Keep Retry available. Expiry after dispatch leaves admission uncertain. | `[MODEL-080\|test\|answer-admission-unknown]` |
| A local and remote chat have the same raw ID | Resolve the qualified chat through the window's gateway client lookup. Read decisions on the owning gateway with the raw ID. A missing remote cannot fall back to the local chat. | `[MODEL-080\|test\|answer-delivery]` |
| Lost acknowledgement precedes an accepted transcript | Release the send flight. While its unconfirmed row remains, retirement by the same chat and message starts one check of that ask and those words. A newer flight keeps its reservation. Discard and session removal end the correlation without a read. | `[MODEL-080\|test\|answer-delivery]` |
| Retry refreshes while the failed row is still held | Keep the flight through the read. An accepted snapshot containing the message starts decision confirmation and stops resubmission. A failed read leaves Retry available. | `[MODEL-080\|test\|answer-delivery]` |
| Direct answer, Retry or queued drain reaches the transcript before a lost acknowledgement | The outbox retirement for that chat and message starts one decision read, even if retention evicts the transcript. Ignore the late failure. | `[MODEL-080\|test\|answer-delivery]` |
| Receipt precedes transcript, or unrelated or rejected transcript precedes lost acknowledgement | A receipt triggers one read. A different chat, another message, a rejected revision, discard or session removal provides no delivery evidence. | `[MODEL-080\|test\|answer-delivery]` |
| The dialog refreshes while a late answer is being confirmed | The answer uses its own response in either completion order. Only the newest read updates the dialog. | `[MODEL-080\|test\|answer-delivery]` |
| Delivery confirmed, but original decision missing, automatic, replaced or for different words | Only the original ask with a manual decision matching the trimmed answer counts. Otherwise keep it unconfirmed. | `[MODEL-080\|test\|queued-ask-confirmation]` |
| The person answers in the chat dialog or Decisions while another answer waits | Both use the window’s answer flight, message identity, queue status and outcome. | `[MODEL-080\|test\|chat-answer-flight]` |
| Transcript Retry follows a refused owner answer while either Decisions view tries to send | The same answer provider reserves the chat before retrying the selected outbox ID and words. It keeps the reservation through queueing and the decision read. | `[MODEL-080\|test\|transcript-answer-flight]` |
| A model change has an unknown result before the answer goes to the source | The model attempt retains its request ID. The answer is still unsent, so the person can retry the same outbox row. | `[MODEL-080\|test\|answer-admission-unknown]` |
| The answer's acknowledgement is lost, then the ask disappears before the transcript catches up | Keep admission unconfirmed. The desktop has no retained prepared command to replay. Neither disappearance nor Retry proves refusal. A definite refusal before the ask changed still permits a local stale result. | `[MODEL-080\|test\|answer-admission-unknown]` |
| An owner ask changes before drain, during model selection or at gateway admission | Keep the original ask ID on the row and prepared send or steer, including retries. A stale answer ends unsent. A later ask stays open. | `[MODEL-080\|test\|queued-ask-replaced]` |
| A receipt or the transcript confirms the message | Read the original ask’s decision before counting it as answered. Missing, waiting or replaced records cannot confirm it. | `[MODEL-080\|test\|queued-ask-confirmation]` |
| Late answer for an attempt no longer on its entry | Matched by entry id + `requestId`, otherwise dropped | `[MODEL-080\|test\|late-answer-dropped]` |
| Waiting entry removed | Unasked: dropped, staged pick stays. Asked and unsettled: choice stays `unknown` with its attempt; next entry with same `selection` reuses it, another target lets gateway settle first (S19) | `[MODEL-080\|test\|waiting-entry-removed]` |
| Session closed / access ended | `forgetSession` drops entries; `stillHeld` retires an in-flight ask | `[MODEL-080\|test\|session-closed-forgets]` |

### Fork (F)

| Row | State or ordering | What happens | Test |
| --- | --- | --- | --- |
| F1 | A source of the caller's own, with turns | A new conversation on the source's agent and model, its history first a fork of the copied turns, listed under the source's title, or the one the request gave | `a_fork_starts_a_new_conversation_from_the_sources_turns`, `a_fork_is_listed_under_the_title_it_was_given`, `a_side_chat_names_its_source_and_shows_only_what_is_said_in_it`, `a_fork_starts_a_conversation_from_the_turns_it_copied` |
| F2 | The same request again, or one after a stop before the fork was saved | The creation command answers as it did; an opening of an empty history still records the fork; a retry while the first runs is answered as a running request, and the fork is saved once | `a_fork_left_unlisted_is_listed_by_a_retry_under_its_title`, `a_fork_is_saved_by_a_later_opening_while_nothing_came_before_it`, `a_fork_retried_while_the_first_runs_is_saved_once` |
| F3 | Source is the target, or not the caller's own; target a conversation another request created | `invalid_request`, the source's refusal, or `request_conflict`; nothing is created or copied | `a_fork_starts_a_new_conversation_from_the_sources_turns`, `a_fork_of_a_source_not_its_own_or_into_a_conversation_with_turns_is_refused` |

### History (H)

| Row | Rule | Test |
| --- | --- | --- |
| H1 | A handoff id is the request's own and bounded | `a_handoff_id_is_the_requests_own_and_bounded` |
| H2 | Carried turns keep the newest that fit, and count the rest as omitted | `carried_history_keeps_the_newest_turns_that_fit` |
| H3 | The turns before a turn are the fork's copy, then the conversation's own | `the_history_before_a_turn_is_the_forks_copy_then_its_own_turns` |
| H4 | A fork is first in a history and never of itself; a switch follows the identity the history holds | `a_fork_comes_first_and_never_from_itself`, `a_switch_leaves_the_identity_the_history_holds_after_its_last_turn` |
| H5 | Only the first turn after the latest handoff takes it | `only_the_first_turn_after_the_latest_handoff_takes_it` |
| H5b | A restart is taken by the first turn dispatched after it, once the provider owns the dispatch, saved as its own change; only a restart is taken at dispatch; older journals that took it at admission still replay | `a_restart_is_taken_by_the_first_turn_dispatched_after_it`, `only_a_restart_is_taken_at_dispatch`, `a_restart_taken_at_admission_still_replays`, `a_handoff_take_round_trips_through_the_semantic_stream`, `a_restart_is_taken_only_once_its_turn_is_dispatched`, `the_fold_records_a_take_and_a_failed_unit_takes_it_back` |
| H6 | A saved handoff out of place, or taken twice, is corrupt | `a_saved_handoff_out_of_place_or_taken_twice_is_corrupt`, `a_stored_handoff_its_rules_refuse_is_corrupt` |
| H7 | The fold records a handoff and a failed unit takes it back; a checkpoint keeps it | `the_fold_records_a_switch_and_a_failed_unit_takes_it_back`, `a_checkpoint_keeps_its_handoffs_and_the_turns_that_took_them` |
| H8 | A switch or fork carries an agent-authored input with its source conversation and execution through storage, model context and copied UI | `agent_origin_survives_provider_switch_and_a_fork_of_that_history`, handoff codec round trips, prompt frame and gateway projection tests; stress `delegate` forks the report conversation |
| H9 | Cleanup-only preparation before provider preparation leaves its pending switch available; cleanup afterward preserves the selected fresh context and original switch actor/time without changing durable identity, context or handoffs | `lease_record_preparation_preserves_a_pending_and_selected_switch` |

## Bounds

A history holds at most `HandoffRecord::MAX_PER_CONVERSATION` handoffs, and
another is refused; carried turns are at most `CarriedHistory::MAX_TURNS`,
each text bounded as a view's. A view lists at
most 256 handoffs (`MAX_VIEW_HANDOFFS`); the carried text counts toward the
largest prompt frame (`LARGEST_MESSAGE_SYNTAX_BYTES`).

## Not done here

- The browser panel's transcript does not draw handoffs yet; the desktop
  window does.
- Paired phones are not granted these methods (default deny in
  `owner_phone_policy`), as they are not granted `setModel`.

## Checked end to end

The stress check's `handoff` step (`pnpm test:e2e:stress`, knob `handoffs`)
switches a conversation to the other scripted agent from the picker, forks
it from the row's More menu, and talks to both: the first turn of each new
session is the one given the earlier turns. The eval story
`fresh-start-after-refused-resume.ts` (FRESH-003) restarts the gateway with
the mock refusing `session/resume` and goes on with Start fresh.

## Transcript access

A switch keeps the Nessa conversation ID. A fork gets its own ID and saves
the source ID and root ID with its copied history. Read and search pages
return `conversationId`, `rootConversationId` and, for forks,
`parentConversationId`. An original is its own root. A nested fork retains
these IDs even after an ancestor is deleted. An issue's `threadId` continues
to identify the assigned conversation. Forking does not move that assignment.

Inside a chat, the `nessa-agents` MCP tools `read_transcript`,
`search_transcript` and `read_attachment` use the calling chat. The client
API and the signed-in CLI and MCP catalog use explicit conversation IDs.
For example, replace the example ID and use a returned attachment digest.

```sh
nessa call conversation.readTranscript --params '{"conversationId":"00000000-0000-4000-8000-000000000001","includeTools":true}'
nessa call conversation.searchTranscript --params '{"conversationId":"00000000-0000-4000-8000-000000000001","query":"build"}'
nessa call conversation.readAttachment --params '{"conversationId":"00000000-0000-4000-8000-000000000001","attachmentId":"sha256:<digest>","offset":0}'
```

Read newest first. The default limit is 10 turns and the allowed range is
1–50. Pass `next` back as the exclusive `before` position until it is
absent. To exclude the active search call itself, set `before` to the active
turn’s zero-based `turn` value. A scan covers up to 256 positions, so even an empty search page can
have a continuation. Search ignores case and matches literal text in visible
messages and reported tool titles, inputs and details. A page budgets 30 KiB
for turns. Check `clipped` for shortened entries and `omittedTurns` for turns
left out of the fork copy.

Copied turns contain frozen text. Reading a fork never follows its parent
for later messages, tools or attachment bytes. Read an ancestor separately
with its own access check. Local turns can include projected tool activity
and retained upload IDs. These reads do not expose raw provider frames,
hidden reasoning or local file paths for opening attachments.

Use the returned `attachmentId` to read base64 chunks of up to 21 KiB,
passing `nextOffset` as `offset` until absent. Each request checks the
conversation's retained upload. Without an offset, the in-chat MCP tool
can return a supported image directly when it fits the relay.
