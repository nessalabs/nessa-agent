# Issues: questions on an issue are Decisions

## User intent

Issue questions are Decisions (Saurav, 2026-11-29). An agent's question
shows as one decision card, and one read of the question is shared by the
chat and Needs you (Saurav, 2026-12-02). A question a thread asks on its
issue is a Decision in the asking thread's chat, the same one the Decisions
view lists; the issue's entry only points at it, and how it stands
(waiting, decided, replaced) is read from the chat, never copied into the
issue; if the entry cannot be written the Decision stands as an ordinary
chat Decision (issue-agent-writes:
`docs/state/services/gateway/issue-agent-writes.md`).

On the issue page the question shows how it stands: a small one lists its
choices to answer in place, a large one offers to open it in Needs you, a
decided one says what was decided and when, a replaced one says it was asked
again in the chat, and one the chat no longer keeps says so; the person may
answer in their own words from the comment box, and a plain comment is
never an answer (issue-decision-answer:
`docs/state/services/desktop/workspace/issue-decision-answer.md`).

Each ask gets one answer from wherever it is answered: the issue page and
Needs you share what was picked and what was sent, and an answered ask is
never offered again (issue-decision-answer; needs-you-viewer:
`docs/state/services/desktop/workspace/needs-you-viewer.md`). The Needs you
viewer steps through what waits one decision at a time, and from a question
a thread asked on an issue it can open that issue (needs-you-viewer). Issues
stay views: the gateway does not take an ask id with the answer (Saurav,
2026-11-30, as recorded in needs-you-viewer and issue-decision-answer).

## Requirements

- **IDEC-001**: A question a thread asks on its issue appears in the asking chat as a Decision, and the issue's timeline shows a Question entry that points at that Decision.
  Required scenarios: question-on-an-issue-is-a-decision
  Tier: pr
- **IDEC-002**: A question entry on the issue page says how its Decision stands in the chat: decided with the label and when (and Activity shows the same decision at that time), picked for you when auto-pick answered it, or asked again in the chat when it was replaced.
  Required scenarios: decided-question-reads-decided-with-its-label, auto-picked-question-reads-picked-for-you, replaced-question-reads-asked-again
  Tier: full
- **IDEC-003**: A waiting question is answered from the issue page: a small one lists its choices with what each does and the suggested one, and Send waits for a pick; a large one shows how many choices and what the agent suggests, and opens Needs you on it; answering in the person's own words takes the comment box for the answer, and letting it go gives the box back with the person's unsent comment still in it.
  Required scenarios: small-question-is-answered-in-place, large-question-opens-needs-you, own-words-answer-keeps-the-unsent-comment
  Tier: full
- **IDEC-004**: An ask gets one answer however it is answered: a pick on the issue shows in Needs you, sends from the issue page and from Needs you that race deliver the label to the lead exactly once, and once sent the ask is offered in neither place.
  Required scenarios: pick-shows-in-both-places, racing-sends-answer-once, answered-ask-is-offered-nowhere
  Tier: full
- **IDEC-005**: Needs you opens on the ask it was opened from and shows its place among what waits; stepping moves between asks; Open issue closes it on that issue's page; and after an answer it moves on to what still waits only if the person is still on the ask that was answered.
  Required scenarios: opens-on-the-ask-with-its-place, open-issue-shows-the-issue-page, answer-moves-to-the-next-waiting-ask
  Tier: full
- **IDEC-006** [model]: In the model of a chat asking twice and an auto-pick taken back, with the window's list lagging the chat, no ask gets two of the window's answers while it waits, an answer goes only for the ask the window's list shows, and once caught up the issue's entry says what the chat's record says.
  Model rules: desktop-workspace-issue-decision-answer#AtMostOneAnswer, desktop-workspace-issue-decision-answer#NoStaleAnswer, desktop-workspace-issue-decision-answer#TimelineIsAView
  Tier: pr
- **IDEC-007** [model]: In the model of two chats and three asks with sends whose outcome comes back sent, refused or unknown, something is in front exactly when something is shown, one answer at a time goes to a chat, no ask gets two answers even after an unknown outcome, and an outcome never moves the person off the decision they moved to.
  Model rules: desktop-workspace-needs-you-viewer#FrontShown, desktop-workspace-needs-you-viewer#OneFlightPerChat, desktop-workspace-needs-you-viewer#AnsweredOnce, desktop-workspace-needs-you-viewer#NoStaleMove
  Tier: pr

## Chaos envelope

- IDEC-004, IDEC-005: a dropped connection during a send, so its outcome is
  unknown; the ask is then not offered again (needs-you-viewer rule 5).
  Jitter on the window's list catching up (issue-decision-answer: the copy
  lags and can skip changes). Full and nightly.
- IDEC-001: gateway stop between keeping the Decision and writing the entry
  (issue-agent-writes): the Decision stands in the chat. Nightly.

## Old checks mapped

| Old file | Outcome it asserted | Replaced by | Needs |
|---|---|---|---|
| stress-steps/issueDelivery.mjs | a question asked on the issue is a Decision the issue points at | IDEC-001 question-on-an-issue-is-a-decision | agent turn |
| stress-steps/issueAnswer.mjs | the question entry lists its choices | IDEC-003 small-question-is-answered-in-place | window, agent turn |
| stress-steps/issueAnswer.mjs | a pick shows in Needs you too; Send there and a send in Needs you race and the lead gets the label once | IDEC-004 pick-shows-in-both-places, racing-sends-answer-once | window, agent turn |
| stress-steps/issueAnswer.mjs | the entry then reads Decided with the label | IDEC-002 decided-question-reads-decided-with-its-label | window, agent turn |
| stress-steps/needsYou.mjs | opens on that ask with k / n; J and K step | IDEC-005 opens-on-the-ask-with-its-place | window, agent turn |
| stress-steps/needsYou.mjs | Open task #n shows the task's page | IDEC-005 open-issue-shows-the-issue-page | window, agent turn |
| stress-steps/needsYou.mjs | a number key picks and a send delivers the label to the lead once; the answered ask is never offered again | IDEC-004 answered-ask-is-offered-nowhere | window, agent turn |
| issue-decisions.mjs inline | a short question lists choices with Suggested and what each does; Send waits for a pick | IDEC-003 small-question-is-answered-in-place | window |
| issue-decisions.mjs shared | a pick on the issue shows in Needs you | IDEC-004 pick-shows-in-both-places | window |
| issue-decisions.mjs own-words | own words binds the comment box; Cancel gives it back with the unsent comment; an empty answer sends nothing and focus returns to the box | IDEC-003 own-words-answer-keeps-the-unsent-comment; the empty answer has no source (issue-board.md assumptions) | window |
| issue-decisions.mjs sent | Send answers once; the entry reads Decided; Needs you no longer offers it | IDEC-004 answered-ask-is-offered-nowhere, IDEC-002 decided-question-reads-decided-with-its-label | window |
| issue-decisions.mjs full | a large question shows N choices and the suggestion, and Open decision opens Needs you | IDEC-003 large-question-opens-needs-you | window |
| issue-decisions.mjs activity, decided | Activity shows "You decided" from the answer, never written to the issue; a decided record reads Decided with its time | IDEC-002 decided-question-reads-decided-with-its-label | window |
| issue-decisions.mjs console | no console error | run-level check of every window story, not a rule | window |

## Assumptions for Saurav

- The window says "task" (New task, Open task #n in the old needsYou step)
  while the viewer's doc says "Open issue #n". Which word does a person see?
  The rules say "issue" and check the visible action, not its label.
- The old checks answered with ⌘↵ and a number key. Keys are inputs, so they
  are generator parameters here, not scenarios; Saurav's 2026-12-01 call
  removed the ⌘↵ chips. Confirm the keys themselves stay.
