# Issues: lead and helper threads at work

## User intent

Several threads work one issue: one lead and any number of helpers (Saurav,
2026-11-29). Handing an issue to a thread used to record the assignment and
nothing else, so nothing ran while the issue said Working (#1593). Now the
lead is sent the issue as a turn it runs, its brief, exactly once; a new
thread started for the issue takes its name from the issue's title, the way
every conversation is named by its first message, and helpers get no brief
(issue-lead-brief: `docs/state/services/gateway/issue-lead-brief.md`).

A thread works the issue through the built-in issue tools in its own turn;
a write the store took is always answered as taken, with an answer that
always fits, so the agent never writes the same thing twice because of the
answer (issue-agent-writes: `docs/state/services/gateway/issue-agent-writes.md`).
A thread that is no longer on the issue, or a lead that was replaced, is
refused when it writes, and its late write changes nothing (issue-lifecycle:
`docs/state/services/gateway/issue-lifecycle.md`; issue-agent-writes).

A person's comment reaches the lead open when it was written as a note on
that lead's next person-started turn, taken by exactly one turn; after a
hand-off the old lead's untaken notes are withdrawn and the new lead gets
them; a restart loses none; with no lead the comment stays in the timeline
for the next lead to read (issue-agent-delivery:
`docs/state/services/gateway/issue-agent-delivery.md`). A lead whose
conversation is deleted stops being the lead, so the issue never says Working
with nothing that can run (issue-lead-brief).

A task page shows how long the lead's turn has run and how far each helper's
plan has got, and both come from the gateway, never from a guess in the
window (turn-progress: `docs/state/services/sdk/turn-progress.md`).

## Requirements

- **ILEAD-001**: An issue opened or handed to a new lead thread starts that thread in the issue's project, named after the issue's title, which runs the brief as one turn exactly once and finds the issue as the one it leads; a thread already there that is handed the lead is sent its own brief the same way, and a helper is sent none.
  Required scenarios: new-lead-runs-its-brief-once, lead-thread-is-named-after-the-issue, handed-thread-gets-its-brief
  Tier: pr
- **ILEAD-002**: A lead working through the issue tools in a live turn finds its issues, reads one, posts a plan and an update as large as an update may be, and moves it to Review at the version it read; each write shows on the issue, and each is answered as taken.
  Required scenarios: lead-writes-show-on-the-issue, largest-update-is-answered-as-taken
  Tier: pr
- **ILEAD-003**: After a hand-off, a close or a removal, the former thread's late post and late move are refused and leave the issue as it was, and the new lead finds the issue.
  Required scenarios: old-lead-late-write-is-refused, new-lead-finds-the-issue
  Tier: pr
- **ILEAD-004**: Each person comment is taken by exactly one turn of the lead that was open when it was written, read from the lead's conversation: comments racing a hand-off end with the old lead's untaken notes withdrawn and the new lead taking them, and a comment written with no lead reaches no thread and stays in the timeline.
  Required scenarios: comment-reaches-the-lead-once, hand-off-moves-untaken-comments, comment-with-no-lead-stays-in-the-timeline
  Tier: pr
- **ILEAD-005**: A brief or a comment owed when the gateway is killed still reaches its lead exactly once after the gateway comes back.
  Required scenarios: comment-before-a-kill-reaches-the-lead-once, brief-before-a-kill-runs-once
  Tier: nightly
- **ILEAD-006**: Deleting a lead's conversation frees the issue: it no longer names that thread as lead, nothing is owed to it, and its comments stay in the timeline.
  Required scenarios: deleted-lead-frees-the-issue
  Tier: pr
- **ILEAD-007**: A task page shows the lead's run time counting up while its turn runs and each helper's plan progress as a count and a bar, and once their turns have stopped no run time shows.
  Required scenarios: lead-run-time-counts-up, helper-shows-its-plan-progress, stopped-turns-show-no-run-time
  Tier: full
- **ILEAD-008** [model]: In the model of sends, crashes, lost answers and hand-offs, an assignment gets at most one brief turn, a brief is marked sent only when the lead's conversation has the turn, a brief is owed only to the lead that leads now, and a lead whose conversation is gone does not stay the lead.
  Model rules: gateway-issue-lead-brief#OneBriefEach, gateway-issue-lead-brief#SentMeansTaken, gateway-issue-lead-brief#OwedOnlyToTheLead, gateway-issue-lead-brief#GoneLeadEnds
  Tier: pr
- **ILEAD-009** [model]: In the model of a thread's call racing removal, hand-off, edits and a gateway stop, no entry lands from a thread off the issue, no move is taken from an old version, a taken write is reported as taken, and a question entry points at the decision it asked.
  Model rules: gateway-issue-agent-writes#NoWriteOffIssue, gateway-issue-agent-writes#NoStaleMove, gateway-issue-agent-writes#CommittedIsReported, gateway-issue-agent-writes#QuestionPointsAtAsk
  Tier: pr
- **ILEAD-010** [model]: In the model of one comment, two lead assignments, a deletion and relay crashes, no comment is taken twice, every take was by the lead open at its check, a row is dropped only with no lead, an expired comment is never owed again, and once nothing more can run the comment is taken, expired, refused, dropped with no lead, or pending in the open lead.
  Model rules: gateway-issue-agent-delivery#NoDoubleDelivery, gateway-issue-agent-delivery#TakenOnlyByCheckedLead, gateway-issue-agent-delivery#DropOnlyWithoutLead, gateway-issue-agent-delivery#ExpiredNeverReowed, gateway-issue-agent-delivery#DoneMeansTaken, gateway-issue-agent-delivery#NoLostDelivery
  Tier: pr
- **ILEAD-011** [model]: In the model of turns finishing, new turns admitted and plan updates in flight across a gateway restart, a row has a start time exactly when it says a turn runs, its start time is the turn's own, and the plan it holds is never an older turn's.
  Model rules: sdk-turn-progress#SinceIffRunning, sdk-turn-progress#SinceIsThisTurn, sdk-turn-progress#HeldPlanIsCurrent
  Tier: pr

## Chaos envelope

- ILEAD-001, ILEAD-004: jitter on agent frames and slow store. The relay
  retries on a backoff and the conversation answers a resent request from
  the first (issue-lead-brief, issue-agent-delivery).
- ILEAD-005: gateway kill and restart while a brief or a comment row is
  owed (issue-lead-brief: spent request read from the record; issue-agent-delivery:
  rows wait in the store and a restart loses none). Nightly only.
- ILEAD-003, ILEAD-006: quiet; the guards sit in one store transaction.
- ILEAD-007: gateway restart while plan updates are in flight
  (turn-progress model). Window clock warps through the injected clock.

## Old checks mapped

| Old file | Outcome it asserted | Replaced by | Needs |
|---|---|---|---|
| stress-steps/issue.mjs | a new lead started with the issue, named after it, runs its brief once and finds the issue as led by it | ILEAD-001 new-lead-runs-its-brief-once, lead-thread-is-named-after-the-issue | agent turn |
| stress-steps/issue.mjs | the lead finds, reads, plans, posts a 16 KiB update and moves to Review at the version it read; issue.read holds each write | ILEAD-002 lead-writes-show-on-the-issue, largest-update-is-answered-as-taken | agent turn |
| stress-steps/issue.mjs | after the hand-off the new lead, sent its own brief, finds the issue; the old lead's late post and move are refused and change nothing | ILEAD-001 handed-thread-gets-its-brief, ILEAD-003 old-lead-late-write-is-refused, new-lead-finds-the-issue | agent turn |
| stress-steps/issueDelivery.mjs | comments racing a hand-off and a running turn reach exactly one lead turn each; the old lead's untaken notes withdrawn, the new lead's taken | ILEAD-004 comment-reaches-the-lead-once, hand-off-moves-untaken-comments | agent turn |
| stress-steps/issueDelivery.mjs | a comment just before a gateway kill still reaches the lead once | ILEAD-005 comment-before-a-kill-reaches-the-lead-once | agent turn, gateway kill (nightly) |
| stress-steps/issueDelivery.mjs | a deleted lead frees the issue | ILEAD-006 deleted-lead-frees-the-issue | gateway only |
| stress-steps/turnProgress.mjs | the owner row counts the lead's run time up on the window's clock; the helper row shows its plan as a bar and 1/3; once both stop, no run time | ILEAD-007 lead-run-time-counts-up, helper-shows-its-plan-progress, stopped-turns-show-no-run-time | window, agent turn |
| issues-board.mjs (page) | an unled task's Hand to an agent offers agents that start a new thread | ILEAD-001 new-lead-runs-its-brief-once (the window's entry point is a generator parameter) | window, agent turn |

## Assumptions for Saurav

- The old projectTabs step asserts "a lead reads as its thread's name, never
  its brief". The brief's first line is the issue's title, so the thread's
  name is the title (issue-lead-brief). ILEAD-001 checks that the name is the
  title; confirm no other label is wanted.
- A comment on a lead that is driven only by other threads or auto-pick
  never rides a turn and expires after a day (issue-agent-delivery, "by the
  owner's choice"). No rule checks that limit; confirm it stays.
