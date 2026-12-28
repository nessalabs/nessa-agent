# Reviews and questions an agent puts to the person

## User intent

An agent pauses to ask whether it may run a tool, or asks the person a
question. The person sees each ask once, where they are, answers it once, and
the agent goes on with that answer. The sources:

- A tool review offers the person's choices; the agent receives the provider
  option of the same effect, and "Always allow in this project" remembers a
  rule that answers later reviews of the same kind on its own
  ([permission answer receipts](../../../docs/design/permission-answer-receipts.md), #944, #846).
- An answer counts only for the review it was given to
  ([permission choice and response delivery](../../../docs/state/services/sdk/reviews.md)).
- A review nobody answers is settled at a deadline with a default outcome, so
  an agent waiting on someone who is not there keeps working; a read inside the
  workspace is allowed after 8 seconds instead; an app review has no deadline
  ([ADR 141](../../../docs/adr/done/141-permission-deadlines.md),
  `agent.review_wait_seconds` in [limits](../../../docs/limits.md)).
- A tool review waiting in a chat the window does not show raises the host's
  notice, which opens that chat at its card and is taken back once answered,
  from any client (#990).
- A review shows the exact command the agent will run, in the order it runs,
  the same on the card, the list row and the peek, with nothing able to
  reorder it (#553).
- Any question an agent asks, through its own question tool or Nessa's
  `ask_owner`, is shown as one card in the chat that opens Decisions; each
  page is decided alone and nothing is sent before the last; one answer
  carries every pick (Saurav, 2026-12-02, nessa-agent#1650;
  [question targets](../../../docs/design/question-targets.md),
  [desktop question flights](../../../docs/design/desktop-question-flights.md)).

## Observations and assumptions

- **Assumption, for Saurav:** a question or `ask_owner` waiting in a chat the
  window does not show raises the host's notice the same way a tool review
  does, without the window leaving the chat it shows (REVIEW-004). #990 covers
  tool reviews only.
- **Assumption, for Saurav:** a waiting review is listed under Needs you as a
  plain row, with no answers beside it, and leaves it once answered in the
  chat (REVIEW-005).

- Only Claude's binding takes native questions; an agent whose binding takes
  none is never offered them and its turn fails instead (nessa-agent#1650).
- The deadline is configured short in the world until the sim clock can warp
  the gateway.

## Requirements

- **REVIEW-001**: A tool review shows as one card; allow runs the tool, deny and cancel do not, and the turn goes on with that answer, on every agent. With full access nothing is asked and the tool runs.
  Required scenarios: allow-runs-the-tool, deny-does-not-run-it, full-access-asks-nothing
  Tier: pr
- **REVIEW-002**: One turn may ask many reviews in a row and reviews of any size; each is its own card. The answer rule is REVIEW-009's.
  Required scenarios: many-reviews-in-one-turn, review-over-16-kb
  Tier: merge
- **REVIEW-003**: A tool review nobody answers is settled at its deadline with the default outcome, a read inside the workspace is allowed early instead, the card counts the time left, the agent is told, and the turn goes on; an app review has no deadline.
  Required scenarios: deadline-denies-the-review, read-allowed-early
  Tier: merge
- **REVIEW-004**: A review or question waiting in a chat the window does not show raises the host's notice naming the tool or question and the chat, without the window leaving the chat it shows; opening it brings that chat up at its card, and an answer from any client takes the notice back.
  Required scenarios: notice-opens-the-chat, answer-elsewhere-takes-the-notice-back
  Tier: merge
- **REVIEW-005**: A waiting review is listed under Needs you as a plain row, and leaves it once answered in the chat.
  Required scenarios: waiting-row-leaves-when-answered
  Tier: merge
- **REVIEW-006**: An agent's question, native or through `ask_owner`, is one card in the chat that opens Decisions; each page is decided alone, nothing is sent before the last, one answer carries every pick, and the card and its row go away.
  Required scenarios: native-question-answered-in-decisions, ask-owner-choice-sent-as-the-person
  Tier: pr
- **REVIEW-007**: A remembered "Always allow in this project" answers the next review of the same kind with no card, and only the owner may make, list or revoke such a rule.
  Required scenarios: remembered-rule-answers-next-review, only-owner-changes-rules
  Tier: merge
- **REVIEW-008**: A review shows the exact command in the order it runs, the same on the card and the peek, and no control character can reorder it. The list row shows the reason the agent gave Nessa’s shell, or the same command when there is none.
  Required scenarios: command-shown-in-run-order, reason-shown-in-the-list
  Tier: merge
- **REVIEW-009**: An answer counts only for the review it was given to: an answer to a review that was stopped, replaced or restored after a restart changes nothing. An answer to a review another client already answered changes nothing either, and the window drops it quietly: the card goes, and the overview row and peek offer no answer and show no refusal.
  Required scenarios: answer-reaches-its-own-review, answer-to-a-stopped-review-changes-nothing, answer-after-another-client-answered
  Tier: merge
- **REVIEW-010**: A choice that picks a folder opens the folder window, and its answer is the choice's label with the folder's path and the computer it is on. Only the person sends it: a timer, a helper, a voice call and Accept all leave it to them. It gives the agent no access to the folder.
  Required scenarios: folder-goes-with-the-answer, only-the-person-sends-it, path-typed-without-a-window
  Tier: merge
- **REVIEW-011**: Claude reads and searches the messages and files of the chat it runs in with no card, whoever started the turn. A call that names a chat, or whose arguments can't be read, asks as before, and a person's own deny comes first. The answer is recorded as Nessa's rule `nessa.own-history`. It holds only for an agent whose session servers win over a server of the same name in its own files. Codex doesn't ask about these read-only tools itself; the other agents keep asking.
  Required scenarios: own-history-read-asks-nothing
  Tier: merge

## Plan

- [ ] `window` Page helpers for review cards, the Needs you row and Decisions in `verification/eval/turns/window/`.
- [ ] `stories` Stories for REVIEW-001 to REVIEW-011.
- [ ] `delete` The old steps permission, reviews, large, notice, waitingRow, question, ask and the checks approval-deadline, question-pages and command-order, with their receipts.
