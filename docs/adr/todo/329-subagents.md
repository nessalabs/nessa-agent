# 329. Subagents use ordinary Agents with parent ownership

## Parent turn Stop implementation — 17 October 2026

The confirmed contract is recursive child Stop by default, with an explicit user
settings override. Stop targets exact executions; it does not end an ownership
lifetime, inherit approvals, delete conversations or turn cancellation into owed
work. Issue [#329](https://github.com/nessalabs/nessa-agent/issues/329), tracking
[#325](https://github.com/nessalabs/nessa-agent/issues/325), and extension seam
[#337](https://github.com/nessalabs/nessa-agent/issues/337) own those decisions.

The gateway now composes the existing SDK ownership coordinator and SQLite graph.
`create_thread` prepares an ordinary empty child through that coordinator without
a placeholder model turn. Report watches and sends do not create ownership edges.
Ordinary creation keeps Ask approval outside channels. Same-channel creation uses
the existing channel start owner's placement and current preset, including a
person's Ask override of the channel default. Agent callers cannot provide a
channel or approval override. Existing Cedar checks still decide source and each
target access; permission answers are not copied.

### Settings

The existing namespace `config.json` accepts one optional strict block:

```json
{ "subagents": { "stopChildrenOnParentStop": false } }
```

Omitted block/field means true. False stops the exact parent only. Null, wrong
types and unknown keys are refused at startup. This uses the existing settings
owner; there is no YAML parser, dynamic reload or permission override.

### Capacity owners and recovery

The existing conversation service bounds its live and opening conversation map.
Roots and children both pass that admission check. The SDK coordinator separately
bounds retained child lifetimes through its injected `LiveRoom`; production uses
`LiveCapacity` with the same configured limit. A new child must pass both bounds.
A retained child quota reservation does not reserve a conversation-map entry.
Cold roots and children follow the same ordinary admission rule and can return
`Capacity` when that map is full. This slice adds no cold-child priority or unified
persistent global resource reservation.

Quiescent recovery restores the SDK child reservations before installing runnable
history. Repeated recovery does not charge the same lifetime twice. Validated
physical release, including absence, frees that reservation despite audit debt;
uncertain cleanup retains it. Insufficient room refuses recovery and attempts to
return only reservations whose acquisition was acknowledged in that attempt.
Unacknowledged capacity effects remain uncertain; an extra release must not be
invented to compensate them. Refused history cannot authorize a quota release.
Available conversation-map space does not prove an earlier physical owner stopped.

### Admission, persistence and cancellation

Current-main request isolation keeps each creation/mutation lease scoped to one
principal and request. Orchestration reads the principal's existing immutable
mutation receipts through the storage owner, ordered by the Accepted record's
physical publication. This observational read creates no request or second
ledger. Child Stop acceptances use their own request leases; the complete root
digest is published last. A partial selection remains unconfirmed.

Gateway `owned_threads.rs` and `parent_stop.rs` serialize owned creation, agent
send, report submission and Stop selection at one application admission boundary.
The SDK graph remains the only ownership authority. Stop traverses descendants,
including idle intermediates, and captures each unsettled execution identity.
The SDK's atomic `unsettled_execution_ids` read includes dispatch handoff work.
No lifetime seal or new scheduler is involved. Later explicit person input can
run on the same open lifetime.

Child preparation uses the existing creation coordinator with a distinct
fingerprint derived from the ownership graph's retained preparation digest.
Ordinary creation still reopens existing conversations; child initialization
requires a new target under the same creation mutex and repository outcome.
An ordinary Ready receipt cannot stand in for child preparation. Cleanup binding
requires the matching original child receipt and metadata origin, including after
restart. A closed reservation with validated absence never acquired the session
and does not prevent that unrelated conversation from opening later.

Startup can also prove that the original child initializer was never authorized.
The command store observes creation receipts within the retained parent owner's
principal. Observation is discovery only: the gateway correlates the receipt's
actual actor, child session, spawn request and preparation fingerprint, then
reopens that exact original request and requires its current stage still be
Accepted. Its lease excludes a later Attempted publication until the SDK has
recorded the rejection. Missing child metadata alone is never an absence proof.
The graph's existing preparation-rejection absence, seal, first close owner,
audit and capacity authorities do the reconciliation; no factory/provider effect
or synthetic provider acknowledgement is introduced. Recovery of a failed
preparation does not change ordinary Stop or conversation Close policy.

| Original creation evidence | Recovery meaning and ordering | Enforcer |
| --- | --- | --- |
| Accepted before Attempted, no child metadata | Hold the original command lease; verify all bindings; seal the retained child, record preparation-rejection absence, release quota once and follow existing Draining/Ended and close audit | `accepted_child_without_metadata_releases_its_original_reservation_after_restart`; `verified_unstarted_preparation_releases_once_and_survives_retry_and_restart` |
| Attempted without metadata, including a stale Accepted observation | Original request load wins; retain uncertainty and quota without initializing or closing a target | `child_recovery_does_not_promote_uncertain_or_mismatched_creation_evidence` |
| Foreign principal, request, child target or preparation fingerprint | Refuse that observation as authority; do not infer an owner or absence | Same gateway matrix; `unstarted_recovery_refuses_foreign_identity_later_progress_and_bound_resources` |
| A live factory flight or later preparation milestone | No pre-initialization absence can be asserted; preserve the actual owner | `unstarted_recovery_refuses_an_actual_live_factory_flight`; later-progress refusal above |
| Audit/store rejection or lost acknowledgement after verified absence | Keep the first operation/cause/initiator and proof; physical absence may free quota independently of acknowledgement; retry without another release or factory effect | `unstarted_recovery_retries_original_absence_after_audit_or_store_failure` |
| An ancestor already owns a held close | Record this child's absence under that original operation; do not join or replace the held ancestor during startup | `unstarted_recovery_does_not_join_or_replace_an_ancestors_held_close` |
| Completed absence is restored again | Existing graph proof needs no new receipt observation; the never-acquired target can open as a distinct ordinary root | Gateway Accepted crash regression above |
| Refused restored history contains a formerly valid absence | Refuse reconciliation before any quota release or rewrite | `refused_restored_absence_cannot_release_a_previously_retained_reservation` |

```mermaid
sequenceDiagram
  participant Gateway as Gateway startup
  participant Commands as Original creation owner
  participant SDK as Ownership coordinator
  participant Graph as Existing graph/store/audit
  Gateway->>Commands: Observe parent principal's retained creations
  Commands-->>Gateway: Candidate original receipt
  Gateway->>Commands: Reopen exact request, retain exclusion
  Commands-->>Gateway: Current Accepted + exact binding
  Gateway->>SDK: Confirm unstarted original preparation
  SDK->>Graph: Seal child, retain first owner and absence
  SDK->>SDK: Release retained quota once
  SDK->>Graph: Draining/Ended and owned close audit
  SDK-->>Gateway: Confirmed or typed retained failure
  Gateway->>Commands: Release original request exclusion
  Note over Gateway,SDK: Attempted or mismatched evidence grants no absence
```

Existing mutation receipts persist each exact child Stop before the root complete
selection marker. The marker fingerprints that immutable selection. Retry and
startup recovery use those original targets even after settings change; an
incomplete publication refuses recapture. Each target is checked independently,
remaining targets are attempted after failures, and aggregate lookup does not
claim completion while a child receipt remains unresolved. Supervised admission
survives caller disconnect. A lost acknowledgement remains uncertain until the
original receipt/history confirms the effect. Physical release and audit facts
remain separate.

### Reports and suspension

After merged #982 released the report paths, report delivery was integrated with
the same admission boundary. The existing durable waiting row remains through
parent settlement. Stop first withdraws already queued report work belonging to
that report, without cancelling unrelated user submissions, then cancels parent
and descendants. Child cancellation cannot immediately enqueue a parent model
turn. A later person Submit admitted after the Stop marker releases delivery;
agent messages and earlier queued person submissions do not. Transcript identity
and the existing waiting row reconcile delivery/restart; there is no new ledger.

SDK continuation reads follow the exact saved original-to-successor relationship
for legitimate suspended work. A person's Stop stays final and is declined rather
than resumed if recovered as owed work. The coordinator's existing lifetime
cleanup still owns physical process teardown; ordinary Stop does not permanently
close those resources.

Lock order is application admission, then the per-conversation mode lock.
Automatic resume holds that same order through successor admission, so an owed
turn cannot gain a successor between Stop capture and its exact cancellation.

An unreadable descendant history refuses selection before any effect; it is not
a claimed partial success. Known targets whose access or provider effect fails
remain independent attempts after admission. An unknown-target durable partial
selection would require a further command-owner representation and is outside
this draft's completion claim.

Owed-work decline is an ordinary StopTarget effect, after the existing mutation
owner has durably recorded Accepted and Attempted. Selection reads it as work;
its exact root actor is retained. Automatic resumption waits for the admitted command owner instead of declining
work itself or admitting a successor.

Cold cleanup observes the existing environment/lease owner's exact confirmation.
It does not claim to end or rewrite that owner's lower lease history. `NotHeld`
remains unknown for physical release, because an earlier process may outlive an
environment connection.

The runtime draft has focused tests for default/override, descendants, stale ids,
caller loss, spawn fencing, queued reports, unrelated work, authorization,
partial target failures, lost acknowledgements and restart with changed settings.
Browser acceptance, exact-head review and current-main CI remain release gates;
a draft implementation is not evidence that those gates passed.

### Focused correction orderings — 18 October 2026

#### Report provenance and Stop receipt boundary

The report owner identifies a delivery by its durable row and validated original
request, then follows only the SDK's canonical saved successor relationship.
The SDK owns live, queued, owed and resumed execution facts; the mutation owner
owns whether an exact Stop withdrew/cancelled work or found it already final.
An acknowledged provider failure remains a failure after host decline: that
result alone cannot prove the report's delivery obligation was paid. Neither
report ID prefixes nor continuation notice text create provenance.

| Report state at Stop/delivery | Authoritative facts | Required report-owner behavior |
| --- | --- | --- |
| Queued original or later delivery | Durable row, validated request/actor, SDK queue | Capture exact ID and withdraw before root cancellation |
| Dequeue handoff or active | Same provenance, SDK unfinished IDs | Capture exact ID through handoff; cancel that identity |
| Canonical resumed successor, queued/active | Validated original plus the full admitted SDK successor chain | Carry provenance through the chain; preserve unrelated commands |
| Person Submit acknowledges any admitted delivery/successor, then that turn resumes again | Existing Submit receipt at any identity in that SDK-validated chain | Exclude the entire delivery from report-only cancellation, including later queued/active successors |
| Failed result still owed | SDK owed work, retained provider result | Capture and decline through mutation owner; preserve result and row |
| Declined report with retained failed result | Exact Stop receipt Withdrawn/Cancelled; provider result remains distinct | Retain obligation; do not treat failed result as paid delivery |
| Accepted/Attempted Stop before acknowledgement | Existing captured binding and unresolved receipt | Retain uncertainty and row; do not infer delivery from result |
| Command receipt evidence is unavailable | Existing command read refuses; provider result remains known | Retain and retry; never acknowledge delivery from missing Stop facts |
| Parent reports paused | Durable Stop marker, no later person admission | Do not settle or enqueue report work |
| Later person admitted | Existing person command ordering | Redeliver withdrawn report under that person turn's delivery ID |
| Ordinary person input has a resume-shaped ID | Exact later Dispatched person Submit receipt | Release the pause; execution-ID spelling supplies no origin or intervention authority |
| Genuine SDK successor has no person command | SDK admission alone, no matching later person Submit receipt | Keep reports paused |
| Genuine SDK successor is explicitly submitted by a person later | Exact later Dispatched person Submit receipt for that saved input | Release the pause; SDK origin does not veto a separate person intervention |
| A conflicting public Submit targets an existing report or successor | Attempted receipt, no successful person admission, saved report unchanged | Do not exempt that report chain from Stop; capture consumes the same exact successful person-admission decision as pause release |
| Admission acknowledgement is uncertain | Existing mutation owner retains uncertainty | Do not relabel Attempted as either successful person admission or definite refusal; exact retries reconcile through that owner |
| Restored origin names a missing, later, self or incompatible source | Existing SDK resumption owner validates the retained admission relationship | Reject contradictory snapshot evidence before restoration can classify owed work or dispatch it |
| Valid origin remains after later settlement or checkpoint | Earlier recorded resumable stop plus exact admitted request, caller, initiation and queued identity | Preserve the admission fact independently of current retry eligibility and later audit acknowledgement |
| Restarted pending row | Same durable row, transcript, canonical links and receipts | Reconcile original identities without replay or recapture |
| Completed report with no effective Stop | SDK final result and no withdrawal/cancellation receipt | Settle existing obligation without duplicate delivery |

Regressions exercise canonical successor capture through the real gateway Stop,
and an explicit delivery poll after owed-report decline. The latter must retain
the row before and after reopening and deliver only after later person input.
An explicit person command at any admitted execution excludes that delivery
and its canonical chain from report-only cancellation. The report owner keeps
the original and every SDK-validated successor together until the cancellation
consumer checks the existing Submit receipts; reducing the chain to its endpoint
before that check loses an intervening person command. Canonical identity stays
owned by the SDK, and the existing gateway mutation receipts alone establish
the person-command boundary. A controlled delivery poll also proves that
unavailable receipt evidence cannot call the SQLite report settlement port.

The SDK owns three distinct facts: exact locally unfinished executions, canonical
saved successor links, and work eligible for another resume. Stop consumes the
first and the shared historical owed-work decision; report following consumes
canonical links before asking whether another resume is owed and the existing
`Resumption::successor` value permits another attempt. Exhausted unfinished work
still waits for its own result; exhausted final failures report their result
without depending on a later host-decline wake-up. An exhausted retry
budget does not make a locally unfinished execution final. No new selection or
retry ledger is introduced: existing immutable Stop bindings remain the recovery
contract.

| Ordering | Required result | Regression |
| --- | --- | --- |
| Last permitted successor is running when its parent stops | Capture and stop that exact successor; keep lifetime open | `parent_stop_captures_the_last_permitted_running_successor` |
| Root settles after classification and a correlated report leaves its queue | Capture report in dequeue handoff or active phase; retain durable report, keep unrelated work | `parent_stop_captures_correlated_report_after_dequeue` |
| Correlated report fails and becomes owed after root classification but before capture | Capture and decline that exact report; preserve its durable delivery until later person input | `parent_stop_captures_correlated_report_owed_after_dequeue` |
| Later person input supersedes a failed successor without finishing | Shared historical and live owed decisions agree; report publishes final failure | SDK resumption conformance |
| Unrelated conversation history grows while commands stay fixed | Command observation finds physical admission only within each matched command stream through the existing record index; no global history aggregation or new index | `command_observation_work_excludes_unrelated_history_records`: one/eight history streams, fixed stream count, unchanged bytes/order, read-only observer and bounded SQLite VM work |
| Mutation observation encounters oversized SQLite fields | Persistence bounds reject before extraction or copy, including foreign principal rows | Session storage mutation observation bounds |
| Same ownership evidence is retried at a later clock reading | Same durable identity and first observation time survive | Ownership audit retry regression |

### Review orderings added during runtime validation

| Ordering | Owner and decision | Regression |
| --- | --- | --- |
| A failed original already has a canonical successor, then later person work arrives | SDK continuation follows the admitted successor; later work only suppresses a new retry | `a_saved_failed_turn_successor_is_still_followed_after_later_person_work` |
| A caller pre-creates a matching successor before its source, or while that source has no recorded owed stop | The SDK rejects the relationship for both observation and owed-work supersession. Exact ID/request equality cannot replace forward queued admission after a recorded owed stop | SDK canonical-admission conformance |
| A source is owed but its derived successor ID belongs to an unrelated saved input | Resumption returns `SubmissionConflict` before changing the source. Host decline can still end the source; the unrelated input is preserved | SDK canonical-admission conformance |
| Ordinary queued input exactly matches a continuation after a recorded owed stop | Only the SDK resumption owner's `resumed_from` fact, saved atomically with successor input admission, can establish the relationship. Caller fields do not create it; collision refuses before source effects | `an_exact_queued_caller_input_after_a_recorded_stop_is_not_a_resume` |
| Ordinary enqueue wins the scheduler after the source stop is saved but before resume admits input | Scheduler-held retry recovery refuses its missing owner fact rather than claiming Continued | `ordinary_enqueue_winning_after_resume_settlement_keeps_its_origin` |
| Ordinary person input uses a resume-shaped ID | Within SDK owed-work eligibility, its saved origin, not its spelling, distinguishes ordinary intervention from a retry; the gateway's separate person-command boundary is owned by exact Submit receipts | Ordinary-origin resumption conformance and person report-pause release conformance |
| Legitimate resume admission survives restart, audit failure or an identical input retry | Its saved source identity remains authoritative independently of the later TurnResumed audit; canonical validation still checks identity/request/order/stop and retry joins exact work | Real-resume restoration and ContinuedUnaudited conformance |
| A matching successor was admitted as immediate input | It cannot carry a queued resumption's work; the original stays owed | SDK canonical-admission conformance |
| Automatic resume races Stop capture | Both hold application admission before mode changes through successor admission | Parent Stop recovery plus existing resume conformance |
| Report polling races ordinary person submit | Person command retains the same supervised admission scope as report delivery | `queued_child_report_is_retained_across_stop_restart_and_only_person_work_releases_it` and actual browser continuation |
| Owned child is successfully deleted before parent Stop | Durable erasure proves its attachment was stopped; existing ownership drain ends that lifetime and returns capacity. Selection still traverses graph descendants before ignoring erased work | `deleting_an_owned_child_releases_ownership_and_does_not_block_parent_stop` |
| Descendant access is refused before capture | Existing Cedar admission runs before committed invocation history is read; the selection refuses before effects | Existing authorization fixtures and exact-head access-path review |
| Deleted ancestor has cold descendants after restart | Reuse saved lease cleanup or exact environment accounting; Confirmed can settle ownership, NotHeld/unavailable stay unconfirmed | `deleting_a_cold_owned_tree_reconciles_confirmed_leases_and_cannot_reparent_children` |
| A closed historical child is opened again | SDK publishes retained child identity; gateway refuses converting it into a fresh root | Same cold-tree regression |
| Runner failure leaves a queued report target owed | Report waits for exact continuation or explicit host Stop/decline instead of publishing premature cancellation | `a_thread_turn_reports_its_outcome_and_reply_back_to_the_sender` |
| Partial Stop lookup returns a child's unresolved receipt | Root access is checked before any aggregate receipt evidence is returned | Parent Stop partial-settlement regression with a foreign caller |
| An injected report's host suspends and resumes | Follow the host through the SDK's exact continuation before publishing the injected report outcome | `an_injected_report_waits_for_its_suspended_hosts_exact_successor` |
| Stop targets owed parent work and Attempted persistence fails | The mutation owner retains the owed turn until its effect is durably admitted; independent child targets still run | `stopping_owed_parent_work_cascades_only_after_command_attempt_is_durable` |
| A newer opening has a hold but no published lease | Retained pending/error slots stay unresolved; the cold path only observes a session with no current slot. Opening checks the existing lifetime seal before environment effects | `an_opening_owner_prevents_historical_cleanup_from_closing_its_lifetime` |
| One principal has admitted Stop selections in multiple organizations | Principal identity selects its control stream; each binding's target metadata supplies its organization to existing Cedar authorization | `accepted_parent_stops_recover_each_targets_organization_for_one_principal` |
| An exact creation retry follows child lifetime closure | SDK preparation progress and current lifetime state jointly authorize a Ready creation response; cached Ready does not reopen a sealed child | `owned_creation_retry_cannot_report_a_sealed_child_as_ready` |
| A queued report's Stop fails before its effect or confirmation | Same-parent report withdrawal is a root cancellation prerequisite. Leave the root Accepted for retry on failure; continue independent descendant attempts | `failed_queued_report_withdrawal_keeps_root_active_and_retries_before_root_stop` |
| Captured descendant queued work dispatches during active cancellation | Withdraw a still-queued identity or cancel that same identity after dispatch; preserve Open lifetimes and later explicit work. The override preserves descendant active and queued inputs | `parent_stop_cancels_owned_active_and_queued_turns_and_keeps_threads_reusable` |
| A person directly Stops an unfinished automatic report turn | The requested root binding owns its cancellation or withdrawal and resulting receipt. Exclude only that exact requested target/turn from prerequisite report bindings; other report work and owned descendant targets retain their existing selection | `explicit_report_turn_stop_owns_queued_withdrawal`; `explicit_report_turn_stop_owns_active_cancellation` |
| A saved selection includes its own root target/turn as a prerequisite | Reject the invalid selection with typed Conflict before any effects; retain its original bindings and digest rather than rewriting acknowledged authority | `parent_stop_rejects_a_saved_selection_that_repeats_its_root_turn` |
| Captured report remains held between dequeue and provider dispatch | Delegate exact-identity handoff waiting to the existing mutation target. Its bounded typed refusal releases service admission, leaves the original Accepted selection/report obligation, permits independent remaining targets and retries only that same selection after late preparation | `parent_stop_bounds_a_captured_reports_stalled_handoff_and_retries_its_selection`; existing partial-selection failure regressions |
| Upstream #1007 moves a turn from selected queue work into provider preparation, or tears its attachment down | Keep its existing moving-turn retry owner; check owed work in the same classification/effect loops so captured Stop withdraws an owed identity rather than resuming it | Upstream `a_stop_that_meets_a_turn_leaving_the_queue_stops_it`, `a_stop_whose_cancel_meets_the_agent_ending_is_answered_by_the_turns_end`, `parent_stop_during_its_queue_handoff_still_captures_the_owned_child`, and existing parent Stop active/queued/owed regressions |
| Seeded chaos interleaves owned parent creation with Stop, Close and restart | `parentStop` sends use the shared owned-child/grandchild scenario; normal Stop actions and final settlement stop captured identities, and all discovered descendants must reach rest | `chaos-plan.test.mjs` seeded-plan contract plus actual `conversation-chaos.mjs` run and deterministic parent-Stop browser/stress checks |
| Child preparation names an existing ordinary conversation, including one created concurrently | The existing creation owner refuses adoption before reopening or binding cleanup. Exact saved Ready retries remain valid; Attempted is not re-executed. Parent Stop/deletion cannot affect the unrelated target | `owned_preparation_cannot_adopt_an_existing_unowned_conversation` and creation-owner collision regression |
| Restart reads an original Attempted child creation | Keep that lifetime unconfirmed without binding cleanup or replaying initialization; continue starting the gateway and unrelated work | `startup_retains_attempted_child_creation_without_binding_or_replaying_it` |
| Child creation audit fails after metadata but before a slot is acquired | Transfer no cleanup owner; definite absence releases the reservation and capacity. Slot acquisition follows audit/admission checks | `child_creation_audit_failure_cannot_strand_unacquired_cleanup` |
| Restored nondeletion Closing drain finishes before cleanup adapters are rebound | Rejoin the original Closing owners after acknowledged resource rebinding, preserving the original cause, initiator and operation. Pending/failed cleanup retains ownership and quota; later recovery retries that same owner | `tests/conversation/owned_recovery.rs`: real SQLite nondeletion Closing, lost acknowledgement, repeated recovery and quota checks |
| Separate request histories are admitted or progressed in a different order | The storage observation orders by first Accepted publication, not stream creation or later progress; request exclusion remains independent | `mutation_enumeration_is_principal_scoped_read_only_and_keeps_latest_progress` |
| A capacity probe awaits view admission while the person deletes that exact target | The stress run's existing exact deleted-target set identifies the typed `conversation_deleted` refusal. End this probe round and close prior views; a later round must still measure capacity. Another target's deletion grants no exception; other refusals retain the existing capacity/restart rules | `stress-followers.test.mjs`: gated deletion, foreign/late markers, other refusal codes, later capacity probe and excess admission |



### Empty-child preparation integration seam

The coordinator gains `prepare_child(command, session)`: it uses the existing
reservation, factory, publication, capacity and cleanup authorities, acknowledges
`Ready`, and does not call `InitialSubmit` or invent a task receipt. The ordinary
`SpawnCommand.task` supplies the retained description/configuration fingerprint
for this operation. Preparation identity includes the fixed session and operation
kind; using the same request for spawn or another session conflicts. `Ready`
restores as acknowledged preparation; interrupted Reserved/Prepared/Attached
progress retains its existing unconfirmed recovery. This primitive selects no
gateway Stop or approval policy.

| Ordering | Decision | Regression |
| --- | --- | --- |
| Prepared-only child reaches Attached | Publish Ready; no initial turn | `preparation_attaches_the_named_child_without_submitting_a_turn` |
| Exact prepare retry or operation/session changes | Return original child, or typed conflict | Same regression |
| Caller leaves during factory preparation | Original supervisor owns completion | `preparation_survives_its_callers_disconnect_without_dispatching` |
| Parent lifetime closes after preparation | Existing lifetime drain retains child cleanup | `preparation_remains_owned_during_parent_close` |
| Another request names an active session | Refuse before factory handoff | `preparation_refuses_reusing_an_active_session_before_the_factory` |
| Restart after acknowledged Ready | Recover relationship/gate without dispatch | `preparation_readiness_round_trips_through_the_real_sqlite_owner` |
| Ordinary task bytes imitate the preparation description encoding | Operation preimages remain disjoint through an invalid-UTF-8 preparation tag; preserve existing ordinary task digests | `preparation_and_spawn_have_disjoint_bindings_for_crafted_utf8_tasks` |
| Ready audit rejects/is uncertain, or Ready write rejects/is uncertain | No initial turn; retain sealed cleanup ownership and original failure | `failed_ready_audit_or_store_keeps_cleanup_and_never_submits` |
| Parent closes while Ready audit waits | Recheck the graph after publication; no runnable preparation returned | `parent_close_during_ready_publication_keeps_the_child_nonrunnable` |
| Parent lifetime closes a prepared process | Existing process-group cleanup kills and reaps it | `parent_close_kills_the_prepared_child_process_group` |

### Ordering and regression acceptance

Each row requires actual public-primitives evidence before runtime acceptance;
portable provider fixtures and document checks cannot establish these guarantees.

| Case | Required decision/effect | Owning regression boundary |
| --- | --- | --- |
| Missing settings/block/field; explicit true | Capture recursive default | Runtime parser and gateway Stop |
| Explicit false | Stop exact parent; children and grandchildren continue | Runtime parser and gateway Stop |
| Null, wrong type, misspelled field | Refuse configuration, no silent default | Runtime parser |
| Owned child and grandchild; idle intermediate | Capture and cancel running/queued descendants | Gateway + real coordinator |
| Unrelated thread or report/send-only target | Exclude from cascade | Ownership + thread tools |
| Already final/stale parent id | No new cascade; never substitute current execution | Stop command receipts |
| Child finishes during capture | Retain final outcome; no successor cancellation | Stop + execution history |
| Spawn reserves before Stop | Reconcile returned child before stop completion | Coordinator/factory barriers |
| Stop fences before spawn reservation | Refuse spawn from stopped execution before dispatch | Coordinator admission |
| Factory/initial submit acknowledgement lost | Retain original child and uncertainty; no duplicate dispatch | Ownership recovery + creation receipts |
| Queued child starts while Stop captures it | Cancel that same id or withdraw before dispatch | Scheduling + exact Stop |
| Caller disconnects after admission | Supervised operation continues; retry reads same selection | Command admission barriers |
| Target acknowledgement lost; identical retry | Reconcile exact receipts, preserve actor and cause | Mutation persistence |
| Restart with unfinished cascade | Resume captured obligations; do not recapture newer work | Actual SQLite restart |
| Settings changed before retry/restart | Use admitted setting and selection | Actual configuration + restart |
| One child fails or refuses authorization | Other admitted targets attempted; partial outcome visible | Cedar + Stop supervisor |
| Parent/child access revoked during admission | Existing access checks remain authoritative | Current Cedar integration |
| Child settles before/after parent cancellation | Durable report retained; no report-driven parent restart | Report owner + Stop barriers |
| Report queued before Stop, or delivery waits on submission admission | Identify and withdraw/suppress only correlated report work; no stopped-parent wake and no unrelated user-turn cancellation | Report owner + submission/Stop barriers |
| Report delivery loses acknowledgement then restarts | One retained/delivered report; no stopped-parent wake | Report owner persistence |
| Legitimate suspension has a resumed successor | Report follows saved successor; Stop cancellation stays final | Resumption + reports |
| Later explicit user turn | Same conversation can run; old Stop cannot target it | Public submit/Stop APIs |
| Cleanup pending/fails; audit unavailable | Preserve separate physical/audit evidence, retain recovery ownership | Real provider and audit adapters |

Runtime completion also requires supported Rust/Clippy/doc checks, current-main CI,
exact-head independent review, and the scripted Chromium/WebKit gateway run.
No live settings, security policy, credential or provider approval changes are
needed to develop or verify this integration.

## Purpose

The sections below retain the broader proposed design. The implementation contract
above governs this Stop slice; proposed policy and capacity integration below are
not runtime completion claims.

A conversation can delegate work to other agents. Each child uses the ordinary SDK
`Agent`, has its own conversation and history, and records which parent created
it. Parent ownership adds approval-policy inheritance, child discovery, result
delivery and recursive closure.

The desktop groups these children under their parent through one subagents
vertical. Experiments can consume that vertical without owning a second agent
runtime or transcript renderer.

- **Date:** 2026-09-30
- **Runtime direction recorded:** 2026-10-05
- **Status:** proposed implementation design. The parent-ownership, recursive
  closure and default approval-inheritance decisions below were specified by the
  product owner. Implementation recommendations remain proposed until their
  slices land.
- **Tracking:** #329; existing desktop slices #330–#332; experiment adapter #337.

## Decisions

1. **A subagent is an ordinary Agent with a parent relationship.** It uses the
   existing provider, scheduling, permission, storage and cleanup contracts. The
   relationship belongs to a running conversation, not to a reusable agent
   definition, display name or selected workspace pane.
2. **Closing a parent closes its descendants.** The owning coordinator fences
   child creation, requests recursive cleanup and joins completion. Children may
   work concurrently and across parent turns while the parent remains open.
   There is no detach operation that lets children outlive their parent.
3. **Children inherit the parent's effective approval policy by default.**
   Creation asks the existing configuration owner for that policy. Child approval
   answers and audit use the ordinary Agent permission machinery.
4. **Presentation and execution are separate.** A child is a real conversation
   even when the workspace groups it beneath its parent instead of listing it
   as an independent root. Its transcript uses the ordinary conversation view.
5. **Each behavior has one owner.** Agent schedules an individual conversation;
   the ownership coordinator coordinates relationships and tree cleanup. The
   gateway authenticates and authorizes access. The desktop consumes projections
   and submits commands.

## Current foundation

The implemented [Agent guide](../../../crates/nessa-sdk/docs/agent_execution/agent.md)
and [permission guide](../../../crates/nessa-sdk/docs/agent_execution/permissions.md)
describe the current single-conversation contract. Agent clones share one
scheduler and provider context. The session manager retains an exclusive storage
lease. Confirmed physical cleanup and acknowledged audit delivery are separate
facts. Durable creation receipts, queued submissions, steering and permission
answers already exist.

The gateway's `ConversationService` resolves one shared Agent for each authorized
conversation. Metadata owns the principal, organization, provider selection,
model and approval mode. Approval-mode changes are serialized with turn
admission. `conversation_session` is the one mapping from product
`ConversationId` to SDK `SessionId`.

The desktop widget host, id encoder and transcript views exist. The read-only
subagents vertical exists as a sample panel. Live parent-child integration is
not implemented. The earlier
prototype (`exp-prototype` at `5bfaa225`) is a visual reference; implementation
follows the owning modules on current `main`.

The ownership contracts below are proposed. Existing single-Agent durability
alone does not implement them.

## Ownership and module boundaries

```text
authenticated client / Nessa tool adapter
                    |
                    v
gateway conversation use cases -- access, owner metadata, product mapping
                    |
                    v
SDK ownership coordinator -- child creation, relationships, tree close, recovery
                    |
             +------+------+
             v             v
       parent Agent    child Agent -- its own scheduler, session and provider
                           |
                           v
                  ordinary session records

desktop SubagentSource <-- gateway relationship/read projection
desktop transcript    <-- ordinary ConversationView for the selected child
```

Arrows are commands or reads. The coordinator composes ordinary Agents; it does
not execute another model loop or schedule their individual turns.

| Owner | Responsibility | Proposed location |
| --- | --- | --- |
| SDK domain | Parent binding, lifetime identity, legal relationship/close transitions and bounded tree rules | `crates/nessa-agent-domain/src/agent_execution/subagents/` |
| SDK application | Spawn supervision, ownership persistence, admission ordering, recursive close and recovery through ports | `crates/nessa-agent-engine/src/agent_execution/subagents/` |
| SDK infrastructure | Ownership records and leases using the shared SQLite runtime | Feature child under `crates/nessa-session-store/src/` |
| Agent lifecycle | Individual invocation, controls and provider cleanup; common stop transition used by tree closure | Existing `application/agent_execution/agents/` |
| Gateway conversation | Current access, metadata, configuration selection and product mapping of SDK relationships | Existing `crates/nessa-conversation/src/` layers |
| Product protocol/client | Current typed command/read shapes and generated vocabulary | `protocol/product/v1.json`, `nessa-protocol`, `packages/nessa-client` |
| Nessa tool adapter | Model-facing delegation over authenticated gateway operations | Feature module under `crates/nessa-mcp/src/` |
| Desktop | Joined source, selection, panel and parent-header accessory | `src/desktop/subagents/` |

Add module maps with implementation and mirror feature vocabulary in tests. Domain
code performs no clock, process or storage effects. Infrastructure owns codecs.
Composition injects storage, clocks, factories and audit ports using the existing
[typed dependency injection](../../design/dependency-injection.md) pattern.

### Coordinator integration with Agent

The existing Agent lifecycle remains the authority for individual work admission.
Today `Agent::close` cleans up a provider attachment and allows later invocation;
automatic stop can also recover queued work. Ownership lifetime closure therefore
needs a typed disposition at that authority, not an unconditional hook on every
attachment stop. The proposed dispositions are `AttachmentOnly` and
`EndOwnedLifetime`, selected before effects and retained with the stop operation.

`AttachmentOnly` covers ordinary recoverable provider cleanup: it fences that
attachment through the existing controller, preserves the ownership lifetime and
children, and permits the existing confirmed cleanup/recovery path. Explicit
owned-parent close, actual terminal lifetime failure, final owning-handle disposal,
delete and gateway retirement select `EndOwnedLifetime`. That selection seals
spawning and descendant work and supplies the tree drain through the same
lifecycle authority. A concurrent lifetime-ending close upgrades lifetime
admission to sealed even if attachment cleanup began as recoverable; it does not
replace the attachment's earlier physical cause or lose already-observed results.

Gateway approval-mode recovery currently explicitly closes and replaces its Agent.
For the first implementation it selects `EndOwnedLifetime` and drains that tree
before replacement. The reopened root uses the last committed policy and a new
ownership lifetime; preserving children across this explicit retirement is outside
this first design. A successful idle mode change that needs no retirement does
not end the lifetime and follows the snapshot-inheritance recommendation below.

For an Agent carrying ownership, `maybe_reopen`, immediate invocation, queued
admission and attachment authorization consult this typed lifetime disposition.
After `EndOwnedLifetime`, an existing clone cannot admit work against the sealed
identity just because physical cleanup finished. A root may acquire a new lifetime
through an explicit host-authorized reopen at the ownership coordinator; a closed
child cannot renew its sealed relationship. Bare Agents without owned relationships
keep their current close/reopen behavior. Register this participation once during
construction so SDK and gateway paths share the decision instead of relying on
caller discipline.

The tree domain owns attached relationships and creation reservations. It does
not keep another independently writable copy of the parent's execution state.
Reservation and parent closure share one admission ordering. A closing ancestor
excludes new work anywhere below it; child command admission consults that owner
and acquires the ordinary child work permit in the same short ordered decision.
There is no check-then-enqueue gap. The implementing SDK slice establishes one
tree-admission scope for these decisions: acquire it before an individual
lifecycle permit and release it before awaiting effects or acquiring a semantic
writer lease. No individual lifecycle lock waits for tree admission. Gateway mode
admission precedes tree admission when selecting policy. Child commands and
ancestor close use that same scope, including restored Agents and existing
clones; a gateway-only precheck cannot enforce this contract.

Avoid strong reference cycles: the participant must not retain its parent in a
way that prevents the parent's lifetime from ending. Use the existing lifecycle
owner and non-owning upward notifications. The coordinator retains child cleanup
owners until settlement, independently of UI subscribers or waiting callers.

### Authoritative data and integration seams

These are the contracts the implementation must expose, not a second scheduler.
Type names other than `AgentLifetimeId` and the stop variants remain choices for
their owning slice. Publish one SDK contract and map it at the gateway boundary.

| Fact or seam | Authority and required content |
| --- | --- |
| Ownership binding | SDK immutable child/parent lifetime and session identities, spawn request binding, typed verified origin and selected configuration/provenance; the ownership store alone writes this graph. |
| Lifetime admission | SDK tree transition owner supplies the ancestor fence; `SessionLifecycle` issues individual work permits and owns the typed stop selection. Construction registers participation before attachment authorization. |
| Spawn progress | Ownership operation retains reservation and references to ordinary creation/attachment/submission receipts. Those receipt owners remain authoritative for their milestones; no copied provider readiness or queue state. |
| Child factory port | SDK application consumes a prepare-only factory returning an ordinary Agent or the ordinary initialization failure with retained cleanup ownership. Gateway composition supplies provider/configuration, metadata and session mapping; attachment is authorized only after ownership acknowledgement. |
| Ownership storage port | SDK application requests acknowledged binding, progress, close intent and settlement writes under a bounded writer lease, plus bounded reads. SQLite implements it on the shared record runtime; custom adapters face the same restoration validation. |
| Close outcome | Existing individual cleanup reports retain attachment cause, physical release and audit outcome. The tree owner adds lifetime cause/initiator, target obligations and aggregate settlement without relabelling those reports. |
| Product identity/configuration | Gateway metadata and `conversation_session` own access, recorded provider/model/approval selection and `ConversationId` to `SessionId` mapping. Root/child lifetime identity comes from the SDK publication. |
| Result/read projection | Ordinary child history owns task outcome; relationship reads reference it. Foreground tool response and optional asynchronous report retain their distinct delivery owners. Desktop ids and activity are projections. |

A restored child requires the matching parent lifetime and its own admitted
configuration binding before its lifecycle grants a permit. A factory result and
every later effect carry their original session/lifetime/operation/attempt correlation. A result
cannot supply missing authority needed to validate itself.

## Identities and durable relationships

A child receives a fresh `ConversationId` and corresponding SDK `SessionId`. Its
provider context, execution ids, queue, reviews and history belong to that child.
Construction uses the ordinary factory for a new session. Sharing the parent's
Agent inner state or session id would merge scheduling and permission authority.

The immutable binding records:

- Child SDK session and child lifetime identity.
- Parent SDK session and owning lifetime identity.
- Originating parent execution and tool identity when created by a tool.
- Stable spawn request identity and immutable request binding.
- Effective child configuration and inherited-policy provenance at admission.

Reuse existing identity types where their meaning matches. `AgentLifetimeId` is
the proposed additional identity for distinct openings of one saved conversation.
Mint it when ownership begins; retain it across recovery of that lifetime. A
completed close seals it. Reopening the same conversation starts a new lifetime
and does not adopt the old lifetime's children. Provider attachment generations
and turn ids are separate identities.

Roots also have a lifetime record so restoration can prove that a child's named
parent lifetime exists. The SDK ownership store owns the relationship. Product
metadata and desktop sources consume its publication, rather than writing another
parent graph. Lookup indexes are derived atomically from these bindings.

Reparenting is outside this design. Nested spawning attaches a fresh child to the
actual invoking child. Restoration validates matching owner lifetimes, unique
request bindings, tree bounds, absence of self-parenting and absence of cycles.
Invalid ownership refuses dispatch without rewriting retained history. Names,
avatars and tags are attributes, not cleanup or execution identities.

### Ownership state machine

The proposed lifetime states are `Open`, `Closing` and `Closed`. Physical cleanup
and evidence delivery are retained per target alongside that state; a single
boolean cannot represent both. The tree transition owner enforces this table,
while ordinary Agent controllers continue to enforce their own execution states.

| State | Event | Next state and effect |
| --- | --- | --- |
| Open | Admitted spawn | Open; retain one reservation under its stable request binding |
| Open | Close from caller, terminal lifetime failure or final owner disposal | Closing; seal admission and retain the first cause before asynchronous effects |
| Closing | Constructor returns a child | Closing; attach it to the drain, without dispatch permission |
| Open | Constructor returns a child whose own lifetime is already closing or closed | Parent stays Open; do not dispatch, and do not report that refusal as the parent closing. The child's own close owns cleanup |
| Closing | A target reports cleanup/evidence | Closing; apply only correlated results and retain unresolved obligations |
| Closing | All parent/descendant resources released and required evidence acknowledged | Closed; publish the aggregate receipt |
| Closing | Waiter leaves, deadline passes, or one target fails | Closing; retain supervision and return an incomplete result when observed |
| Closing or Closed | Another close | Join/read the original operation; preserve its cause and prior evidence |
| Closed | Request to reopen the saved conversation | No transition on this lifetime; create a new root lifetime through ordinary host admission |

Spawn progress retains the reservation, prepared child, tree attachment and
initial-submission reference. These are relationship facts, not another provider
attachment state machine. Existing creation/attachment/submission receipts supply
their authoritative progress. Uncertain startup retains its reservation and
cleanup ownership. An initial rejected publication never starts the factory and
returns its unused live slot; the retained binding still identifies the original
attempt. A later Prepared, Attached or TaskAdmitted publication failure retains
actual cleanup ownership and any provider-acknowledged task receipt; capacity
remains held until actual physical Released evidence. A rejected startup with no
cleanup owner records `Ended` and returns its unused slot, while the admitted
child lifetime is sealed `Closing` under row 38. Neither `Ended` nor a returned
slot proves absence or `Closed`; actual rejection absence and Completion settle
through the [owned-settlement table](#owned-settlement-and-supervision-625-646-649). Uncertain initial publication retains its slot.

## Statechart design contract

Apply the [statechart authoring guide](../../state/authoring.md) to four linked
owners: an Agent ownership lifetime, a spawn operation, approval selection and a
child-result delivery. The relationship graph connects instances. It does not
make every child a nested state of its parent's execution machine.

These charts are proposed specifications. The existing Agent still owns each
conversation's execution/attachment states; the ownership coordinator consumes
those facts and their correlated outcomes. Transition tables below are the
regression source, and the diagrams summarize their composition.

### Ownership lifetime and concurrent cleanup

`Open` can contain different parent activities without repeating closure rules.
One enclosing close transition seals admission regardless of activity. Children
have their own linked Agent charts and can remain working while the parent is
idle. Starting/attachment detail stays in the existing Agent owner rather than
being copied into the tree domain.

```mermaid
stateDiagram-v2
    [*] --> Open
    state Open {
        [*] --> ParentIdle
        ParentIdle --> ParentBusy: parent input admitted
        ParentBusy --> ParentIdle: parent execution settled
    }
    Open --> Closing: close or admitted spawn failure / seal tree admission and retain first cause
    state Closing {
        state ParentCleanup {
            [*] --> ParentPending
            ParentPending --> ParentReleased: correlated cleanup confirmed
        }
        --
        state DescendantCleanup {
            [*] --> DescendantsPending
            DescendantsPending --> DescendantsReleased: all reservations and children drained
        }
        --
        state EvidenceSettlement {
            [*] --> EvidencePending
            EvidencePending --> EvidenceAcknowledged: all required closure evidence acknowledged
        }
    }
    Closing --> Closed: settle [parent released and descendants released and evidence acknowledged]
    Closed --> [*]
```

`--` denotes separately evolving facts, not separate threads. The aggregate
checks its settlement guard after each relevant outcome and when entering
Closing, including an empty child set. Required final evidence depends on the
cleanup results it describes; progress is concurrent but completion order must
respect that dependency. An uncertain cleanup/audit leaves its region pending
with a retained typed failure. It is not a successful final state.

Repeated close is handled internally by joining the original owner, not an
external self-transition that restarts cleanup. A late constructor is handled by
the descendant drain with no dispatch authority. Reopening is a new chart
instance/lifetime, not a transition from Closed back to Open on this identity.

### Spawn operation

```mermaid
stateDiagram-v2
    [*] --> Checking
    Checking --> Refused: access, parent, policy or room refused
    Checking --> Admitted: reserve and acknowledge immutable binding
    state Admitted {
        [*] --> Reserved
        Reserved --> Prepared: child prepared with owned startup evidence
        Prepared --> Attached: ownership attachment acknowledged
        Attached --> TaskAdmitted: original submission receipt acknowledged
    }
    Admitted --> Draining: ancestor close, the child lifetime is not open, or stop dispatch
    Admitted --> StartupFailed: rejected startup still holds a cleanup owner
    StartupFailed --> Ended: that owner reports physical release
    Admitted --> Ended: rejected startup held no cleanup owner
    Admitted --> Unconfirmed: uncertain publication or interrupted original attempt
    Unconfirmed --> TaskAdmitted: lookup confirms original child and submission
    Unconfirmed --> Draining: closing lifetime or retained failed attempt
    Draining --> Ended: dispatch was refused; physical release may still be pending
    TaskAdmitted --> [*]
    Refused --> [*]
    Ended --> [*]
```

The linked lifetime chart owns sealing independently of this spawn progress.
Canonical row 38 synchronously seals an admitted child's actual shared gate and
lifetime on typed failure before fallback evidence awaits. Joining an existing
close preserves its first cause; lookup conflicts and pre-admission failures do
not revoke another attempt's child. This does not imply physical release.

Completion of this spawn chart means its admission operation settled, not that
its child's task finished. Refusing dispatch records `Draining` and then `Ended`
even when physical release is still pending; the child lifetime stays `Closing`
until that release is confirmed. Creation and submission receipts remain separate.
An unchanged retry finds the same binding; it does not re-enter Checking to pick
another policy. Unconfirmed has no automatic edge that repeats provider dispatch.
Actual creation progress may confirm only a partial milestone; lookup updates
those authoritative receipts without synthesizing TaskAdmitted.

### Approval selection

```mermaid
stateDiagram-v2
    [*] --> Inheriting
    Inheriting --> Selected: parent admission [committed effective policy] / retain provenance
    Inheriting --> Refused: parent mode pending, access refused or parent closing
    Selected --> Compatible: child binding accepts exact selected policy
    Selected --> Refused: inherited policy unsupported
    Compatible --> [*]
    Refused --> [*]
```

This is one selection operation. Its snapshot recommendation is defined in
[approval inheritance](#approval-inheritance). Parent policy and child selection
share admission ordering; a selected snapshot is immutable while normal policy
owners continue to enforce applicable live access constraints. An automatic
approval is still a normal child's permission decision with its own attribution.

### Result delivery

The asynchronous report path has its own operation chart. Foreground tool replies
continue through their existing tool-response owner; this chart does not replace
that owner's wire-delivery or retry semantics.

```mermaid
stateDiagram-v2
    [*] --> ResultRetained
    ResultRetained --> Submitting: parent lifetime open / use stable report request id
    ResultRetained --> Suppressed: parent lifetime closing or closed
    Submitting --> Submitted: parent submission receipt acknowledged
    Submitting --> Unconfirmed: response lost or write outcome uncertain
    Unconfirmed --> Submitted: lookup confirms the same report request
    Unconfirmed --> Suppressed: no report admitted and parent lifetime closed
    Submitted --> [*]
    Suppressed --> [*]
```

Submitted means admitted into ordinary parent scheduling, not model consumption.
If lookup confirms a report was admitted before closure, retain that fact and its
normal cancellation/result receipt even if the parent has since closed. Closure
cannot relabel accepted work as never sent. No report creates a new ownership
lifetime or reopens a sealed parent.

### Event selection and effect supervision

| Owner | Event and ordering contract | Refusal, deferral and effect contract |
| --- | --- | --- |
| Ownership lifetime | Serialize spawn reservation, child attachment and lifetime close under one admission authority. Existing Agent mode/turn admission supplies its own coherent facts. | An ancestor fence refuses new work. Close seals admission before effects; repeated closes join the first cause. |
| Spawn | Stable request binding selects one original attempt. A closing lifetime takes every already-owned reservation into its drain, including a same-poll constructor success. | False access/policy/capacity guards return typed refusals. Uncertain saved progress stays owned for lookup/reconciliation, with no blind dispatch retry. |
| Approval selection | Read one committed effective selection under parent mode ordering; correlate the selection with its spawn/lifetime. | Pending/uncertain mode refuses this spawn rather than queuing behind an unbounded policy update. Unsupported binding refuses before attachment. |
| Result delivery | Parent report admission races closure at the normal submission owner; the receipt decides whether work was accepted. | Close suppresses a not-yet-admitted report. An uncertain prior admission must be looked up before deciding suppression or retry. |

Complete a local state decision before admitting another event to that owner.
The decision returns correlated effect requests; storage, provider, audit and
child-cleanup effects run through ports outside that critical section and return
outcomes tagged with lifetime/operation/attempt identity. Keep their supervisors
alive after caller loss. This does not claim one atomic transaction across
ownership storage, semantic storage, audit and provider processes.

Do not infer a universal priority from nesting. For this design, ancestor closure
wins future admission once its fence is selected; already-admitted decisions and
already-observed results retain their established meaning. Same-poll readiness
and both arrival orders belong in S5/S8 and C3/C7/C12. Stale outcomes cannot
advance a new lifetime. Retain their original owner/evidence; conflicting outcomes
for the same attempt are typed failures, not silently ignored updates.

No unbounded deferred event queue is introduced. Spawn/refused operations return
immediately; ordinary child submissions use the existing bounded scheduler.
Supervised uncertain effects and close drains have explicit ownership/bounds and
remain distinguishable from deferred user input. Pure domain types enforce legal
configurations; application owners perform effects and acknowledgement.

## Approval inheritance

### Selection at creation

Creation obtains the parent's committed effective approval configuration under
the same admission ordering used for parent mode changes. This includes the
binding's actual approval mode and permission-offer policy supplied to the child
adapter. Existing host rules, where implemented, remain evaluated by their owner
and scope. This design adds no separate rule engine.

**Recommended first implementation:** capture that configuration at child
admission, record its provenance and apply it through the child's ordinary
provider factory. New children use the parent's current committed configuration.
A pending or uncertain parent mode change refuses spawning until its owner settles
it. An idempotent retry retains the originally selected policy.

This recommendation provides default inheritance at creation. It does not claim
live propagation to existing children. A parent mode change leaves existing
children at their recorded modes; the interface shows those actual modes. A
future tree-wide policy-change command needs its own ordering table for busy
children, concurrent spawning and partial application.

Inheritance copies configuration, not previous answers. Allow Once belongs to
its original review. A stored rule applies to a child only when its existing
owner says the scope covers that child. Parent credentials, permission handles
and request-specific grants are not duplicated as child authority.

### Overrides and provider support

The first model-facing spawn command exposes no approval override. An explicit
host-authorized override can be added through the same policy/configuration
owner. Do not invent a strictness ordering over provider mode names or infer
policy equivalence from labels.

A provider that cannot implement the inherited mode or offer policy returns a
typed unsupported-policy outcome before attachment. There is no silent substitute.
Provider/model selection passes normal capability and readiness validation; it
does not grant broader access.

### Reviews and attribution

Child permission requests use the existing Agent controller and audit port. Their
session, execution, tool and permission identities remain the child's. The gateway
adds parent context to the read projection so the person can identify the
requesting delegation. The answering actor remains the verified person or
policy actor; the parent agent does not supply human consent.

Parent closure invokes each child's normal review-cancellation path. Preserve
both the child target and root closure cause/initiator. Answers already admitted
before closure follow the ordinary sealed-control drain. Resolved reviews are
not relabelled cancelled. Cancellation evidence does not prove that a tool effect
was rolled back or a provider process terminated.

## Configuration and context handoff

Default provider, model, committed approval configuration and workspace come from
the parent. An explicit supported model/provider selection is resolved through
the normal catalog. A different model can keep inherited approval behavior when
its binding supports that policy.

Build the delegated prompt through the existing immutable prompt representation.
Supply the task, applicable instructions and bounded explicit context references.
The first implementation begins an independent child history. Whole-history
handoff, selected-context handoff and provider-native fork are distinct
capabilities; cloning an opaque provider context is not assumed.

Use normal MCP composition for each child. Tools/apps use that child's upstream
sessions, relay grant and SDK identity. A parent does not lend its relay token or
app mount to a child. Composition owns executable launch configuration; the model
cannot select arbitrary launch commands through spawn.

Acquire image holds for the child through the existing authorized attachment
owner before admitting their references. Copying a reference alone creates no
hold. Non-image filesystem paths continue to follow the current local file-link
contract; a named path does not grant permission to read it.

## Spawn sequence and retries

Provide one SDK-owned spawn operation, consumed by the gateway after host access
admission. The request names the parent lifetime, verified origin, stable request id,
delegated prompt/context, and optional supported model/provider choice. The model
cannot supply a parent credential: the host resolves the parent from its verified
invocation binding.

Use a typed origin: a parent execution, with the observed tool identity when
available, or an explicit host command with verified caller attribution. An idle
parent can receive a host-authorized spawn; it does not need a fabricated running
execution. For model-originated calls, composition/relay supplies trusted session
binding and the gateway validates execution correlation. Model-provided parent,
execution or tool fields cannot establish that correlation. If a binding cannot
provide the necessary trusted correlation, refuse model-originated spawning until
the adapter supplies it. The current shell MCP adapter does not implement that
delegation context; adding its propagation is part of the tool slice.

1. Check current access and the parent lifetime/execution, then resolve supported
   configuration through its existing owner.
2. Reserve creation capacity under parent admission. Closure and reservation
   have one winner. Select committed effective policy in that same ordering.
3. Persist the immutable spawn binding and reserved child identity; acknowledge
   required audit intent before a provider can be dispatched.
4. Create child metadata and prepare an ordinary Agent using current creation
   and attachment contracts. The reservation owns provisional startup, including
   failed constructors with uncertain resource cleanup.
5. Attach the prepared child to its parent before first provider dispatch. If
   closure won meanwhile, hand the child to the closing owner instead.
6. Submit the initial task through the ordinary durable submission operation with
   an id bound to the spawn request. Retain creation and task receipts separately.
7. Publish progress after the corresponding storage acknowledgement. Return
   identities and receipts that distinguish preparation, attachment and task
   admission from task completion.

```mermaid
sequenceDiagram
    participant T as Parent tool adapter
    participant G as Gateway conversation service
    participant O as SDK ownership coordinator
    participant S as Ownership and command storage
    participant C as Child Agent
    T->>G: spawn under invoking parent, request id, task
    G->>G: verify access and resolve supported configuration
    G->>O: reserve under parent admission and policy ordering
    O->>S: save binding and reserved child identity
    O->>C: prepare ordinary Agent with inherited policy
    O->>S: save attachment to parent lifetime
    O->>C: authorize attachment and submit initial task
    C-->>O: creation and submission receipts
    O->>S: save acknowledged progress
    O-->>G: child identity and current receipts
    G-->>T: child available or typed unconfirmed/failure state
```

The sequence is proposed. Extend the consuming creation composition deliberately:
current durable creation does not attach a child atomically to its parent. Calling
`create_command` and recording a parent afterward leaves an unowned-child window.
The child factory must not dispatch before the binding is acknowledged.

A repeated request with the same immutable binding finds the same child and
receipts. Changing the task, configuration or parent lifetime under that id is a
conflict. Retries preserve the first policy selection and child identity, even
if the parent policy changed after admission.

Lost responses do not prove failed creation. Retain unconfirmed progress until
lookup/reconciliation supplies evidence. Follow the current creation contract:
an interrupted provider attempt is not automatically repeated because its response
was lost. Caller disappearance does not submit another task. A retained initial
submission is recovered by its existing identity.

## Controls and result delivery

Expose thin operations for spawn, list/status, read, send/steer, wait and close.
Their exact product/tool names belong to the implementing slice. Sends use the
ordinary submission contract; steering uses the supported native operation or
existing boundary steering. Wait observes a child submission receipt and grants
no additional execution authority.

The first delegation slice can ship spawn, read/wait and explicit child close.
Messaging and proactive reports follow once those foundations pass their tables.
The first desktop slice can remain read-only without creating a special execution
runtime for children.

Result delivery retains the child session, exact submission and terminal result
reference. Foreground delegation returns through the originating parent tool call.
A later answer may enter the parent's normal follow-up queue only while the named
parent lifetime remains open. Its durable delivery id is bound to the stable child
result; reconnect/recovery does not create another independent report.

A late answer after parent closure stays in child history. It does not reopen the
parent or create a new parent turn. A child failure is visible to its parent but
does not automatically close siblings.

Provider-native subagents are a separate observation capability. Treat them as
controllable children only when the adapter establishes identity, inherited policy
and recursive closure semantics. A tool title or nested output is insufficient.
The first runtime creates Nessa-owned child Agents through composition.

## Parent lifetime and closure

### What closure means

The decision applies to the actual parent Agent lifetime. Explicit conversation
close, terminal failure that selects `EndOwnedLifetime`, final owning-handle
disposal, deletion, approval-mode recovery retirement and gateway retirement
enter the common ownership-close path. Their typed disposition is selected at
the existing lifecycle authority as defined above.

Turn completion, ordinary idle state and exact-turn Stop do not end the lifetime.
Children may finish work across parent turns. Closing a pane/tab/socket currently
detaches a view; it does not close the Agent. Archive changes catalogue visibility.
A recoverable stop classified `AttachmentOnly` does not close the ownership
lifetime or its children when the normal Agent remains eligible for recovery.
This differs from the explicit approval-mode recovery retirement defined above.

### Common close sequence

1. The normal Agent close owner seals parent admission and, in the same ordering,
   fences child creation and new descendant work. Retain the first cause and
   initiator for this lifetime.
2. Persist closing intent and its ownership scope. Include reserved/prepared
   children; a live-only snapshot would miss an in-flight constructor.
3. Stop the parent's active work and request each child's ordinary close. Each
   child recursively seals and closes its descendants. Parent cleanup proceeds
   alongside descendant cleanup, so a parent waiting for child output cannot
   deadlock the drain.
4. Join constructors and admitted controls through their existing supervisors.
   A child produced after the fence shares its sealed admission gate; a
   substitute submission-port call is not runnable permission. A failed
   reservation that held a cleanup owner returns capacity only after actual
   physical Released evidence. Initial rejected publication never starts the
   factory and returns unused capacity; later publication failure retains actual
   cleanup ownership and any acknowledged task receipt until physical release.
   Rejected startup with no cleanup owner records Ended and returns unused
   capacity, but its admitted child is already sealed Closing by row 38. The
   retained binding is not absence or Closed proof; settlement uses the
   [owned-settlement table](#owned-settlement-and-supervision-625-646-649).
5. Retain each child's physical cleanup, review/queue settlement and audit result.
   Failure on one child does not suppress cleanup attempts for the rest.
6. Report aggregate success only after parent and descendants confirm cleanup
   and required evidence acknowledgement. Partial failures retain closing
   ownership and a repeatable cleanup path.

```mermaid
sequenceDiagram
    participant W as Authorized caller
    participant P as Parent Agent close owner
    participant O as Ownership coordinator
    participant S as Ownership storage and audit
    participant C as Child Agent close owner
    participant D as Descendant Agent close owner
    W->>P: close parent with verified attribution
    P->>O: seal tree admission and retain cause
    O->>S: record close intent
    par parent cleanup
        P->>P: settle admitted controls and stop provider
    and descendant cleanup
        O->>C: close under parent lifetime cause
        C->>D: close owned descendants
        D-->>C: cleanup and evidence outcomes
        C-->>O: cleanup and evidence outcomes
    end
    O->>S: record aggregate outcome
    O-->>P: drained or retained incomplete result
    P-->>W: confirmed close or typed incomplete close
```

The sequence is proposed. Carry one absolute physical-cleanup deadline through
the subtree rather than granting a full new timeout at every depth. Mandatory
audit delivery retains its own documented bounded attempts; an earlier timeout
must not silently consume later children's evidence attempts.

If the response deadline expires, expose incomplete closure while the supervisor
continues draining. Dropping a waiter does not abandon cleanup. Confirmed physical
termination may release its capacity despite unacknowledged audit; audit failure
still prevents an audited-success response. Unconfirmed physical cleanup retains
provider/storage ownership and accounted capacity under the ordinary Agent
contract.

A direct child close closes only its subtree. Repeated parent close joins the
existing drain without overwriting causes or duplicating decisions. Closure
results distinguish stopped resources from saved/acknowledged evidence.

### History, reopening and deletion

Close ends execution and releases live resources; it does not delete history.
Closed children remain readable under current access policy, but cannot be opened
for work under their sealed parent lifetime. Reopening the parent begins a new
lifetime with an empty active child set. Older children remain historical
relationships; new children receive new identities.

Parent deletion first runs the same tree fence/cleanup. Once cleanup permits
erasure, finish descendant deletions through current tombstone, provider-session
eraser, attachment and audit owners. Persist recoverable tree-deletion intent,
finish children before completing parent erasure, and retain audit records.
Tree deletion is a host-authorized scope, not an authority inferred merely from
receiving a parent id.

## Persistence and recovery

Use the shared record database and injected storage/lease machinery. Add bounded
ownership records for bindings, spawn progress, close intent and cleanup
settlement. Child content remains in its ordinary semantic stream. Ownership
records refer to sessions and receipts; they do not copy transcripts or entire
snapshots on each update.

An ownership lease serializes competing relationship writers. Agent retains each
semantic writer lease. Specify lock acquisition before implementation: make short
admission decisions, perform provider effects outside the in-memory admission
critical section, then apply correlated results. Avoid a semantic-lease holder
waiting for a tree lease while the tree owner waits for that semantic lease.
Publication across stores uses retained progress and reconciliation, rather than
claiming an atomic transaction across unrelated stores. Within one process, each
snapshot copy takes its revision with the copy. After a newer copy is
acknowledged, an older copy is not written. The store still replaces one body.
A newer write that fails does not record that acknowledgement, so an older copy
can still be written afterward.

### SDK audit eligibility and owned root delivery (#628)

The SDK implementation uses one live `OwnershipGraph`. Application publication
metadata selects durable identities and the last audit-acknowledged affirmative
spawn/report state. Snapshot writers copy this projection and its revision under
the admission scope; audit and store ports run outside that scope. The existing
write fence orders copied projections. This SDK behavior does not implement the
proposed gateway child composition above.

```mermaid
flowchart LR
  Transition[Graph transition under admission scope] --> Token[Immutable target and generation token]
  Token --> Audit[Audit outside scope]
  Audit -->|accepted| Ack[Validate token and acknowledge captured state under scope]
  Audit -->|rejected or uncertain safety transition| Projection
  Ack --> Projection[Eligible projection plus live safety facts]
  Projection --> Fence[Revision and write-order fence]
  Fence --> Store[Ownership store]
```

```mermaid
stateDiagram-v2
  [*] --> Private: owned root transaction admits
  Private --> Removed: definite rejection with no retained safety/dependents
  Private --> RetainedClosing: audit uncertainty
  Private --> Eligible: audit acceptance
  Eligible --> Delivered: caller claims delivery ticket before returning Ready
  Eligible --> RetainedClosing: failed store or unclaimed ticket
  RetainedClosing --> ClosingEvidenceFailed: never-bound absence audit rejects
  ClosingEvidenceFailed --> RetainedClosing: explicit close retry
  RetainedClosing --> RetainedClosing: binding wins scoped absence decision; drain reinspects actual owner
  RetainedClosing --> ClosingSafety: exact observation debts acknowledged and physical/provider proof ready
  ClosingSafety --> Completion: covering Closing snapshot acknowledged
  Completion --> Closed: exact aggregate Completion audit acknowledged
  Closed --> Closed: final snapshot retry only
```

Closing/Closed lifetime rows, physical release, and nonrunnable spawn safety
states override pending permission milestones. A safety state's KnownMilestone
preserves a returned task receipt and actual physical preparation; an unaudited
Attached permission retains Prepared in the nonrunnable shape. Normal pending
affirmative rows retain their last eligible milestone. These milestones do not
assert resource absence. Transferred resources retain their actual cleanup owner.
The absence of any recorded transfer, together with the domain's root identity
check, permits an atomic never-bound absence claim. Binding a resource owner or
handing out an eligible participation gate records possible transfer and blocks
that claim. A prior claim refuses later external transfers and usable gate
handoffs. Private lifetimes cannot confer transfer or descendant admission
authority; eligibility includes the retained ancestor chain. Refused restored
history may expose only its already-sealed inspection gate. Active child flights
refuse public transfers; their accepted PrepareRequest supplies the remembered
child gate directly to the factory. Preparation Err seals attachment authority
before fallible publication, without manufacturing Closed or physical release.
The same graph/gate revocation applies to every typed error after this invocation
admits its own child, before fallback evidence awaits or definite slot return.
It preserves earlier close cause, factual ownership/receipts and the original
failure. Lookup, conflict and pre-admission errors cannot revoke another child.
Restore derives that seal from retained nonrunnable progress. The claim's actual
audit result controls settlement.
A queued successful send does not transfer root ownership; claiming its internal
delivery ticket when `open_root` returns Ready does. Eligible or uncertain IDs
remain retained; only a definite preeligible audit rejection removes its target.

The table shares ordering requirements with the
[owned-settlement supervision](#owned-settlement-and-supervision-625-646-649).
Issue #628 established rejected and uncertain-port containment; the coupled settlement
implementation also contains construction, poll and destruction faults.

| # | Ordering | Required result |
|---|---|---|
| 1 | A inserts private root; A audit held; B root audit accepts and stores | B completes; durable view includes B, excludes A and A dependents. |
| 2 | Row 1; A audit rejects; restart | Remove only private A; restart has no A ghost; opening A succeeds. B and unrelated history unchanged. |
| 3 | A private reservation audit held; B unrelated commit | No private reservation/child/dependents appear in B snapshot; factory A has not run. |
| 4 | A Prepared acknowledged; Attached audit held; B commits | A snapshot remains Prepared, retains A child/resource relation. |
| 5 | A Attached acknowledged; TaskAdmitted audit held; B commits | A snapshot remains Attached; no unaudited affirmative task receipt. |
| 6 | A transition audit accepts after close has sealed A | Token may acknowledge captured eligibility, but projection cannot restore runnable permission and the sealed lifetime remains Closing/Closed. The factory-installed Agent shared gate owns attachment/submission admission; this does not claim a substitute InitialSubmit port is never called. |
| 7 | A close intent mutates graph; its audit rejects; B or A stores | Coherent Closing rows/cause/operation persist; no new open/reservation permission leaks. |
| 8 | Cleanup reports Released; cleanup audit/store rejects or is uncertain | Physical Released recorded and capacity reconciled before fallible ports; close evidence may remain failed/pending, never fake acknowledgement. |
| 9 | Initial root audit accepts; store definitively rejects | ID already eligible: preserve ID, seal/reconcile root; return Store(Rejected). Do not delete eligible ID. |
|10 | Initial root store writes then returns Uncertain; later reconcile/restart | Preserve same ID, seal/reconcile and persist conservative close state; never erase uncertain landed ID. |
|11 | Initial root audit is Uncertain | No affirmative Open grant; preserve identity in conservative Closing retention; return typed audit uncertainty and own reconciliation. |
|12 | Caller drops while root audit held; audit later rejects | Owned transaction completes; definitely preeligible private target removed only; no root ghost. |
|13 | Caller drops while root audit held; audit later accepts/store succeeds | Owner detects unclaimed result and seals/reconciles eligible ID on its originating live runtime, even if the caller moves to and drops on a thread without Tokio context. No orphan Open root. |
|14 | Success queued, caller drops before claiming delivery | Delivery-ticket Drop schedules the same reconciliation using the originating live runtime capability, independent of the dropping thread context. Successful send alone does not transfer ownership; runtime shutdown is outside this live-runtime guarantee. |
|15 | Caller drops during eligible root store/reconciliation | Root owner remains alive and keeps/reconciles eligible ID; other sessions can complete. |
|16 | Older copied snapshot waits; newer eligible snapshot writes; older resumes | Existing revision fence skips older write; eligible IDs and last acknowledged progress were included in newer projection. |
|17 | Older token completes after target settled or newer transition generation exists | Token cannot overwrite newer metadata or graph lifecycle; no reopening or stale progress substitution. |
|18 | Resource-free root was never bound, needs reconciliation | Explicit unbound-root transition proves absent resources, performs truthful settlement audit, and settles only with actual evidence acknowledgement. A child or stale close operation refuses before mutating physical/evidence facts; a matching token cannot acknowledge against refused restored history. Empty drain is not success. |
|19 | Row 18 settlement audit rejects | Root remains nonrunnable Closing with honest physical absence/evidence failure; eligible root lookup enables explicit retry. No fabricated ResourceReport. |
|20 | Restore snapshots containing neighbors/history/private rejection cleanup | Preserve previous report states, close operations and spawn milestones; no incidental recovery changes to unrelated live graph caused by removal. |
|21 | Never-bound absence claim wins admission scope; resource binding arrives while its audit is held or rejected | Reject binding and return the unchanged physical owner to the caller. Keep the absence claim through failure and evidence-only retry. |
|22 | Drain sees no owner and no bound fact; resource binding then wins admission scope before the scoped absence decision | Skip absence and let the existing drain inspect again, retain the accepted owner and once-bound fact, and close that owner without a caller retry, including unclaimed-root reconciliation. No never-bound proof may be inferred. A gate-only handoff at the same boundary retains Closing/Incomplete because it supplies no cleanup owner. |
|23 | Binding names unknown/Closed/released lifetime, or replaces an occupied resource slot | Return typed refusal plus the rejected owner; preserve any previous owner. Restored Closing may bind only before physical release or absence claim. |
|24 | Initial root audit rejects after another operation sealed it, or eligible publication fails after a cleanup owner transferred | Targeted deletion refuses safety history; retain and reconcile the same identity and its real ownership facts. Private external transfers are refused by row 28. |
|25 | Task submission returned its receipt; TaskAdmitted audit is held; close seals/settles child and stores before audit accepts or rejects | Domain-derived nonrunnable Unconfirmed retention includes the actual receipt while its permission is pending. Preserve Closing/Closed cause, terminal safety progress, and the receipt through resume without prepare or resubmit. |
| 26 | Admitted lifetime gate is handed out before absence is claimed; caller drops or close audit rejects | Record possible ownership transfer under admission scope. Seal the held gate and retain Closing until real external attachment evidence; gate handoff does not prove physical existence or absence. |
| 27 | Never-bound absence claim wins before gate handoff | Refuse a new usable participation gate while audit is held/rejected and after closure; preserve already-held gates and their seals. |
| 28 | Private reservation/root identity is visible through reads/audit; external bind or participation is requested | Binding returns UnpublishedLifetime plus the unchanged owner; participation is absent. Read visibility confers no transfer authority. Accepted admission subsequently permits normal transfer. |
| 29 | Root admission audit held; its observed ID is used as spawn parent | Refuse UnpublishedParent before capacity reservation, graph rows, or factory effect. Acceptance permits a later spawn; rejection leaves no descendants. |
| 30 | Unconfirmed/StartupFailed/Ended safety transition audit rejects or is uncertain; graph is already nonrunnable | Use the shared safety writer. Persist the actual safety fact even when a same-state mark_unconfirmed transition is unnecessary or refused. |
| 31 | Report is suppressed by a closed parent; suppression audit rejects | Persist suppression as a safety fact and return the actual audit failure. Do not turn a rejected Submitted admission into suppression without a domain close. |
| 32 | Initial reservation audit is uncertain | Retain request/binding/child identity as Unconfirmed and seal its child lifetime. No runnable external gate or affirmative Reserved grant; retain capacity until authoritative release. |
| 33 | Accepted reservation; factory future held; external binding or participation arrives | The existing admitted child flight owns the transfer slot. Refuse external binding with its unchanged owner and refuse a new external gate. Success and failure.cleanup retain the factory's actual owner; caller drop does not end the owned transaction. Restored vacant children have no replaying flight and permit cleanup binding. |
| 34 | Accepted reservation/store invokes factory with its typed gate; close races preparation | PrepareRequest carries the already remembered OwnedLifetime gate with the same scope/seal. Record possible transfer under the admission scope; parent close seals the actual installed Agent gate. Public participation cannot bypass the flight. |
| 35 | Factory returns preparation Err after receiving a gate; safety audit rejects/uncertain; restart | Revoke attachment authority synchronously through that gate before audit/store awaits. Preserve startup progress and cleanup ownership; revocation alone proves no physical release or Closed lifecycle. Rejected+None promises no outstanding attachment/cleanup; Some retains unfinished cleanup. Restore derives the seal from retained nonrunnable startup/safety progress without another durable boolean. |
| 36 | Restored rooted history is contradictory but its IDs remain retained | Return RefusedHistory with the supplied cleanup owner. Only existing sealed inspection gates remain readable; no new transfer/dispatch authority or snapshot rewriting. Save/reload preserves the exact refusal evidence. |
| 37 | Initial root audit is uncertain, or publication fails after eligibility | Seal the actual root and retain its identity in one admission scope, before retained eligibility becomes observable. Preserve first cause and bound ownership; persist evidence and start the existing drain outside the scope. No retained eligible Open frame may confer attachment or spawn authority. Closing cleanup binding remains legal. |
| 38 | This invocation admitted a child; initial or milestone publication, factory, or submission returns a typed error | Revoke graph and actual child/descendant gates with TerminalFailure/Runtime synchronously before fallback audit/store awaits, definite slot return, or flight release. Join preserves the first cause and exact original failure. Preserve actual owners/receipts and private rejection exclusion; no physical release or completion inference. Lookup/conflict/pre-admission errors do not revoke another child. Closing vacant cleanup binding remains legal until actual settlement; legacy restored Open+Ended Reserved still refuses transfer. |

Enforcers: the public coordinator tests in
`tests/application/agent_execution/subagents/publication.rs` name rows 1–15,
18–19, 21–36 and 38. `rejected_close_intent_is_persisted_before_cleanup_can_complete`
adds the held-cleanup boundary for row 7. The library's
`row_14_queued_root_drop_without_tokio_context_uses_original_live_runtime`
enforces row 14 after queued success moves to a thread without Tokio context,
while the originating runtime remains live; the stored Closed/Released/
Acknowledged facts and same-session reopening are observed before runtime exit.
`an_older_snapshot_does_not_replace_a_newer_seal` enforces row 16;
`publication::tests::row_17_tokens_acknowledge_captured_progress_once_and_refuse_stale_generation`
and the domain's `unbound_absence_token_refuses_child_closed_history_and_stale_completion`
enforce row 17. Domain
`unbound_absence_admission_refuses_child_and_stale_operation_without_mutating_history` and
`unbound_absence_completion_refuses_restored_history_despite_matching_token`
enforce row 18's admission correlation and receiving-graph authority, including rejection after failed evidence and refused restored history.
Domain `row_20_private_root_discard_preserves_neighbors_closed_history_reports_and_recovery`
checks targeted removal without re-running recovery. Library
`row_37_retained_root_is_sealed_at_the_admission_scope_boundary` checks
the retained identity and actual gate at the first observable scope boundary. Row38
checks admitted typed-error revocation across publication/factory/submission,
held fallback evidence, original error priority, and non-admitted conflicts.
Library `row_38_error_revocation_joins_preserve_first_cause_and_actual_gates_without_new_evidence`
checks Closing/Closed joins and the first cause without a new first-close audit.
Library `row_22_binding_between_absence_inspections_is_drained_without_caller_retry`
holds the boundary after the speculative owner/bound inspection and before the
admission-scoped absence decision; public binding supplies the actual owner and
unclaimed reconciliation closes it once with durable provider acknowledgement.
`row_22_gate_between_absence_inspections_retains_closing_incomplete` holds the same
boundary but hands out only a participation gate; it cannot invent settlement.
Domain `sealed_progress_retains_actual_receipt_without_inventing_permission_or_terminal_changes`
checks the direct unknown/Open/sealed/terminal receipt projection boundaries. Publication's
`retained_projection_preserves_valid_history_and_referential_closure` checks
valid Closed history and prevents child identity retention without its eligible ancestor.
`row_30_already_safety_reconciliation_still_writes_current_fact` checks
same-state safety reconciliation; the restored cycle test preserves sealed
inspection-only gates and refuses transfer/dispatch across save/reload.
The real Agent factory tests `row_34_factory_gate_installs_on_real_agent_and_shared_close_refuses_attachment`
and `row_35_failed_factory_revokes_stale_real_agent_attachment_authority` enforce
the accepted typed gate and attachment revocation. `row_35_restored_unfinished_cleanup_accepts_vacant_binding_but_keeps_attachment_sealed`
preserves cleanup recovery. Legacy restored Open + Ended { known: Reserved } completed-startup history refuses new transfer;
current failed startup revokes to Closing and conservatively permits vacant
cleanup binding until authoritative absence/release settlement through the
[owned-settlement table](#owned-settlement-and-supervision-625-646-649). Closing
+ Ended Reserved alone does not prove absence: draining after preparation can
emit it while cleanup is Failed/Pending.
Ended Prepared/TaskAdmitted facts do not prove physical absence; their sealed
identities accept a vacant cleanup owner. Closing with unfinished physical
cleanup remains recoverable. Factory inflight
ownership remains the existing admitted transaction, not a progress-string flag.

Row 8 proves release/capacity ordering. Outcome-specific audit/storage debt and
owned supervision are enforced by the
[owned-settlement table](#owned-settlement-and-supervision-625-646-649). Report admission uses independently held audit in
`private_report_does_not_leak_through_unrelated_commit`. These SDK tests do not
claim the proposed gateway wiring is implemented.

Validate retained ownership before allowing child dispatch on startup:

- An acknowledged child of an open parent lifetime can become eligible for normal
  recovery after fresh host access checks. Eligibility does not authorize replay
  of an interrupted provider effect.
- A closing parent resumes draining; its children do not restore into runnable
  admission.
- A sealed parent leaves its children closed, including after that saved parent
  is reopened under a new lifetime.
- A reserved child with missing creation outcome stays unconfirmed until retained
  creation/resource evidence settles it. The same request does not mint a
  replacement child.
- Missing, corrupt, foreign or contradictory parent evidence fences child
  dispatch and reports a typed failure without erasing prior evidence.

A process crash is interruption, not proof of completed parent closure. Orderly
gateway shutdown records closure and joins the tree drain through its existing
shutdown report before storage stops. If storage/audit failure prevented saving
close intent, recovery reports that gap rather than treating process disappearance
as durable closure. Already-required physical cleanup proceeds despite a failed
intent/evidence write and is reported as unacknowledged.

## Audit and failure outcomes

The ownership application submits immutable records to an injected mandatory
audit port. Each consequential record identifies the parent lifetime, child
target, spawn/close operation, prior and resulting meaning, lifecycle cause and
known initiator. Record child creation/configuration selection, attachment,
refusal, closure intent and physical/evidence outcomes. Normal child permission
and execution records remain owned by their existing audit path; reference them
instead of emitting competing decisions.

Explicit commands carry host-verified attribution. Cascaded child closure retains
the root command's initiator and cause without inventing a fresh human action at
each level. Automatic lifetime failure/disposal records a runtime cause. Preserve
the first close decision through repeated draining; an independently observed
provider failure remains additional evidence, not a replacement cause.

Keep exact sensitive evidence in controlled audit/session storage where required.
General diagnostics contain identities, bounded typed causes and counts, not raw
prompts, tool arguments, credentials or tokens. Semantic persistence, audit
acknowledgement and UI publication have distinct receipts. Event-queue loss cannot
suppress mandatory audit. A failed audit prevents audited success but still
permits required resource cleanup.

Expose typed outcomes for parent closing/closed, request conflict, current access
refusal, unsupported policy/provider, capacity/tree bound, startup failure,
unconfirmed creation, storage/audit failure and incomplete cleanup. Retain compound
startup/provider/cleanup/audit errors rather than selecting one by string parsing.
The owning domain/application publishes this vocabulary; product generation and
UI mappings consume it without reimplementing the decision.

## Access and capacity

Derive child organization and conversation ownership from verified parent
metadata and invoking binding. Spawn/read/answer/control requests still pass
current authentication and authorization. An SDK parent relationship is not a
credential. Credential revocation follows current admission behavior and does
not remove the resource owner's ability to perform required cleanup.

Each child consumes existing global live-conversation capacity. Count creating,
starting and physically unconfirmed closing children. Reject a spawn with no
room instead of waiting while the parent occupies the slots its children need.
Reserve before startup; two racing spawns cannot spend the same remaining slot.

Publish finite direct-child and depth limits, retained request limits and child
read-page bounds in the implementing runtime slice. Their precise defaults remain
an implementation choice. Prompt/context/report byte limits consume existing
input and wire owners. Publish new limits once through configuration/generated
values; tests cover the exact bound and one past it. Tool and desktop adapters
must not maintain independent constants for the same rule.

Status reads paginate historical children and summarize live state without
opening providers. Close/control admission remains available under ordinary
request saturation. Subscriber lifetime and backpressure do not own capacity or
delay cleanup. Physical capacity accounting and retained historical relationships
have separate lifetimes.

## Desktop implementation

The read-only sample panel is the desktop slice that can be seen: the model,
the joined source, the list, and one child's conversation (`#330`, `#331`).
It does not spawn, close, or message a child, and it does not draw a
parent-header accessory (`#332`). A window whose workspace is not the sample
keeps the source unread and does not register the plugin, so the sample does
not stand in for a source that has not been read. This decision stays proposed.

`src/desktop/subagents/` owns model, port, panel and session accessory. It imports
workspace transcript exports and the widget contract. Workspace imports no
subagents; experiments imports this vertical's barrel. The existing
`desktop-verticals.mjs` architecture check holds that direction.

### Model and joined source

Retain the existing visual fields: identity, name, avatar seed, tags as data,
headline, activity, time, optional model and measured progress when available.
Tag hue is `1 | 2 | 3 | 4 | 5`. Stable seed-derived taglines are decoration and
say nothing about runtime status.

The visual list order remains `working`, `planning`, `stuck`, `idle`, with
measured progress ordering working children when present. A live adapter shows
planning/stuck only from supported facts; silence is not evidence for either.
Keep starting/open/closing/closed lifecycle and incomplete operations separate
from activity, so a closed child is not shown merely as idle. Terminal outcomes
come from the normal conversation projection.

`SubagentSource.forSession` answers `unread`, `ready(subagents, unreadable)` or
`failed(reason)` and supports subscription. The gateway adapter combines the
parent's relationship read with ordinary child views. Samples exist in labelled
sample mode and do not fill missing gateway data.

`joinSubagentSources([{ key, source }, ...])` rejects repeated keys before building
lookup state. `joinedSubagentId` uses the existing id encoder for presentation ids;
canonical child conversation/session ids remain distinct and are used for commands.
A display id never becomes execution authority.

Stay unread while any non-failed source is unread. Once those sources are ready,
show readable children with failed-source keys named beneath the list. Drop a
repeated id from one source during update admission, retain its first copy and
log once per update. Repeated reads neither choose again nor log again. Share
counts/plurals in desktop pure modules and extend workspace-owned time labels
rather than creating another formatter.

### Panel and parent header

The native `subagents` widget is keyed by parent conversation. Preserve the host
answer order: preview off, missing parent after index read, unread index/source,
then ready. Use shared EmptyState when there are no children, and honest notices
for incomplete reads or cleanup failures.

Rows show avatar, name/tags, optional model, headline, supported activity and
progress. Selecting a child reads its ordinary transcript. Selection belongs to
each parent, clears if the child leaves the source, and uses Breadcrumb/Escape
to return to the list. Follow new transcript content only while the person has
not scrolled away.

The plugin's SessionAccessory uses AvatarStack in the parent header and opens
the panel beside the parent. Draw nothing for no children or preview off. Other
consumers use `useOpenSubagent(host)` with parent/source identifiers; they do not
import private panel selection state.

The first UI slice can remain read-only. When real child messaging is added,
reuse the workspace's stable message-id and sent/refused/unknown/retry/discard
behavior. Extract shared pure behavior when both consumers need it. Offer a
composer only when the live source publishes that child's writable capability.
Closing a child view detaches it. Closing the child Agent is a separate command
that communicates its subtree effect.

Keep the preview under Settings > Advanced > Experimental as a window preference
owned by the settings catalogue/preferences layer. It controls whether the view
is offered, not whether the backend executes or closes children. Preview-off
cannot disable required cleanup.

Linux process cleanup acceptance and its before/after-init ordering table live in
the [canonical cleanup state](../../state/services/sdk/runtime/stop-cancels-owned-work-and-confirms-process-cleanup.md#linux-container-acceptance-630).
They exercise existing physical cleanup, not recursive child-Agent ownership.

## Portable fixtures and live boundary evidence

The capture/replay tooling is
[`scripts/subagent-contracts/`](../../../scripts/subagent-contracts/README.md).
Its checked-in Codex ACP fixture records a direct local-provider probe in an
empty workspace: `spawnAgent`, `wait` and `closeAgent` are ordinary ACP tool
updates carrying collaboration sender/receiver identities and agent states.
The probe observed no dedicated native subagent lifecycle update. Its selected
parent mode is read-only; it received no permission requests. This does not
establish inheritance of a child's approval policy.

The direct probe is separate from the current Nessa binding, which restricts
native subagent tools. A provider's reported completed child and an ACP parent
close reply are protocol observations, not proof of recursive Nessa closure or
OS process termination. Preserve that distinction when mapping future adapter
capabilities. The fixture manifest records versions, prompt/scenario, source
hashes, identifier normalization and the excluded account/credential/path data.

Cloud entry points require Node and no provider installation or credentials:

```sh
node scripts/subagent-contracts/verify.mjs
node --test scripts/subagent-contracts/*.test.mjs
```

The replay checks correspondence between recorded tool input, collaboration
metadata, sender/receiver ids and returned agent states, including contradictory
and valid neighboring fixtures. These checks define the observed ACP boundary;
they do not implement the proposed ownership machine. Runtime slices add their
domain/storage tests and signed-out gateway scenarios from the tables below.
Live capture remains a separate, opt-in command documented beside the fixture.

| Evidence input | Consuming regression and limit |
| --- | --- |
| Retained `codex-native.json` tool updates | Fixture replay validates sender/receiver/state agreement. If native-child observation is later implemented, feed these frames through its actual ACP decoder and projection; no current slice turns them into owned children. |
| Contradictory and valid neighboring fixture inputs | Keep decoder/identity rejection and positive counterparts at that provider boundary. These inputs do not substitute for ownership-store corruption tests (R5). |
| Scripted ordinary provider and public Agent commands | S1–S13, C1–C18 and R1–R6 require deterministic admission, failure and recovery tests using the new contracts and ordinary receipts. Scripted ACP processes additionally prove actual descendant process-group release for C1/C4/C5/C13. |
| Exact child open configuration and its own review | Gateway/provider-boundary tests establish S8–S10 and C2/C3/C17, including mode/offer mapping, snapshot provenance and ordinary child audit. The live fixture's zero reviews establishes none of these. |
| Real gateway, signed out of model providers | Extend the existing scripted desktop scenarios for the relationship source, child transcript/review and recursive close (R7–R10). Samples only establish the sample UI path. |

## State tables and regression evidence

Each row is a proposed behavioral contract and needs a regression before that
behavior ships. Case names below describe required tests, not tests already
implemented.

### Creation and approval

| Row | State or ordering | Required result | Regression case |
| --- | --- | --- | --- |
| S1 | Open parent, supported configuration and room | One identity reserved/bound before dispatch; initial task admitted once | Spawn with inherited configuration |
| S2 | Identical retry, including lost response | Existing child and original receipts | Retry after attachment/submission |
| S3 | Same id with changed task/configuration/lifetime | Conflict; original binding retained | Conflicting retry neighbors |
| S4 | Close wins before reservation | Refused; no child provider | Close before spawn admission |
| S5 | Reservation wins; close during factory | Reservation joins drain; late child cannot dispatch | Gated factory and simultaneous close |
| S6 | Startup fails with resources held | Startup cause retained with cleanup owner/capacity | Uncertain constructor cleanup |
| S7 | Waiter/socket disappears after admission | Supervisor retains attempt; retry finds same child | Drop during save/startup |
| S8 | Parent mode change races spawn | One committed policy or explicit pending/uncertain refusal | Both orders and same-poll readiness |
| S9 | Parent approved another review once | Child receives its own review | Request scope is not inherited consent |
| S10 | Child binding cannot honor inherited policy | Refused before attachment | Unsupported same/cross-provider policy |
| S11 | Two spawns share last slot; tree bound reached | Only fitting admission; no lost reservations | Exact bound and one past it |
| S12 | Foreign parent, execution or organization | Refused before effects | Cross-owner invocation forgery |
| S13 | Binding save or intent audit rejects/fails ambiguously | No unowned dispatch; uncertain write retained | Rejection and uncertain-save failpoints |

### Closure and controls

| Row | State or ordering | Required result | Regression case |
| --- | --- | --- | --- |
| C1 | Parent with siblings and grandchild closes | Whole tree sealed; all cleanup attempted/joined | Recursive close across depth |
| C2 | Child waiting for review during parent close | Exact child target and root cause/initiator retained | Child cancellation audit |
| C3 | Answer before/after close or both ready | Normal sealed-control ordering; decision not rewritten | Answer/close matrix |
| C4 | One cleanup fails, another succeeds | Continue attempts and retain all typed failures | Mixed subtree cleanup |
| C5 | Process terminated; audit rejects | Physical accounting reflects release; audited close fails | Cleanup/audit cross-product |
| C6 | Close deadline/waiter ends | Drain remains owned; incomplete result observable | Drop/timeout through gateway |
| C7 | Repeated/competing close | Join one drain; retain first cause | Duplicate/second-caller close |
| C8 | Child closed directly | Child subtree ends; parent/siblings stay open | Targeted child close |
| C9 | Turn ends, Stop, view closes or archive | No ownership close inferred | View/turn/lifetime distinction |
| C10 | Terminal lifetime failure/final owner disposal | Same tree drain as explicit close | Automatic exit coverage |
| C11 | Descendant send/spawn after ancestor fence | Refused before scheduler admission | Ancestor close versus nested control |
| C12 | Result ready before close or arriving after it | Result retained; no parent reopening/late new turn | Both orders and simultaneous readiness |
| C13 | Delete/shutdown during spawn/close | Same retained drain; erasure/storage stop ordered after cleanup | Deletion/shutdown integration |
| C14 | Close intent cannot be saved/audited | Required physical cleanup still attempted; failure/gap retained | Storage/audit failure during tree close |
| C15 | Recoverable provider failure with a working child | AttachmentOnly cleanup/recovery preserves lifetime and child; no duplicate owner | Recoverable stop followed by queued restoration |
| C16 | Explicit owned close followed by invoke/enqueue/attachment on an existing clone | Sealed identity refuses; only host-authorized root reopen mints a new lifetime | Clone admission after confirmed cleanup |
| C17 | Gateway approval-mode recovery retires the root | EndOwnedLifetime drains descendants, then replacement starts a new root at last committed mode | Mode-recovery retirement and uncertain cleanup |
| C18 | Lifetime-ending close joins recoverable attachment stop | Seal lifetime once, preserve earlier attachment cause/result, drain children | Stop disposition upgrade and simultaneous readiness |

### Recovery and presentation

| Row | Retained state or ordering | Required result | Regression case |
| --- | --- | --- | --- |
| R1 | Crash after binding, before creation outcome | Same reservation; no replacement or blind provider retry | Spawn boundary failpoints |
| R2 | Crash after task acceptance, before response | Original submission found; no duplicate task | Creation/submission receipt recovery |
| R3 | Crash during closure | Closing intent resumes drain; no child dispatch | Restart at every close boundary |
| R4 | Closed parent reopened | New lifetime; old children closed/readable | No adoption on reopen |
| R5 | Cyclic/missing/foreign/conflicting graph | Dispatch refused; history preserved | Adversarial restoration |
| R6 | Result-report response lost/recovered | Same parent submission or explicit unconfirmed state | Report identity/retry |
| R7 | One source fails, another ready | Readable children plus incomplete-source notice | Partial source failure |
| R8 | Selected child removed/closed | Correct selection and truthful transcript/outcome | Panel terminal projection |
| R9 | Child review displayed/answered, parent closes | Child attribution correct; stale answer refused | Gateway-backed review/close UI |
| R10 | Duplicate source keys/ids or encoded separators | Keys refused; updates deduplicated; real command id preserved | Join and command mapping |

Use barriers, injected failures and clocks to force races. Cross-check parent/child
identity, policy provenance, receipts, causes and physical/audit outcomes together
in live and restored histories. A fake close that always succeeds cannot prove
resource ownership. At least one real-process test proves child provider groups
end on parent closure; extend it for every shipped binding's promised behavior.

Unit/integration evidence covers domain transitions, application orchestration,
SQLite reload, current authorization, generated wire/client mapping and capacity.
Desktop checks belong under `verification/desktop/`. Extend the planned
`subagents.mjs` for panel/header, Escape, focus, narrow/short layouts and scrolling.
Add gateway-backed scripted scenarios for creation, reviews and recursive close.
Run Chromium and WebKit and publish measured geometry/focus/error counts and the
scripted verdict. Sample checks prove presentation; real gateway scenarios prove
runtime integration.

## Implementation sequence

Keep #329 as the decision owner. Update #330–#332 when implementation starts:
their earlier sample/read-only acceptance cases remain useful, but they are not
the complete runtime feature. File runtime slices under #329 before creating
branches. Do not silently widen #330 into a backend implementation.

Each row is an implementation handoff with an owned diff and an observable exit.
The row references below allocate the existing behavioral tables; they do not
create another checklist or weaken a later integration test of the same rule.

| Slice and prerequisites | Source owners | Required behavior and exit evidence |
| --- | --- | --- |
| A. Ownership values and storage; first | Proposed SDK domain/application `agent_execution/subagents/`; feature child of `infrastructure/session_storage/`; matching layer tests | Immutable identities, graph validation, bounded reservations and acknowledged progress/close records. Test the storage/graph aspects of S3/S11/S13 and R1–R5 at the pure domain and real SQLite reload boundary, including custom storage input; B supplies their end-to-end operation cases. Select/publish finite defaults and accounting here. Inert infrastructure: no product/tool spawn is exposed. |
| B. Agent participation and owned spawn/close; after A | Existing SDK `agents/lifecycle.rs`, `agent.rs`, `coordination.rs`, attachment and scheduling owners; new subagents application factory/supervisor | Install the admission scope and typed `AttachmentOnly`/`EndOwnedLifetime` selection before work can start. Compose ordinary Agents and retain initialization failures; cover S1–S7/S11/S13, C1–C12/C14–C16/C18 and R1–R5 through public APIs. Enumerate automatic stop paths at this head and test their typed classification. Disposal hands its drain to an independent supervisor without retaining a strong parent cycle. Exit includes sibling/grandchild cleanup, clone refusal, recoverable attachment reopening, both result orders, real-process cleanup and SQLite restart. |
| C. Gateway ownership, policy and retirement; after B | `conversation/application/service.rs` and feature use cases beside `service/creating/creation.rs`, `service/sending/mutation.rs`; metadata, attachments and audit adapters; `composition/agent.rs` and `root.rs` | Host-authorized spawn/read/close over the SDK publication; exact configuration selection and product identity mapping. S8–S10/S12/S13 and C2/C3/C6/C13/C14/C17 at the real service/storage boundary; rerun SDK admission races through this consumer. Root/child direct close, deletion and shutdown share the drain. Mode recovery drains the retired tree before a new root at the last committed mode. Exit includes empty-child compatibility and current access/revocation with no model credentials. |
| D. Product protocol and client; after C's contract | `protocol/product/v1.json`, existing product generator and `nessa-protocol` DTOs; server `product/`; `packages/nessa-client` application/presentation/validation | Publish the single relationship/command/outcome contract and map it without a second parent graph or scheduler. Round-trip compound receipts, lifetime/policy provenance and physical/audit outcomes; reject foreign identities, malformed values and stale control targets. Generated checks and real authenticated socket tests cover S2/S3/S12, C3/C6/C16 and R2/R4/R5. No version bump or legacy path. |
| E. Nessa delegation tools; after D | Feature-first module in `crates/nessa-mcp/src/`; gateway MCP relay/invocation-binding composition; matching tool/relay tests | Propagate trusted execution/tool correlation, then expose spawn, read/status/wait and child close. Refuse model-originated spawn when correlation is unavailable. Scripted ACP → MCP → gateway → ordinary child → foreground tool result exercises S1/S2/S5/S12 and C1/C2/C6/C12. Exit includes caller loss and parent close while waiting, with no blind replay. Provider-native observation/control stays excluded. |
| F. Read-only desktop; samples can start earlier, live source after D | #330 model/source/join/settings preview; #331 widget/panel/ordinary transcript; #332 parent accessory; `src/desktop/subagents/`, desktop composition and `verification/desktop/` | R7–R10, readable closed history and actual inherited modes. Real commands retain canonical ids. Extend the signed-out scripted runner and checklist for parent/child selection, review attribution and cascade outcomes in both engines; samples stay labelled. A read-only live view completes this UI milestone without a child composer. |
| G. Messaging, asynchronous reports and experiment adapter; after E/F | Ordinary SDK/gateway submission owners; client commands; shared desktop outbox behavior; #337 source through the subagents barrel | Enable send/steer only from writable capability; R6 and C11/C12 cover report identity, uncertain admission and suppression without reopening. Experiment code consumes the source and ordinary commands. This extension is outside the first runtime milestone and does not block A–F. |

Separate structural extraction from behavior where the existing owner needs it.
A–B may be split further, but no runnable child is published until B's creation
fence and cleanup ownership are present. D can author its schema/tests against
C's settled contract; live routing waits for C. Sample F work can proceed against
its port, while its live adapter waits for D. This dependency order allows useful
cloud work without shipping an unowned-child window.

### Owned settlement and supervision (#625, #646, #649)

The ownership graph retains three immutable resource observations per target:
first actual Pending, Failed and Released, with monotonic physical knowledge.
Each exact record has its own mandatory coordinator audit acknowledgement and
an outcome-scoped provider witness. Coarse settlement evidence is derived from
all outstanding coordinator debt and the retained physical outcome's provider
witness; a single domain derivation also supplies aggregate readiness and restore validation. It cannot say Acknowledged while exact audit debt remains. The SQLite
`contradictory_resource_debt_is_rejected_without_sqlite_rewrite` test enforces
this relationship. Failed acknowledgement cannot acknowledge
release; repeated facts join the existing slot. Latest attempt failures remain
failures even when older evidence can enable a later reconciliation.

Actual absence is typed separately: NeverTransferredRoot, observed preparation
Rejected with no cleanup owner correlated to its request, or THIS admitted
invocation's observed AdmissionFailedBeforeFactory. The latter is installed in
one admission/graph critical section while its flight still excludes binding,
after validating request/child, no owner, no bound handoff and unrefused history.
Uncertain results, panic, Ended, missing resources and restore do not prove absence.
Durable absence itself excludes later binding/gate transfer after resume.

Physical/absence facts and exact debt are installed, Released capacity returned,
then effect future destruction contained. An acknowledged Closing snapshot of
actual proof/debt precedes explicit root-only aggregate Completion. Completion
has its own exact audit token; report acknowledgement cannot complete a close.
Completion acknowledgement changes only lifetimes owned by that first operation;
final snapshot rejection stays a Store failure, with writer-only explicit retry.
No stored field acknowledges the snapshot that contains it.

First close ownership is derived from existing cascade ancestry. Independently
Closing children retain cause/actor/operation, and parents join their current
drain generation outside locks. A failed generation terminates its parent attempt;
only explicit later retry starts fresh child evidence work. Each generation tries
each exact debt once and publishes one immutable terminal result. Confirmed
Released targets never repeat physical cleanup. Unknown/missing work is Incomplete.

Effect construction, poll and Drop are separate contained boundaries. Ready
owners, failure cleanup, receipts, absence and resource facts enter their existing
authoritative owners before Drop. An actually captured Ready Err remains the primary
returned and cached typed failure when future destruction faults; the destructor
fault is independently contained and diagnosed. Ready success followed by a Drop
fault and constructor/poll faults without output remain Uncertain. Outer workers terminalize even when recovery
faults; admitted request results are cached with binding validation, while
preadmission NoRoom remains retriable. Owned drains register before fallible
intent publication. Caller waker destruction is contained in the same boundary: its fault payload
is not handed to the SDK publisher task or runtime for destruction.
Caller cancellation/waker/panic-payload faults do not erase
terminal results. Runtime shutdown and process abort are outside unwind recovery.

| Ordering | Required observable outcome / regression enforcer |
|---|---|
| Ready preparation Rejected+None then parent close | Actual absence/first child cause retained, parent closes; `rejected_startup_without_owner_then_parent_close_settles`. |
| Released+provider Ack then coordinator observation rejects | Physical count one/capacity free, Audit(Rejected), Closing; `released_child_with_rejected_coordinator_observation_is_not_closed`. |
| Actual never-bound absence, acknowledged Closing safety, final Closed store rejects, resume | Honest Store(Rejected), proof survives, explicit recovery closes/reopens; `never_bound_root_terminal_store_rejection_recovers_after_resume`. |
| First Failed audit debt A, later Released debt B | Preserve both exact records; cleanup is not blocked by A; retry A once without re-closing B. `failed_observation_debt_survives_release_and_is_retried_once_per_generation`. |
| Pending -> Failed -> Released, all audits reject | Maximum three immutable physical debts; capacity returns only on actual Released. `three_first_observations_survive_rejected_audits_and_release_advancement`. |
| Failed+provider Ack -> Released+provider Failed | Failure witness cannot acknowledge release; Incomplete despite coordinator Ack. `failed_provider_witness_cannot_acknowledge_release_and_legitimate_improvement_keeps_record`. |
| Legitimate later Released+Ack report | Improve release witness without replacing first observation or physically replaying. `failed_provider_witness_cannot_acknowledge_release_and_legitimate_improvement_keeps_record`; `mixed_close_debt_and_later_release_witness_survive_sqlite_reopen`. |
| Report token presented as Completion / foreign request, cause or operation | StaleOutcome; no coarse after-state authority. `absence_proof_rejects_foreign_request_and_restored_contradictions_without_repair` and contradictory SQLite cases. |
| Closing safety write rejects vs final Closed write rejects | Former prevents Completion; latter allows only honest writer retry/recovery. `rejected_safety_write_blocks_completion_and_final_rejection_retries_only_writer`. |
| Saved absence/mixed outstanding debts, resume | Validate exact correlation, retry retained records without factory/physical replay. Malformed or empty Resource proof with Completion retains its original history but refuses dispatch; derived readiness remains total while inspecting refused history. Structural refusal precedes ancestry-dependent proof/Completion validation, so cyclic history returns its first typed refusal without traversal or repair. Repair of an interrupted cascade occurs only after every retained relationship is accepted. The SQLite codec rejects undecodable shapes but returns decoded refused history for sealed, read-only coordinator inspection; refused resume never audits or persists recovery. Acknowledged Completion requires every lifetime sharing that first close owner to be Closed; a partly Closing group is contradictory, unlike a genuinely independent close owner. `mixed_close_debt_and_later_release_witness_survive_sqlite_reopen`, `restored_completion_cannot_borrow_authority_from_a_nonresource_observation`, `restored_completion_with_empty_resource_proof_is_refused_without_repair`, `cyclic_restored_ancestry_keeps_its_first_refusal_and_returns_with_completion`, `acknowledged_completion_refuses_a_partly_reopened_owned_group_without_repair`, `public_sqlite_refuses_a_partly_closed_completed_cascade_without_rewrite`, `refused_proof_keeps_interrupted_cascade_original_rows_and_no_recovery`, `refused_sqlite_history_remains_readable_without_recovery_writes`; recovery anchor above. |
| Independent child audit held/rejected while parent joins; ancestor closes before descendant end or gate join | Derive the first close owner for generation registration and lookup. Independent child keeps its own operation; cascaded descendant joins the ancestor result and explicitly retries that original operation after failure. The requested descendant’s external-attachment choice cannot skip the ancestor’s physical cleanup. `parent_joins_failed_independent_child_and_preserves_its_first_close_owner`, `cascaded_child_gate_joins_first_owner_failed_generation`, `cascaded_child_close_retries_first_owner_completion_without_physical_replay`, `cascaded_child_external_close_does_not_skip_first_owner_physical_cleanup`. |
| Parent overtakes factory/submit output | No reopening/dispatch; Ready owner/receipt survives before future Drop. Definite startup failure hands installed proof/owner to the registered first-owner drain and removes only its completed preparation flight before joining; there is no local parallel reconciliation or post-terminal startup writer. |
| Owned opening waits for current-main placement, or a draining worker causes another lease attempt, while its lifetime seals | Resolve placement, then ask the same lifetime gate before each lease acquisition. A seal that arrives during placement refuses before any new environment lease; preserve pool selection and refusal audits. `an_owned_opening_sealed_during_placement_does_not_acquire_a_lease` holds the pending-placement ordering. |
| Evidence preparation repeats after a failed record save | Flush retained decisions through the existing save owner before reloading either preparation intent. A still failing or panicking save refuses preparation through the existing storage supervision owner without discarding the observed record; a later retry commits it under its original binding and actor before loading. `evidence_preparation_preserves_retained_refusal_across_failed_save_and_reload` covers both failure and recovery. |
| A refused worker has no runnable provider context | The existing SessionManager preparation owner validates and loads evidence for recording, preserving its saved provider identity and queue. Provider identity transitions, context restoration checks and queue restoration remain on ordinary Agent preparation. Both intents use the same checked storage load, continuation validation and initialization save owner; no alternate loader. |
| Draining-worker refusal precedes another placement wait, seal or preparation failure | Record and acknowledge that refusal through the already opened SessionManager before trying another worker. Retry a retained failed save through the existing session contract; failure is explicit and stops placement. Fallback returns the already recorded refusal without recording it twice. |
| Draining-worker refusal save fails | Retry the retained record through SessionManager before further placement; a still unavailable sink returns Storage and no worker is opened. The actual record store and original actor/worker are checked before a paused next placement is released. |
| Factory claim transferred the exact opening, then that opening confirms failure with holds=false | Preserve that immutable opening identity through the existing preparation transfer. Return rejected startup with the original opening cleanup owner, which joins any acquired environment hold before reporting release; pending or holds=true remains uncertain. The witness consumes the existing opening owner's fact, never an error variant, missing slot, or historical lease. Close retry must preserve first actor/cause, reach durable Closed and release the reserved child capacity. |
| Root resources bind before initial placement; close seals while placement waits; opening completes without acquisition | The root resource owner retains the exact opening's lightweight completion fact. Pending and held completion remain uncertain. No-hold completion can confirm release only after a complete current read through the existing committed lease owner establishes that no lease history exists. Retry preserves the first close actor/cause and durably closes; a later ordinary opening uses a new root. A missing slot or cold read failure alone never confirms release. |
| Root retries after prior acquisition, or a later failed/reopened attempt | Inspect the current opening first and the committed held lease next. An earlier no-hold receipt cannot supersede a newer pending/held opening or any persisted lease history. Refused history also stays uncertain rather than erasing an older attachment. Successful openings do not retain their live Slot through the resource adapter. After acknowledged resource observation, restart consumes the coordinator's persisted release; before that observation absent live evidence stays uncertain. |
| Root has a no-hold receipt, but committed read fails, is partial, or is stale | Keep Closing/Incomplete; only a later complete current read may combine with that exact receipt. `a_root_nonacquisition_receipt_cannot_replace_a_failed_history_read` crosses all three and preserves the first actor on recovery. |
| Environment grants before SDK preparation; initialization save rejects before commit or commits with a lost acknowledgement | The opening retains the actual environment lease cleanup owner before preparation. Provider non-ownership is a separate fact; it cannot release the environment grant. Root and child cleanup join that same owner's bounded End and consume its actual acknowledgement. The original preparation failure remains the operation result. |
| End remains pending or its wait expires | Retain the actual hold and lease identity for retry; keep ownership Closing and child capacity reserved. Drop/abandonment, an empty stream, and `holds:false` from SDK provider preparation prove no environment release. Do not duplicate End delivery or weaken the existing cleanup bound. |
| Normal child-preparation fixture teardown after capacity is reused | Retire the service while the mock transport can still acknowledge End, then cut that transport. Keep the strong retirement result and observe three End requests: the failed child, root and reused child. Request count alone is not acknowledgement or persistence evidence. `granted_child_preparation_failure` retains both rejected-write and lost-ACK variants; deliberate connection-loss tests remain separate. |
| An earlier root opening proved no acquisition, then a later opening fails after a remote grant | Keep the later failed Slot until its actual environment release is acknowledged. Root and child use the same resource adapter; close consumes the current opening owner before historical absence. Retire only that exact failed Slot after confirmed release. The earlier receipt cannot hide the newer unrecorded hold. |
| Environment End construction or polling panics during failed preparation | Preserve the original preparation error and retain cleanup ownership as unanswered; bounded later cleanup may join/retry the same hold. Publish completion without inventing physical release. |
| Ordinary stop/retirement reaches an unanswered environment release | LiveLease reports typed cleanup uncertainty alongside independent operation/storage errors. A failed preparation joins its retained environment owner; no stop retires that Slot or reports no remaining resources from the SDK provider fact alone. |
| End acknowledges after failed preparation | Publish the actual physical release through the existing resource owner; preserve the first close cause/actor and independent storage/audit failures. Retry may close durably and reuse capacity; successful live preparation transfers the hold to the existing live-lease owner without retaining the Slot. |
| SDK attachment callback precedes the registered resource owner's close result | The registered owner alone publishes lifetime-wide physical release. SDK attachment completion is a nonblocking handoff, not a second resource report; the owner's close consumes the SDK result plus environment acknowledgement and independent failures. |
| SDK close/disposal started an external root drain | Attachment-phase completion relinquishes only that first owner's external-root exclusion and wakes its existing drain. Never await the resource close from its own callback or clear an ancestor's external phase from a descendant callback. |
| Factory still owns preparation/transfer when an attachment callback arrives | The gate is resource-owned before the factory receives it. The existing flight exclusion remains until the actual returned owner or typed absence is installed; no callback can release capacity before that transfer. |
| A new bare SDK root, later resource binding, and restored missing owners | A new bare root starts attachment-owned. Successful resource binding changes that existing gate to resource-owned under the same admission scope as callback publication. Child and restored gates start resource-owned; a missing restored capability is uncertainty, not attachment-only authority. |
| Delayed callback from a replaced gate or an earlier attachment | A replaced gate has no observation authority. An earlier attachment on a resource-owned lifetime cannot publish physical release or replace the actual current resource owner; it only notifies the same first-close drain. |
| Live provider close succeeds while its environment End is unanswered | The existing live-lease owner publishes its combined physical observation separately from the close result. Successful provider cleanup cannot acknowledge remote physical release. Retry joins the same hold and preserves first cause/actor; `a_live_root_waits_for_its_environment_release` covers this ordering. |
| Physical release is confirmed but the registered resource owner still reports failed or pending evidence | Keep the physical fact monotone and retry that same owner once in a later explicit drain generation. Its retained release receipt prevents duplicate physical effects. Coordinator-only observation audit debt retries its audit writer without calling the resource owner again; an attachment callback cannot acknowledge either owner on its behalf. |
| Real Agent host end or disposal seals a live root or child while remote End is withheld | Its attachment callback hands off only that lifetime's external phase. The gateway's actual lease owner keeps Closing until End acknowledgement, with first cause/actor and once-only provider/End effects; child capacity remains reserved. |
| SDK cleanup audit fails or gateway lease-close save rejects, including commit with lost ACK | Remote release and attachment callbacks cannot acknowledge independent evidence. Keep physical Released and the first close; retry an available retained writer through its actual owner without another End. Unacknowledged SDK audit stays incomplete across restart until that owner supplies acknowledgement. |
| Automatic End, parking, desktop or pending-mode close confirms physical release while an owned close record save fails | The current Slot retains the exact Agent/SessionManager until its whole close acknowledges evidence; physical release cannot substitute a cold owner. Both immediate and upload-handoff retirement consult this same rule. A resource close that actually acknowledges all evidence retires that exact Slot. Unowned attachment release/reopen keeps its established contract. |
| A durable deletion intent hands cleanup into history erasure after physical confirmation but unsaved history | Only that explicit erasure handoff may relinquish the history writer before its records save. Ownership remains incomplete while the tombstone is not erased; actual erasure acknowledgement, not intent or a missing Slot, lets the deletion resource owner acknowledge release. |
| Public stop waits on unanswered preparation End under the same original per-owner stop budget | Its inner owner may answer CleanupUncertain, or the outer public wait may answer Deadline while supervised cleanup continues. Both are uncertain responses: assert the actual remote hold and retained Slot, then actual End acknowledgement and eventual exact Slot retirement. Neither error establishes release, and neither budget is extended. |
| Concurrent End joiners | The caller's existing cleanup budget includes waiting for the shared release owner. Only a confirmed answer is cached; unanswered waits retain the hold and identity, and the SSH owner retains once-only End delivery. |
| Process loss before an unrecorded grant's release observation is durable | Restored missing cleanup capabilities stay uncertain and reserve capacity. No receipt is reconstructed from missing lease history. After an acknowledged resource observation is persisted, existing coordinator restoration owns completion without a physical replay. |
| Initial publication fails before factory with concurrent bind | Live flight and same graph scope validate/install exclusion; persist the newly installed proof in Closing before returning the immutable failure; no restored inference. `eligible_store_rejection_keeps_live_flight_until_durable_absence_excludes_binding` checks concurrent live and restored bind exclusion; `row_38_publication_error_matrix_seals_actual_gate_preserves_owner_receipt_and_restore` checks retained actual exclusion. |
| Constructor/poll panic; Ready then Drop panic; recovery faults | Captured Ready Err preserves its primary failure; absent output or Ready Ok plus Drop fault gives cached typed uncertainty; retain observed owner/receipt/report, no inferred release. `ready_factory_outputs_survive_effect_future_drop`, `ready_submit_rejection_survives_future_drop_and_is_cached`, `ready_audit_rejection_survives_future_drop`, `ready_store_rejection_survives_future_drop`, submit/resource transfer tests, `audit_constructor_poll_and_ready_drop_preserve_exact_observation_authority`, `store_constructor_poll_and_ready_drop_keep_completion_and_writer_only_retry`, `recovery_audit_fault_does_not_strand_original_publication_failure`, `escaping_ready_handle_drop_and_recovery_fault_still_publish_cached_terminal_result`. |
| Two close waiters/caller loss/waker or payload faults | All existing waiters settle same immutable result; later explicit retry differs without rewriting. `joined_close_waiters_keep_failed_generation_after_successful_retry_and_caller_loss`; `released_ready_drop_preserves_failed_old_waiter_after_successful_retry`; `panicking_caller_waker_and_payload_do_not_strand_other_close_waiters`; `panicking_caller_waker_drop_does_not_strand_registered_close_waiters` observes destruction in the SDK publisher task and prevents secondary payload destruction. |
| NoRoom then capacity available; identical/conflicting admitted retry | Nonadmitted retry can run; admitted retry returns cached result; changed binding conflicts. `no_room_request_can_admit_after_another_child_releases_capacity`; `dropped_spawn_caller_and_two_joiners_receive_one_cached_factory_failure`. |
| Concurrent intent publication and terminal store rejection | Registered generation owns intent persistence before cleanup; no later independent intent writer publishes Closed after that generation's final refusal. |
| End/host/root/disposal intent audit/store fault | Seal and owned drain precede fault; cleanup still executes under supervision. |
| Owned physical close calls real Agent close, which reports attachment progress | A bare attachment owner publishes its actual fact; a resource-owned gate hands back its external phase and notifies the registered owner without waiting for that same generation; explicit public/gate joins retain typed results. `row_34_factory_gate_installs_on_real_agent_and_shared_close_refuses_attachment`, `row_35_failed_factory_revokes_stale_real_agent_attachment_authority`. |
| SDK-issued participation gate joins a pending owned generation with a faulting caller waker | `join_descendants` registers notification through the common caller-waker owner; observation and Completion publication retain their outcomes when the caller's last waker destructor faults. The SDK forgets that destructor's fault payload; retrying the faulty wake is not promised. `panicking_gate_join_waker_drop_is_contained_in_owned_publisher`. |

Current ownership JSON requires typed settlement proof and explicit Completion.
Proofless old settlement bodies return PortFailure::Rejected (Store(Rejected) on
resume), unchanged on disk. No migration, defaults-to-Ack, dual reader, schema
version bump or compatibility aliases. SQLite remains user_version=1. Valid
no-settlement bodies depend on the current DTO's required shape, tested directly. All-null Resource proof is refused despite matching Pending summary by `empty_resource_proof_is_rejected_unchanged_with_matching_pending_summary`; `private_child_completion_is_excluded_while_eligible_neighbor_completion_remains` enforces Completion projection alongside its exact eligible control.

### Cloud checks and supported environments

Portable fixture inspection runs on bare Node 24, without `node_modules`, provider
installation or account credentials. Rust ownership/storage and gateway contract
tests run with the repository's Rust toolchain on Linux, macOS and Windows using
controlled providers. Physical subprocess/ACP cascade and the Nessa MCP tool
milestone initially target Linux and macOS; `check-mcp.mjs` explicitly skips
Windows native supervision. A portable test pass is not a Windows tool-support
claim. Chromium and WebKit checks require installed Playwright browsers and the
repository frontend dependencies; Linux cloud workers use a display/virtual
display as required by the runner. Native macOS WKWebView and live account-bound
provider checks remain separate evidence, with exclusions recorded on the slice.

Run from the checkout root. The fixture commands above are independent of the
runtime; the commands below are current entry points for the corresponding
slices, not claims that their proposed subagent cases exist yet:

```sh
# A/B: lint before tests; documentation links and domain coverage remain gates.
cargo fmt --all -- --check
cargo clippy -p nessa-sdk --all-targets -- -D warnings
cargo test -p nessa-sdk
node scripts/check-sdk-docs.mjs
bash scripts/check-sdk-domain-coverage.sh

# C/D: CI package selection also checks unified dependency features.
cargo clippy -p nessa-local-storage -p nessa-auth -p nessa-server -p nessa-protocol -p nessa-client-core -p nessa-sdk --all-targets -- -D warnings
node scripts/cargo-test-parallel.mjs --concurrency 2 -- -p nessa-local-storage -p nessa-auth -p nessa-server -p nessa-protocol -p nessa-client-core -p nessa-sdk
pnpm protocol:check
pnpm client:typecheck
pnpm client:test

# E: Linux/macOS process boundary. F and wire/client changes use frontend checks.
node scripts/check-mcp.mjs
pnpm frontend:check
pnpm test:e2e:scripted -- --mode prod --evidence /tmp/subagents-scripted
```

The coverage command needs `cargo-llvm-cov`/LLVM tools as in the existing CI job;
the pnpm commands need the locked dependencies and configured UI checkout. Add
the new deterministic cases to these owning suites and the subagent scenario to
the existing scripted aggregate. A command that skips its required environment
is reported as unverified. Do not require cloud workers to run live capture or
install signed-in provider harnesses to validate the runtime contract.

Each slice handoff records its base/head, owned paths, table rows with actual test
names, commands/environment/results and remaining capability exclusions. The
review uses the canonical [local gate](../../../CODING_STANDARDS.md#local-code-review-gate).
Update SDK guides/module maps and product/desktop maps as their implementations
land. The plan PR itself changes no runtime authority and advertises no new live
capability.

## Completion and scope limits

The first working runtime milestone is a parent that starts ordinary children
under its effective approval configuration, exposes real histories/outcomes and
closes the complete owned tree. Durable retries and recovery preserve ownership.
It completes A–F: a trusted tool can create and observe a child, the live read-only
desktop shows its ordinary history and reviews, and parent close drains siblings,
grandchildren and in-flight constructors. The state-table tests assigned to those
slices, reload/failure cases and gateway-backed evidence accompany the desktop
cases. Every shipped binding declares exact inherited-mode support and proves
physical tree cleanup; an unsupported binding returns the typed refusal.

Detached children, reparenting, live tree-wide policy changes, copied approval
grants, opaque provider-context cloning and universal control of provider-native
subagents are outside the first implementation. Numerical defaults for new tree
limits are selected and published by the runtime slice.

A sample panel is a valid UI slice; it does not complete runtime subagents. This
proposed design and named regression cases are not implementation evidence.


### Cycle 5: the close transaction retains its report

Explicit owner direction continues the bounded cleanup correction after the
cycle4 review; it does not reset prior review history. The supervised Agent
close transaction owns both its actual CleanupReport and pending-scheduling
save/audit result. AgentCloseReport publishes those immutable facts from the
same transaction for Final and Suspend; existing close/suspend project its
result. No second cleanup or last-generation lookup is introduced.

| Ordering/fact | Required behavior and owning regression |
| --- | --- |
| ByAgentClose confirms physical release but audit fails | LiveLease consumes actual typed resources, records release and retains audit failure; unchanged `data_missing_needs_released_resources_as_well_as_missing_data`. |
| ByAgentClose returns Deadline or CleanupUncertain | Preserve that one original failure; there is no independent environment uncertainty. Existing deletion/desktop-close regressions retain exact error assertions. |
| SDK reports ReleasePending | Preserve the complete report, executable-use retry owner and independent fields. Physical outcome alone does not establish whole release; close-report matrix exercises both modes. `remote_ack_cannot_release_the_sdk_executable_use_owner` reproduces false graph Released at10991ad3 and requires original Slot/SDK owner retention until its real retry acknowledges. |
| Remote End goes unanswered | Retain actual owner and Interrupted cause/order under the original bound; observe committed history without taking its writer. Revocation/expiry/lost controls then supply real ACK and verify once-only retirement. |
| Actual remote End confirms cleanup | Its physical answer is recorded independently; cycle6 below requires the actual SDK owner to reconcile whole release. ReleasePending and audit/scheduling/completion failures remain independent obligations. No diagnostic-based physical exemption. |
| Concurrent callers, cancellation or replacement attachment | Each report comes from its supervised transaction and lifecycle attempt; never read a previous generation's report or start another cleanup owner. |
| A direct root lifetime close meets earlier owed history | The real SQLite/SIGKILL probe `direct_root_close_declines_preexisting_owed_history_and_its_unfinished_mark` reproduces missed decline at10991ad3. Resource cleanup joins existing stopping with HoldSlot, preserving first actor, historical decline and unfinished-mark acknowledgement before exact retirement. |

### Cycle 6: acknowledge each existing owner

Explicit owner direction continues the bounded correction after cycle5's two
P2 findings; all prior review caps and failure receipts remain recorded. Both
failures were reproduced against unchanged production at a6fbbb68: a rejected
historical Declined audit still returned successful root close, and a real
hosted ACP executable-use guard remained admitted after remote End while the
graph-facing close returned success.

The SDK's existing session writer now retains the original decline preparation
before applying NotResumed. That preparation is acknowledged first; its terminal
edge and audit then keep the existing independent failure contract. No new
scheduler, cleanup registry or execution owner is added. The SDK rejoins pending
receipts even when no work is owed. The durable audit adapter uses create-only
publication and exact canonical semantic input comparison for the stable
(session, execution, Declined) identity. Retrying reuses the original metadata
and syncs the winning file and directory; uncertainty is never inferred away
from matching visible bytes alone. An older NotResumed record without this
preparation does not prove audit delivery; this change claims no historical
namespace migration or repair of previously untracked evidence.

| Ordering | Required result and owner |
| --- | --- |
| Preparation rejects or loses its ACK | Retain original actor locally; do not apply the terminal edge or publish an orphan audit. Retry the same session writer; restored committed preparation owns the same decision. |
| Prepared intent acknowledged, terminal save fails | Keep NotResumed locally and attempt its audit independently as before. The original actor is already durable; a later actual writer ACK can repair scheduling debt. |
| Audit rejects, times out, or commits then loses ACK | Physical cleanup continues, evidence remains incomplete and the exact Slot/writer stays available. Empty owed history cannot acknowledge the decision. Idempotent delivery rejoins the same original record. |
| Audit succeeds, acknowledgement save fails | Keep audit and storage status distinct; a later flush persists the receipt without another decision or reattribution. |
| Caller loss or concurrent different callers | The supervised decision and the existing writer keep the first preparation; later callers join it. An audit identity conflict cannot overwrite original evidence. |
| Restart after preparation, terminal edge, or audit | Reconstruct the original input/actor/cause from validated history and preparation, retry its audit receipt, and persist acknowledgement before clearing the unfinished mark. No turn or tool is replayed. |
| Remote Stop lacks ACK; actual End confirms physical release | Record true remote physical release, then rejoin the same SDK close owner within End's remaining deadline. Unconfirmed may still contain a real executable-use guard; a derived report is not its release authority. |
| End/account is acknowledged and the old SSH connection disappears | This lease shares its actual audited physical receipt with its existing harness controls. SDK cleanup can join it without another network reply, then explicitly release its own executable-use guard. There is no global receipt cache or second cleanup owner. |
| SDK guard release rejects after remote End | Preserve ReleasePending and independent evidence failures; retain exact Slot/writer and graph uncertainty until that SDK owner acknowledges. Remote End remains once-only. |
| Reconciliation sees later independent failures | Preserve initial and new audit/scheduling/completion failures, without duplicating identical cached diagnostics. Final/Suspend retain their original intent and actor. |
| Unfinished mark clear rejects or loses ACK | Return its failure and retain the owner; a completed physical close does not acknowledge a failed metadata write. |


Cycle6 cold recovery controls extend the restart row: the original `Resources`
adapter retains a prepared SDK history writer without starting an attachment.
It joins the durable unfinished-mark owner directly; the startup retry index is
only a live hint and may not yet contain the restored mark. A released physical
observation with pending resource evidence remains a graph cleanup target, so a
vacant restored adapter may rebind for that obligation. Fully acknowledged
release, absence, Closed, existing ownership and factory flights keep their
transfer refusals. The process-loss regression covers preparation, audit
rejection and committed/lost ACK; independent rejected/lost mark-clear ACKs;
and an unconfirmed old lease that stays Closing despite acknowledged decline.
A positive whole-close case requires an actual pre-crash End receipt. Process
loss or `NotHeld` is insufficient.

Restoration uses `OwnershipCoordinator::restore_closing_resources`, explicitly
scoped to graph-selected Closing cleanup targets and the existing resource slot.
Ordinary `bind_resources` and `participation` continue refusing physical release;
the two original refusal regressions stay unchanged. The explicit route grants
no attachment authority or capacity reservation and refuses an occupied owner.
`restored_evidence_owner_uses_existing_slot_without_reopening_admission_or_capacity`
checks that boundary and acknowledged close, alongside the native crash matrix.

## Explicit cycle7: independent cold evidence

Historical design: cycle8 qualification below replaces the close-operation scope
and acquired-only guard after the unchanged native tests falsified those rules.
Cycle7 source and failure receipts remain preserved with their original meaning.

The owner approved the correction after f70aaa80's unchanged native regression
restored an independent SDK audit failure as Closed. Prior caps and source-specific
failures remain recorded. Physical End and a successful decline are insufficient
acknowledgements of the SDK's separate cleanup/cancellation obligations.

The actual SDK close owner now publishes `SdkCleanupAcknowledged` through its
existing session/lease writer, scoped to the exact current lease, target lifetime
and first `CloseOperationId`. The current gate supplies that immutable scope;
actors and process-local generation counters are not identities. A newly prepared
unattached Agent cannot produce this fact: only actual acquired cleanup ownership,
confirmed resources, acknowledged cleanup audit/completion, and retained cancelled
input audit acknowledgements qualify. The proof and pending cancellation history
publish through the same atomic writer; rejected or lost write ACK stays owned.
Cold recovery consumes only certified committed proof for its exact scope.

| Ordering | Required result |
| --- | --- |
| SDK audit/completion/cancelled-input audit fails | No SDK proof; retained real report remains observable even when pending work is empty. |
| SDK proof write rejects or commits/lost ACK | Retain the fact under the same writer; only actual publication ACK/certified committed read establishes it. |
| SDK ACK succeeds, decline blocks or rejects | SDK phase stays independent; retain original decline preparation/audit actor. |
| Decline ACK succeeds, SDK ACK is absent | Remain Closing, including after restart; do not clear its unfinished mark. |
| Wrong lease/target/operation or stale gate | No matching SDK acknowledgement. |
| Both evidence ACKs exist, physical End is unknown | Remain Closing. |
| Missing Slot or definitively failed opening | Use the same cold evidence join; physical release alone cannot retire a pending evidence owner. |

Gateway stopping captures owed identities before SDK cleanup, joins SDK cleanup,
then declines those exact identities even after an SDK error. SDK close publishes
its actual non-decline proof before joining prepared declines. This avoids a
terminal-save pause holding the writer needed by an earlier independent proof.
`AgentCloseReport` retains decline evidence separately from scheduling and cleanup;
its public result preserves the combined failures. The native process-loss matrix
adds the independent SDK-audit-plus-decline case and real lost-End-ACK control.

## Explicit cycle8: acknowledged cancellation delivery

Parent explicitly approved the cancellation acknowledged/idempotent receipt contract correction after the cdcc0c38 regression. This is owner direction, not a review-cap reset; all cycle1-7 findings and source-specific evidence remain. No push, merge, upload or denied browser retry.

Existing SDK session/history writer owns prepared cancellation delivery and its ACK; existing execution audit owns idempotent publication. No independent cleanup owner or blanket replay. The original successor audit-failure final close success assertion remains unchanged. Only cancellation receipts explicitly prepared in current history may be retried; legacy arbitrary audit events are not replayed. Audit identities use local session plus accepted execution identity, and exact semantic payload equality; new attempts acknowledge the existing winner and preserve its first metadata.

| Event/order | Authority and result | Required control |
| --- | --- | --- |
| First queued cancellation | Save exact original event before audit; necessary cancellation/receipt cleanup still proceeds on failed preparation | preparation reject, no early audit |
| Preparation saved; sink rejects | Receipt remains unacknowledged after Pending removal; independent physical cleanup continues | rejected cancellation then close |
| Sink commits; ACK lost | Same prepared input retries idempotently; ACK only after winner sync | late ACK and exact payload |
| Audit ACK, ACK-history save rejects | Same manager retains ACK; flush retry does not redeliver | writer failure and retry |
| Process loss after preparation or publication | Restore same session/execution decision and original initiator; only existing owner publishes/ACKs | cold restart |
| New close after earlier failure | Explicit receipt join attempts original input; success discharges that obligation; failure remains visible | unchanged successor test; repeated rejection |
| Unprepared historical event or conflicting payload | No replay or overwrite; fail typed validation | conflict/unknown control |
| SDK resource cleanup ACK, cancellation audit missing | Persist resource owner's real proof; whole close still requires independent cancellation ACK and decline ACK | combined failure/restart |
| Cancellation ACK succeeds, SDK cleanup proof missing | Whole close remains Closing | original SDK audit-failure assertion |
| Physical unknown, all evidence ACKs | Whole close remains Closing | native lost-End-ACK matrix |

Retain real provider cleanup proof independently of cancellation proof so a cold receipt join cannot fabricate SDK resource release or permanently lose a genuine resource ACK. Whole-close consumers require both. Preparation/application/ACK validation and exact roundtrip/atomic rollback belong to session records; orchestration consumes those facts and the audit port, never recreates a policy.

### Cycle8 qualification orderings

The 38584f0c run preserved fourteen cycle7 proof-gating regressions and found
three first-close audit-deadline regressions. The four earlier external/disposal
pre-End ordering regressions passed. The same approved bounded scope continues;
no assertion, deadline, concurrency or review cap is relaxed.

| Ordering | Existing owner and required result |
| --- | --- |
| Close overlaps the first cancellation audit | Capture retries only at an idle scheduler boundary. Join the original unanswered receipt, reporting its failure without another audit attempt in that close. A later explicit command can retry the exact prepared input. |
| SDK cleanup completes before graph close begins | Resource proof names the minted lifetime and current lease; it is independent of a later graph close operation. It cannot acknowledge another lease or lifetime. |
| SDK was prepared but no provider was opened | The actual installed lifetime gate may publish confirmed no-resource cleanup. A newly prepared cold history writer has no installed gate and cannot fabricate this proof. |
| SDK closes after the latest lease was refused before attachment | The refusal remains a refusal: no issued lease exists to acknowledge. SDK close records no `SdkCleanupAcknowledged`; environment allocation/release uncertainty remains with the opening owner. |
| Refusal persistence is still pending when SDK closes | Flush the original decision through the existing writer. Preserve a failed save and its pending evidence; retry may persist the refusal but adds no issued-lease acknowledgement. |
| SDK closes with unreadable latest lease evidence | Refuse the SDK acknowledgement as corrupt evidence; do not treat unknown history as a refused or absent lease. |
| Opening completes without ever starting SDK attachment | Exact opening owner plus its actual environment release and correlated current lease establish non-acquisition. Failed history reads or a later different lease cannot use that receipt. |
| SDK cleanup audit fails | No SDK resource proof, including after successful environment End or cancellation/decline audit repair. |

| SDK proof and lease-finalization writes both fail | The existing typed cleanup-result projection follows nested StorageDuringClose wrappers to their actual cleanup outcome. Both original errors stay returned. Audit, deadline, and pending-resource failures do not become confirmed cleanup. Normal owned close retains the writer; explicit deletion hands it to erasure and waits for its acknowledgement. |

The opening records attachment ownership before SDK authorization can produce
an independent audit obligation, including when provider startup is delayed.

### Actual cleanup receipt required at diagnostic projections

The unchanged-production counterfactual at dc40e7f8 returned confirmed cleanup
from a StorageDuringClose diagnostic stored inside ReleasePending or Unconfirmed.
The SDK report itself correctly retained ownership. The gateway projection must
therefore consume the exact Slot/LiveLease owner's independent resource receipt.
Neither an inner Ok diagnostic nor several storage wrappers can provide it.
Normal owned close still retains evidence writers, and explicit erasure still
waits for its own acknowledgement. All original error objects remain returned.

| Ordering | Required result |
| --- | --- |
| Actual SDK/environment resources confirmed; only record writes failed | Preserve nested storage errors and their ordinary typed result; permit only the existing handoff rules. |
| ReleasePending/Unconfirmed carries a storage-close diagnostic with an inner Ok | No resource confirmation, upload handoff or mode/deletion release from that diagnostic. |
| Slot replaced while a close waits | Read only the captured original Slot's lease receipt. |

### Cycle9: acquisition proof retirement and joined decline observations

Explicit owner direction continues the bounded correction after cycle8's completed
review; prior caps, failures and source-specific receipts remain retained. The
85697c4f production code reproduced both failures with test-only additions. This
is not evidence of a stock gateway false-Closed command sequence.

The session lease fold owns durable SDK proof ordering. Before a later provider
acquisition or its Started audit effect, the actual attachment owner saves a
retirement of any prior lifetime proof and joins that write's acknowledgement.
Missing proof already means unknown. Rejected or lost save acknowledgement
prevents those effects and remains under the same writer. The lifecycle's
existing resource-transition lock orders this retirement against proof publication;
publication also checks the original close ticket's provider generation. Thus an
old close cannot certify a replacement acquisition. These process-local ticket
generations fence live publication only; they are not durable identities. The
durable ordering is in the existing lease stream, under the exact lease/lifetime.
The fold alone validates lease identity; consumers use that published invariant.

The prepared-decline owner retains one in-flight result per execution decision.
Concurrent callers join that supervised result, including its original deadline,
actor, rejected write and failed audit. Completion retires the in-flight join;
only a later explicit call may retry a terminal failure. Durable preparation and
its real audit/history acknowledgements remain separate. No second cleanup owner
or replay exemption is introduced.

| Ordering | Required result / regression |
| --- | --- |
| Successful SDK close then same-lease actual reattachment | Earlier proof retired before effects; original reopening remains allowed; next actual cleanup can certify again |
| Proof retirement save rejects or reply is lost | No provider open or Started audit; retain writer debt; restart cannot accept stale proof after a new acquisition |
| First close publishes while new start races | Resource-transition ordering plus original ticket generation prevents a late old ACK from certifying replacement |
| Process loss after acknowledged retirement, before/after provider open | Cold proof is unknown until actual new cleanup ACK |
| Concurrent decline while first audit is held | Join first observation/result; no second sink entry or new deadline |
| First decline audit or ACK save fails | All current joiners observe the same failure; later explicit retry keeps original preparation/actor |
| Decline caller is lost, or joined task panics | Existing supervised owner retains progress; join registration is retired on owner drop without leaking an entry |

The original cycle8 failed assertions are retained unchanged. Positive controls,
ordering/storage-fault controls, mutation evidence and a fresh scoped independent
review qualify the resulting source; unavailable Windows/WebKit/browser gates
remain open and are not substituted by Linux focused passes.

Cycle9's first expanded library selection retained an original restore/close
failure: using the provider-preparation pause for the earlier proof-retirement
transition moved the controlled close before rearming. The lifecycle now has one
shared generation/resource fence, with the original provider-preparation pause
still at the actual provider I/O boundary. `close_during_restore_cleans_the_rearmed_attachment`
keeps its original close-count, cause, uncertainty and two-second assertions.
Close between acknowledged proof retirement and provider preparation may refuse
startup; close after preparation's admitted boundary joins its actual rearmed owner.

### Cycle9 CI follower retry ordering

The unchanged follower reproduced subscription_duplicate for views, lists and
committed events after a transient first admission failure, then a successful
retry: catch marked the handle lost, but success did not retire that flag. The
next loop asked for the same still-live target again. This is a confirmed harness
bookkeeping defect matching CI's signature, not proof it is the sole stress cause.

| Ordering | Required result |
| --- | --- |
| Transient refusal then current successful open | Publish the actual handle and clear lost together; no duplicate next-loop admission |
| End before subscribe answer | Preserve end classification and close returned stale handle; no success flag overwrites its end |
| Stale end after replacement | Original attempt token cannot retire the replacement or its applied cursor |

The existing Follower.open owns this classification for all three stream kinds;
no refusal exemption, retry budget or server capacity change is introduced. The
CI audit fixtures separately construct private parents through the existing
local-storage owner; production directory checks and canonical umask022 stay.

`cycle9_cleanup_proof_writer_precedes_replacement_retirement` holds an admitted
proof write, starts the actual replacement and directly polls the current
resource transition before releasing the first writer. Both owners settle before
the captured pending result is asserted. It enforces the resource-fence ordering
independently of the stale-ticket generation check, without scheduling sleeps.

Cycle9 retained a surviving removal of the SDK audit-ACK condition: the historical
gateway restart test stayed Closing and therefore did not distinguish that
producer condition from other independent obligations in its path. It is not
mutation credit and is not a clean qualification. The SDK same-lease control now
also observes the actual durable SDK fact directly after a real confirmed
provider cleanup with a failed audit ACK. The original gateway assertions remain
unchanged; no stock gateway false-Closed execution is inferred from the survivor.


### Cycle10: mandatory attachment evidence retires earlier SDK proof

Explicit owner direction authorizes this bounded correction after cycle9's fresh
review reproduced the authorization-abandonment P2. It does not reset prior caps.
The original cec42484 failing probe, two-versus-one provider-close full-suite
receipt and isolated pass remain retained. No stock gateway false-close is proven.

Lifecycle keeps the same SessionManager behind a shared reference: it retains the
existing writer, not a second cleanup owner. Its resource-transition fence orders
proof retirement and old proof publication. Every new mandatory pre-acquisition
attachment audit (Started, AuthorizationAbandoned, Authorized-close) joins the
same writer's retirement before audit/provider effects. The fence is released
before waiting for audit acknowledgement, so physical cleanup can progress while
its independent audit is unanswered. Close tickets capture attachment as well as
provider generation; a no-acquisition obligation advances attachment generation
and fences an older ticket even though provider generation is unchanged.

| Ordering | Required existing-owner result | Regression |
| --- | --- | --- |
| Prior SDK ACK, authorization abandoned, audit succeeds | Join retirement before audit; actual later close can certify the new acknowledged evidence | abandonment positive counterpart |
| Prior SDK ACK, abandonment audit rejects | Live report retains audit failure and committed SDK predicate remains false | unchanged review probe |
| Prior SDK ACK, close consumes Authorized token | Same retirement-before-audit rule, original actor, no provider acquisition | Authorized-close positive/rejection controls |
| Old proof already writing when no-acquisition evidence begins | Same fence lets original writer finish, then retirement wins before new audit | held writer/evidence boundary |
| Old ticket publishes after abandonment or Authorized-close began | Attachment generation mismatch refuses before writer callback | late old-ticket control |
| Retirement write rejects or ACK is lost | No audit/provider effect before retirement ACK; retain the original writer result for actual close/retry | storage-fault controls |
| Abandonment/Authorized-close audit waits | Physical cleanup remains independent; whole proof waits for the real audit receipt | paused audit control |
| Full suite observes extra provider close after late End ACK and new public close | Trace original/new provider and lease identity; preserve one-close guarantee for original owner; no classification from isolated pass | concurrent identity/order reproduction |

The provider-close failure is a separate unresolved causal result. No assertion,
deadline, concurrency, policy, physical-release fact or audit error is waived.


Cycle10's first fresh review was executed against unchanged ed7acd56: fifteen
construction/poll/drop retirement-save probes failed. Five Started probes also
failed against pre-cycle10 cec42484. Abandonment remained Waiting; Started
remained Starting; Authorized-close reported the audit failure but lost its
attributed evidence failure. This is one confirmed containment P2, with the
Started exposure pre-existing and the two no-acquisition routes newly exposed.
The same bounded correction continues; previous caps and failed receipts remain.

| Additional ordering | Existing owner and required result | Regression |
| --- | --- | --- |
| Retirement save construction/poll/drop panics, before commit | SessionManager's existing catch_storage_operation contains the same save under its retained Evidence lock/binding; lifecycle publishes terminal failure and retains the actual evidence failure | cleanup_proof_panics construction/before-commit matrix |
| Retirement save poll/drop panics after commit | Keep the committed retirement fact distinct from the missing ACK; retain the writer plan and actual failure; no fabricated success or replacement cleanup owner | cleanup_proof_panics after-commit matrix |

Contain only the retirement transaction through the already shared storage
operation helper; do not rewrite every save or introduce a second supervisor.


The bounded two-binary/two-thread diagnostic reproduced the shared expiry
helper's aggregate two-versus-one failure in its first round on ed7acd56. The
actual backend UUIDs prove two distinct instances, each closed once: the original
by environment_expired, the replacement by repeat-after-ack. The provider session
ID was restored and equal, so it cannot identify the resource instance. Original
lease Ends remain unanswered then ACK; the replacement lease has its own End.
The original historical revocation receipt lacked backend IDs; this does not
establish historical equivalence. Both raw failures and isolated/full passes stay.

| Fixture ordering | Required assertion and enforcer |
| --- | --- |
| Late End ACK before replacement opening | Keep the original aggregate close_calls == 1 assertion and original lease/actor/End identity checks |
| Later public close cancels before provider acquisition | The original backend is present and closed exactly once; no replacement backend is invented |
| Later public close acquires a replacement backend | Original and replacement backend UUIDs are distinct and each has exactly one cleanup acknowledgement |
| Duplicate original close, missing replacement close, or unrelated close | The same per-instance oracle rejects it even when the aggregate total is two |

Only the test oracle changes: use the UUID minted at each actual backend open,
verify the original remains represented, IDs are unique, every acquired backend
is closed exactly once, and the global call trace agrees. No production close,
errors, capacity, concurrency or deadlines change.

### Owner-directed bare SDK root release correction

The unchanged-production public SDK probe on20c394ae reproduced a bare root
reaching Closed while ReleasePending retained its executable-use owner. This
mapping also exists in integrated main202251f2; no historical gateway or child
capacity failure is inferred. Explicit owner direction authorizes this separate
bounded local correction/review cycle, preserving all earlier rounds and receipts.
Frozen29688b46 is retained independently; its original failure probe is unchanged.

The existing lifecycle producer supplies whole-resource confirmation to the same
gate, independently of audit acknowledgement. Presence of a physical process
outcome is a weaker fact and cannot stand for executable-use release. No second
cleanup owner, diagnostic exemption, new state or retry budget is introduced.

| Ordering | Required result and enforcer |
| --- | --- |
| Bare sealed root reports physical process exit but ReleasePending | Keep Closing, the exact scope and actual provider owner; the original public regression preserves its captured-state assertion |
| Same backend retry waits for its actual release receipt | No graph release while held; ACK then confirms whole cleanup in Final/Suspend, forced/unforced matrix |
| Resource ACK succeeds while audit remains failed | Keep the independent audit failure and root Closing; the eight-case receipt matrix checks both facts |
| Unconfirmed diagnostic embeds a successful close outcome | No whole release from diagnostic text or inner result; typed diagnostic control |
| Ordinary unsealed suspend | Root remains Open until explicitly sealed; ordinary-suspend control |
| Registered resource owner, disposal or descendants | Existing owner and nonblocking phase handoff remain unchanged; existing authority and real-Agent disposal/descendant controls remain required |

The enforcers above live in conformance/close_reports/owned_root.rs. All original
two-second workflow bounds remain unchanged. The frozen source and all failed
receipts remain preserved; this is not a review-cap reset or a merge-readiness claim.
