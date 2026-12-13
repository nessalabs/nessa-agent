# Start fresh when an agent will not reopen a chat

## User intent

A chat that has already run turns is reopened on the agent's own saved
session (`session/resume`). Some agents refuse that: a wrapped install that
keeps no sessions between runs, a session the agent has since deleted, a
launcher that drops the resume capability. Today every later message in that
chat is accepted, the gateway tries the same resume again, and the turn fails
with "The turn could not complete all required work." The chat stays stuck in
"starting" for good (downstream report, project thread 2026-12-12, item 4:
"Failed session/resume should fall back to a fresh context instead of closing
the agent and wedging the conversation").

Saurav chose how it recovers (decision card, 2026-12-12 18:34Z, "Ask first:
offer Start fresh"): Nessa does not throw the agent's context away on its own.
It tells the person the agent could not reopen the chat and offers **Start
fresh**, which goes on in a new session of the same agent, given the chat's
turns so far, the way a switch of agent already does.

Saurav then changed it (2026-12-12 22:05Z): "we should just retry it on our
own... we should retry ourselves once", because the turns are kept and the
agent loses only its internal state. So a refusal opens **one** new session
of the same agent by itself, in the same opening, and the waiting message goes
on in it. Only if that open fails too does the person see the card, whose
Retry is Start fresh.

This narrows the restoration rule
([restoration fingerprint](../../../docs/design/restoration-fingerprint.md),
invariant 4: "a used context requires exact native restoration. Provider
errors and missing observations cannot authorize reset") by his decision: an
explicit refusal of the saved session authorizes one new session, saved as a
restart with its own record. Any other provider error still never resets a
context.

## Decisions

- **One refusal fact.** The SDK worker is the one place that knows a resume
  was asked for. When it asked for `session/resume` and the agent answered
  with a JSON-RPC error, or the agent does not offer resume at all, the
  opening fails with `AgentError::ContextNotRestored`. A transport failure, a
  deadline, a sign-in or usage-limit answer is not that fact and keeps its
  own error: the agent did not refuse the session, it failed to answer. Any
  JSON-RPC error answer to `session/resume` counts as the refusal, internal
  error (-32603) included: that is how agents answer a session they no longer
  have (the mock Codex adapter does). An agent that fails one resume for a
  passing reason is refused the same way, and gets the new session below.
- **One new session by itself.** The SDK session manager owns the opening.
  When the open that asked to restore fails with `ContextNotRestored` and its
  launch is already cleaned up, it opens once more without a restore, with a
  restart intent whose actor is Nessa (`nessa` / `automatic_fresh`, a fresh
  request id), so the new session and its restart record are one save as for
  Start fresh. That second open never falls back again. If it fails, the
  attachment fails with `context_not_restored` (its own cause is logged), so
  the card's Retry, which is Start fresh, is the person's way on. A stop
  requested meanwhile, a storage failure saving the new session, or cleanup
  still owed keeps its own cause instead, and the restart intent is dropped
  on every failure so no later opening carries it out. A chat that never ran
  a turn has nothing to carry and no fallback: its unused context is replaced
  as before.
- **The waiting message is the new session's first turn.** A restart is
  never taken when a turn is saved. The first turn whose dispatch the
  provider owns after it takes it (a turn refused before anything was sent
  leaves it), and the take is saved as its own journal change
  (`HandoffTaken`), so
  the message that was waiting is the one given the earlier turns. The eval
  caught the first version, which gave the history to the message after;
  two derived fixes failed review, so the take became a saved fact.
- **Bounded.** A conversation keeps at most 256 handoffs. The automatic open
  is not made when it would take the last free one, so the chat then shows
  the card instead of becoming unreadable.
- **The attachment remembers it.** When the new session failed too, that opening failure is the attachment's
  failure, code `context_not_restored`, on the conversation's lifecycle. It
  is saved with the attachment's evidence like every other attachment
  failure (one new code, no new record), and lasts until the next opening.
  Nothing but Start fresh opens that chat again while the agent stays. A
  gateway restart, or anything that ends the refused agent (a stop, a mode
  or model change that closes it), forgets the failure: the first message after it asks the
  agent to resume once more, and that one turn fails before later messages
  are refused again.
- **A send does not try again behind the person's back.** While the
  attachment failed with `context_not_restored`, a new message is refused
  before it is accepted, with the error code `context_not_restored`, so the
  draft stays in the composer and no turn fails. A retry of a message the
  agent already took is still answered from its saved record.
- **Start fresh is the person's handoff.** `conversation.startFresh
  {conversationId, requestId}` is a third handoff kind next to switch and
  fork ([conversation handoffs](../../../docs/design/conversation-handoffs.md)):
  the SDK records `HandoffKind::Restart { identity }` with the new native
  session id in the same save (restoration invariant 3), and the first turn
  after it takes the handoff and is given the turns before it. A repeat with
  the same request id answers `applied` from the saved restart record.
  Start fresh leaves its intent before it stops the agent, so any opening
  that follows the stop, a window's read included, carries the restart out.
  It is refused while an agent switch is pending. Like a switch it needs
  write access: a person the chat is shared with sees the refusal and asks
  the owner.
- **The record is the restart's evidence.** A Start fresh that opened the new
  session is the saved handoff, with the person, the request and the time.
  One that stopped the agent and then could not open leaves the lease's end
  record (cause stopped, the person as initiator) and no handoff. The chat
  then shows that opening's failure, not a refusal: the next message asks the
  agent to resume once more, and if it refuses again Start fresh is offered
  again.
- **Start fresh is offered only where it is the answer.** It is refused with
  `invalid_request` unless the conversation's attachment failed with
  `context_not_restored` when it is admitted, under the submission lock. So a
  window that shows a stale card, after a gateway restart or another opening resumed the session, cannot
  throw away a context the agent restored meanwhile.
- **The chat asks once, briefly, and only after Nessa tried.** Saurav chose the card (2026-12-12 21:47Z
  to 22:04Z, mock claude.ai/artifact/2LrpGU6NzUMvbyygLHVDpT): the agent's mark,
  "Error opening chat", "Retry continues this chat in a new session.", and
  one Retry button, on the shared agent card, which is now compact for every
  card that uses it. Retry is `conversation.startFresh` and then the refused
  message sent again under its own id; the message's own unsent row is not
  shown beside the card. The transcript draws no line for the restart: the
  person does not need the details.

## Requirements

- **FRESH-001**: A new native session of a used chat opens only after the
  agent refused `session/resume` (or offers no resume), or for the person's
  Start fresh. A transport failure or deadline during resume is not reported
  as `context_not_restored` and opens no new session.
  Required scenarios: refused-resume-fails-open, no-resume-capability, transport-is-not-refusal, model
- **FRESH-002**: While the attachment failed with `context_not_restored`, a
  new message is refused with `context_not_restored` before it is accepted,
  and the gateway does not relaunch the agent for it.
  Required scenarios: send-refused-not-failed, model
- **FRESH-003**: `conversation.startFresh` opens a new native session of the
  same agent and model, records one restart handoff with that session in one
  save, and the next turn is given the chat's earlier turns. It is refused
  unless the attachment failed with `context_not_restored`; a repeat with the
  same request id answers as the first did.
  Required scenarios: start-fresh-goes-on, stale-start-fresh-refused, repeat, model, eval-start-fresh

- **FRESH-004**: While a chat's attachment failed with `context_not_restored`,
  or its newest message was refused with that code, the desktop shows the
  "Error opening chat" card with one Retry. Retry asks for Start fresh first
  and then sends the refused message again; when Start fresh was refused (the
  failure is no longer current, for instance after a gateway restart) the
  message is sent as an ordinary send, which the gateway refuses again only
  while the failure stands, so the message is never stranded behind the card.
  Required scenarios: retry-starts-fresh-then-resends, refused-start-fresh-resends
- **FRESH-005**: When the agent refuses to resume, the same opening opens one
  new session of the same agent, saved with a restart record in one save, and
  the waiting message runs in it given the chat's earlier turns. If that open
  fails, nothing more is opened by itself: the attachment fails with
  `context_not_restored`.
  Required scenarios: fresh-by-itself, fresh-by-itself-fails-once, waiting-turn-takes-it, model, eval-fresh-by-itself

## Model

`docs/state/tla/services/sdk/StartFresh.tla` with its page
`docs/state/services/sdk/start-fresh.md`: the attachment (attached, opening
with a restore or fresh, failed refused, failed other), the person's Start
fresh with its request id, sends, and the agent answering a resume either way
at any time. Invariants: a fresh native session is opened only for a refusal
or a recorded person's Start fresh (`NoSilentReset`); a refusal opens at most
one by itself (`OneAutoFreshPerRefusal`); the restart record and the new
session are one step (`RestartWithItsSession`); no message is accepted while
the failure is `context_not_restored` (`NoTurnIntoRefusal`); a Start fresh is
admitted only from that failure (`FreshOnlyFromRefusal`); an admitted Start
fresh is carried out by whichever opening follows its stop, a window's read
included (`NoLostStartFresh`). A gateway restart forgets the failure and any
seed. Negative controls break each.

## Verification

| Rule | Scenario | Check |
| --- | --- | --- |
| FRESH-001 | refused-resume-fails-open, no-resume-capability | `restore_failures_never_create_a_replacement_conversation` (nessa-sdk ACP contracts, restoration.rs): a resume answered with an error and an agent with no resume both fail as `ContextNotRestored`, and no second `session/new` is sent |
| FRESH-001 | transport-is-not-refusal | the same test's `resume-wrong-id` case stays a protocol error; the worker maps only a JSON-RPC answer during a restore |
| FRESH-001..005 | model | `StartFresh.tla`, 1060 states, 8 invariants; 6 negative controls each break their invariant (`AutoFreshOnce` and `AutoFreshOnlyOnRefusal` break `OneAutoFreshPerRefusal`) |
| FRESH-002 | send-refused-not-failed | `a_refused_resume_whose_new_session_fails_waits_for_start_fresh` (nessa-conversation handoffs): the resume is refused and the new session fails, the second message is refused with `AttachmentUnavailable(Failed(ContextNotRestored))` and opens nothing |
| FRESH-004 | retry-starts-fresh-then-resends | desktop eval story `verification/eval/desktop/stories/opening-refused-card.ts`: real Chromium window, the card shows "Error opening chat", the line and one Retry, is at most 72px tall; Retry calls `conversation.startFresh` and the card goes. Shots in `verification/eval/desktop/evidence/opening-refused-card/` |
| FRESH-005 | waiting-turn-takes-it | `a_restart_is_taken_by_the_first_turn_dispatched_after_it`, `only_a_restart_is_taken_at_dispatch`, `a_restart_taken_at_admission_still_replays`, `the_fold_records_a_take_and_a_failed_unit_takes_it_back` (nessa-sdk sessions handoffs), `a_restart_is_taken_only_once_its_turn_is_dispatched` (sessions manager), `a_handoff_take_round_trips_through_the_semantic_stream` (snapshot) |
| FRESH-005 | fresh-by-itself | `a_refused_resume_opens_a_new_session_once_and_the_message_goes_on` (nessa-conversation handoffs): the open after the refusal asks for no restore, one restart is saved, the turn is given the turn before it, the view shows no failure |
| FRESH-005 | fresh-by-itself-fails-once | `a_refused_resume_whose_new_session_fails_waits_for_start_fresh`: exactly the two opens, then the failure is `context_not_restored` |
| FRESH-005 | fresh-by-itself, fresh-by-itself-fails-once | `claude_replaces_only_uninvoked_context_and_requires_resume_after_work` (nessa-sdk ACP contracts, agents.rs): real ACP fixture; lost native history with `session/new` refused fails as `ContextNotRestored` with the saved context and no handoff; then the same open succeeds in one new session with one Restart whose actor is `nessa`. `repeated_failed_restoration_recovers_on_the_same_agent`: 24 refusals each launch exactly two processes, none left running |
| FRESH-005 | eval-fresh-by-itself | eval story `verification/eval/turns/stories/fresh-start-by-itself-after-refused-resume.ts`: real gateway restart, mock codex refuses `session/resume`, the message completes, one `session/resume` and one `session/new`, one restart, the prompt carries the seed turn |
| FRESH-003 | start-fresh-goes-on, repeat, stale-start-fresh-refused | the same conversation test, and `a_restart_opens_a_fresh_session_of_the_same_provider_and_carries_the_turns`, `a_restart_without_a_turn_or_for_another_provider_is_refused` (nessa-sdk agents handoffs) |
| FRESH-003 | eval-start-fresh | eval story `verification/eval/turns/stories/fresh-start-after-refused-resume.ts`: real gateway restart, mock codex refuses `session/resume` and `session/new`, the send is refused, Start fresh records one restart, the next turn opens with `session/new` and carries the seed turn, a stale Start fresh is refused |
| FRESH-004 | retry-starts-fresh-then-resends, refused-start-fresh-resends | `opens a refused chat in a new session, then sends its refused message again` and `sends the refused message again as an ordinary send when the new session is refused` (`src/desktop/workspace/adapters/store/session-commands.test.ts`): the source sees send, startFresh, send in that order in both cases. Retry is the two steps the model already has (Start fresh, then a send), in that order |

Saved records: `a_handoff_round_trips_through_the_semantic_stream` and
`a_checkpoint_keeps_its_handoffs_and_the_turns_that_took_them` carry a restart
handoff; `errors_that_carry_a_provider_diagnostic_pass_the_journal_shape`
checks every diagnostic-carrying error against the journal's field schema
(the eval first failed there: the schema did not know the new fields).
