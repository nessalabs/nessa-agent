---
id: gateway-decision-settlement
title: Settle an agent's ask
kind: statechart
status: implemented
parent: gateway
summary: Every way an agent's ask to its owner ends goes through one settle
  path, checked by one Cedar action, decision.settle. Settling is two steps
  under the chat's summary lock (bind, then confirm or take back), so each ask
  has one confirmed outcome and the decision log records who settled it and
  whether it was decided or sent back (Rethink, only from the pill).
sources:
  - crates/nessa-conversation/src/application/service/settle.rs
  - crates/nessa-conversation/src/application/service/auto_picks.rs
  - crates/nessa-conversation/src/application/service/turn_origins.rs
  - crates/nessa-conversation/src/application/service/agent_tools.rs
  - crates/nessa-conversation/src/application/service/shared_use.rs
  - crates/nessa-conversation/src/application/service.rs
  - crates/nessa-conversation/src/application/access_policy.rs
  - crates/nessa-conversation/src/infrastructure/access_policy/cedar/ownership.cedar
  - crates/nessa-conversation/src/infrastructure/access_policy/cedar/decisions.cedar
  - crates/nessa-conversation/src/infrastructure/store.rs
  - crates/nessa-protocol/src/conversation/domain/conversation_summary.rs
  - crates/nessa-protocol/src/conversation/view.rs
  - design/features/agents/decision-settlement.md
sourceRevision: "ed7802319af2586591075deb91658836c34dfdf0"
diagramLinks: {}
model:
  spec: tla/services/gateway/DecisionSettlement.tla
  config: tla/services/gateway/DecisionSettlement.cfg
modelCheck:
  sourceRevision: "ed7802319af2586591075deb91658836c34dfdf0"
  checker: tlc-1.7.4
  date: 2026-12-19T08:00:30.673Z
  config: tla/services/gateway/DecisionSettlement.cfg
  modelDigest: 0f20dde85f69df392a1d94d7976d62d027816ee2042f07ba8c9a509ff73e83a2
  states: 1236
  held:
    - OneConfirmedOutcome
    - OutcomeMatchesLog
    - OneWriterAtATime
    - OneLiveAsk
    - AutoPickOnlyWhenAllowed
    - ReturnedOnlyByThePill
    - LockNamesThePendingAsk
  broke: []
  unchecked: []
---
# Settle an agent's ask

An agent asks its owner a question with `ask_owner`. The ask waits on the
chat's summary until one of these ends it: a message the person types in
the chat, an answer from the decision page (which names the ask it
answers), auto-pick once its wait is over, a newer ask that replaces it, or
the person losing access to the chat. All of them go through one settle
path in the conversation service, and the writers that send an answer to
the agent ask one Cedar action, `decision.settle`.

```mermaid
stateDiagram-v2
    [*] --> Waiting: ask_owner / ask kept on the summary, shown now
    Waiting --> Pending: settle(chat | pill | voice | auto-pick) [decision.settle allows] / answer bound, summary lock held
    Pending --> Decided: the agent took the answer [kind decided] / log row with settledBy and choice
    Pending --> Returned: the agent took the message [kind returned, pill only] / log row with settledBy and reason
    Pending --> Waiting: refused before the agent took it / answer left undelivered
    Pending --> Pending: gateway restarts / lock dropped, binding kept
    Pending --> Decided: next writer or repair reads the saved turn [delivered, kind decided]
    Pending --> Returned: next writer or repair reads the saved turn [delivered, kind returned]
    Pending --> Waiting: next writer or repair reads the saved turn [not delivered]
    Waiting --> Replaced: agent asks again
    Pending --> Replaced: agent asks again after a restart
    Waiting --> Waiting: the person pauses auto-pick
    Waiting --> Withdrawn: the person it was asked of lost the chat
    Decided --> [*]
    Returned --> [*]
    Replaced --> [*]
    Withdrawn --> [*]
```

- **One path, one lock.** The settle path takes the chat's summary lock,
  asks `decision.settle`, binds the answer (the decision row's
  `answer_attempt`), sends it to the agent and then confirms it or leaves it
  undelivered, all while holding the lock. A second writer waits for the lock and
  then finds the ask settled, so a message typed meanwhile is a message
  after the answer.
- **Auto-pick is one of the writers.** It sends the recommended choice
  through the same path as the person, named `auto-pick-<askId>`, so a
  retry is the same message. `decision.settle` admits it only when the
  agent allowed auto-pick on the ask, the recommended choice is easy to
  undo, the person's decision settings have auto-pick on, the ask is not
  paused, and the wait has passed, counted from `shownAtMs`. Until a
  decision helper screens asks, an ask is shown when it is kept, so
  `shownAtMs` equals `askedAtMs`.
- **Who settled it.** A decided outcome records `settledBy`: `chat` for a typed
  message, `pill` for an answer naming its ask from the decision page,
  `voice` for one from a voice call, `auto_pick` for auto-pick. The policy refuses any other writer.
  Later phases add their own writers and outcomes.
- **Sent back.** A Rethink from the decision page says the question itself
  is wrong. It is a settle of kind `returned` on the same path: the message
  goes to the agent as "Rethink: " and the person's words (the gateway adds
  the prefix, and refuses a return without words), and the log records
  `returned` with the words as its `reason`. Only the pill sends an ask back: the message carries
  `returnsAsk` with the ask it names, and `decision.settle` forbids a return
  from any other writer (`decision.return_only_from_pill`). A typed message
  that does not name the ask stays a chat answer. The bound answer keeps its
  kind, so a restart repairs a return as returned.
- **Assumptions.** An ask may list up to four assumptions, each a guess or a
  fact the agent found, which the page shows with Not true beside each.
- **Restart.** A restart drops the lock with an answer bound. The next
  writer, or the repair that runs when the chat is read, reads the saved
  turn: delivered means decided, not delivered means it waits again. A
  reply in the chat or losing access repair it first, and while the saved
  turn cannot say, they are refused and tried again. A newer ask from the
  agent replaces it even then: the agent asking again is at work, and the
  log names that ask replaced. If the agent did get that answer, the log
  says replaced where it should say decided, and the model does not see
  it: it checks the log, not what the agent received.
- **The log.** Every settled ask keeps its row in the decision log for its
  chat, with no cap; deleting the chat deletes them. One read of
  `conversation.decisions` lists the newest 100 and says `complete: false`
  when older rows exist beyond them.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `OneConfirmedOutcome` | Each ask is confirmed at most once. |
| `OutcomeMatchesLog` | A decided or returned ask was confirmed once; a waiting, replaced or withdrawn one never. |
| `OneWriterAtATime` | Never two answers bound at once. The model binds in one step, which is what holding the lock from the policy check to the bind gives; the probe that lets auto-pick bind on a check made before the lock breaks it. |
| `OneLiveAsk` | At most one ask is waiting or pending, and it is the newest. |
| `AutoPickOnlyWhenAllowed` | Auto-pick only settles an easy recommended choice whose wait is over and that the person has not paused, even when its look ran before the pause. |
| `LockNamesThePendingAsk` | A held summary lock belongs to the one pending ask. |
| `ReturnedOnlyByThePill` | An ask ends as returned only when the pill bound it; the probe that lets a typed chat message send an ask back breaks it. |

The negative controls are in
[decision-settlement.mjs](../../../../scripts/state-docs/probes/decision-settlement.mjs).
