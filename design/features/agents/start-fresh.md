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

This keeps the restoration rule
([restoration fingerprint](../../../docs/design/restoration-fingerprint.md),
invariant 4: "a used context requires exact native restoration. Provider
errors and missing observations cannot authorize reset"). A provider error
still never resets a context. The person does.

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
  passing reason is refused the same way; the chat then waits for the person,
  and a later caller-requested attach (the SDK's retry) still asks again.
- **The attachment remembers it.** That opening failure is the attachment's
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
- **The chat says what happened.** The transcript draws the restart as one
  line, like a switch ("Started fresh with Codex").

## Requirements

- **FRESH-001**: When a used chat's agent refuses `session/resume`, or offers
  no resume, the opening fails with `context_not_restored` and no new native
  session is opened. A transport failure or deadline during resume is not
  reported as `context_not_restored`.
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

## Model

`docs/state/tla/services/sdk/StartFresh.tla` with its page
`docs/state/services/sdk/start-fresh.md`: the attachment (attached, opening
with a restore or fresh, failed refused, failed other), the person's Start
fresh with its request id, sends, and the agent answering a resume either way
at any time. Invariants: a fresh native session is opened only for a recorded
person's Start fresh (`NoSilentReset`); the restart record and the new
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
| FRESH-001..003 | model | `StartFresh.tla`, 130 states, 7 invariants; 5 negative controls each break their invariant |
| FRESH-002 | send-refused-not-failed | `a_refused_resume_waits_for_start_fresh_which_carries_the_turns_on` (nessa-conversation handoffs): the second message is refused with `AttachmentUnavailable(Failed(ContextNotRestored))` and opens nothing |
| FRESH-003 | start-fresh-goes-on, repeat, stale-start-fresh-refused | the same conversation test, and `a_restart_opens_a_fresh_session_of_the_same_provider_and_carries_the_turns`, `a_restart_without_a_turn_or_for_another_provider_is_refused` (nessa-sdk agents handoffs) |
| FRESH-003 | eval-start-fresh | eval story `verification/eval/turns/stories/fresh-start-after-refused-resume.ts`: real gateway restart, mock codex refuses `session/resume`, the send is refused, Start fresh records one restart, the next turn opens with `session/new` and carries the seed turn, a stale Start fresh is refused |

Saved records: `a_handoff_round_trips_through_the_semantic_stream` and
`a_checkpoint_keeps_its_handoffs_and_the_turns_that_took_them` carry a restart
handoff; `errors_that_carry_a_provider_diagnostic_pass_the_journal_shape`
checks every diagnostic-carrying error against the journal's field schema
(the eval first failed there: the schema did not know the new fields).
