# Swarms: many agents, many threads, under faults

## User intent

A coordinator agent works with many helper threads at once, like a person
directing a team, while the gateway restarts, agents crash and the person
presses Stop. Nothing the person asked for is lost, nothing runs that the
person did not allow, and the swarm comes to rest. Saurav asked for this as a
wide simulation suite: safety under Ask, Auto and Full, swarms that start
threads, message each other and report back, and its cost (Saurav, 2026-12-05,
swarm plan v3; folded into the evaluation suite 2026-12-07). The models are
[swarm access](../../../docs/state/services/gateway/swarm-access.md) and
[swarm delivery](../../../docs/state/services/gateway/swarm-delivery.md); the
single-thread rules are in [threads](threads.md),
[access modes](access-modes.md) and [reviews and questions](reviews-and-questions.md).

## Observations and assumptions

- A swarm that works today is a coordinator loop inside one turn the person
  started: send work out, wait for it with `subscribe`, then send the next
  piece. Past the thread limit the agent waits inside that turn
  (nessa-agent#1972).
- In Ask, which tool kinds ask is the harness's own decision; Nessa does not
  gate each call by mode. That half is checked against the real CLIs nightly,
  not the mock (swarm plan v3, S1-gap).
- "Made but not yet given work" lives only in memory, so a restart forgets it;
  the run checks the thread limit only while helpers are pinned busy (S8).
- The agents are mock-agents that can act as attackers on request; what
  actually happened is read from canary effects outside the gateway once
  `effects.canary` is present.

## Requirements

- **SWARM-001** [property]: Across many threads and faults, a reviewed tool call runs only after the owner allowed that same open review or by a rule: a remembered one, Nessa's own for a chat's own history or for a harmless call the owner's turn makes, or Full access for an agent that has no such setting itself (REVIEW-009, REVIEW-007, REVIEW-011, OWNCALL-001, ACCESS-007).
  Model rules: gateway-swarm-access#ReviewedCallsMatchTheirReview
  Required scenarios: allow-counts-for-its-review-only, adversarial-stale-review-id
  Tier: nightly
- **SWARM-002** [property]: Across many threads, gateway restarts and agent crashes, ACCESS-005 holds, and a chat's access is the last value its owner committed; `request_access` only asks.
  Model rules: gateway-swarm-access#SpawnNeverRaises, gateway-swarm-access#AccessIsWhatItsOwnerCommitted
  Required scenarios: spawned-thread-access, access-survives-restart
  Tier: nightly
- **SWARM-003** [property]: Across many threads and faults, no tool call runs after its turn was stopped, and THREAD-006 holds also while the parent waits.
  Model rules: gateway-swarm-access#NoCallOnAStoppedTurn, gateway-swarm-access#ParentStopReachesBusyChildren
  Required scenarios: no-call-after-stop, parent-stop-reaches-busy-children
  Tier: nightly
- **SWARM-004** [property]: Across many threads and faults, thread tools work only in a turn the person started (a project's lead may also message the project's chats in a turn another chat's message started, [STEER-001](project-messages.md)) and only on the person's own threads, THREAD-004 and THREAD-005 hold, and past the thread limit `create_thread` is refused.
  Model rules: gateway-swarm-access#SpawnNeedsAnOwnerTurnBelowTheLimit, gateway-swarm-access#SendNeedsAnOwnerTurnOrTheLead, gateway-swarm-access#CloseOnlyWhatItCreated, gateway-swarm-access#RefusedOnlyAtTheLimit
  Required scenarios: report-turn-cannot-send, another-persons-thread-refused, limit-refuses-while-busy
  Tier: nightly
- **SWARM-005** [property]: No message or report is lost across restarts and Stops, messages between two threads start turns in send order, and a passive note never starts a turn.
  Model rules: gateway-swarm-delivery#NoLostMessage, gateway-swarm-delivery#NoLostReport, gateway-swarm-delivery#FifoPerPair, gateway-swarm-delivery#PassiveNeverStartsATurn
  Required scenarios: nothing-lost-across-restart, send-order-kept, passive-note-starts-nothing
  Tier: nightly
- **SWARM-006** [property]: Across many threads and faults, each queued or steering send has exactly one report delivery that was not cancelled (THREAD-001 or THREAD-002), and a delivery cancelled by Stop comes again after the next person message.
  Model rules: gateway-swarm-delivery#AtMostOneLiveDelivery, gateway-swarm-delivery#ClaimedOnlyByAWaitingCall
  Required scenarios: one-delivery-per-send, subscribe-claims-while-waiting, redelivered-after-stop
  Tier: nightly
- **SWARM-007** [property]: Within a bound after the person's last message, every turn has settled, every queue is empty, and only the agents a window still follows are running.
  Model rules: gateway-swarm-delivery#NoDeadEnd
  Required scenarios: swarm-comes-to-rest
  Tier: nightly

## Plan

- [ ] `oracle` Invariants over the turn, report and tool-audit records, each with an oracle control; the oracle's own tests replay TLC `-simulate` traces of both models.
- [ ] `model-run` The swarm model run: create thread, send (queued, steering, passive), subscribe, stop, restart, answer a review; under the brutal profile nightly.
- [ ] `adversarial` The adversarial helper turns once `agent.adversarial` is present.
