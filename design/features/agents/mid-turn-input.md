# Messages sent into a running turn, and Stop, on every agent

## User intent

A person types while an agent works. The message reaches the agent in the
turn that is running, whichever agent it is, and gets an answer. When the
person presses Stop, the turn and everything they sent into it end, and none
of it shows up later in another reply. Saurav chose this on 2026-12-07: a
message typed mid-turn joins the running turn on every agent, rather than
waiting for the turn to end.

The adapters do not give this on their own. Sent as a second prompt, a Codex
message is folded into the running turn and the first prompt is never
answered. A Claude steer sent while the agent waits on a permission can still
run after Stop. A Codex steer that finds no running turn starts a turn of its
own that no prompt answer ever ends. The statechart and model are
[sdk-mid-turn-input](../../../docs/state/services/sdk/mid-turn-input.md) and
[its Codex page](../../../docs/state/services/sdk/mid-turn-input-codex.md).

## Observations and assumptions

- Seen on real runs on 2026-12-07 with the pinned claude-agent-acp 0.76.0 and
  codex-acp 1.12.0 (codex 0.154.0), and with the mock agents under the real
  adapters. Both adapters advertise `_meta.steering.supported` and answer
  `_session/steering`.
- claude-agent-acp honours `_meta.steering.idleBehavior: "promptRequired"`;
  codex-acp ignores it and answers `startedNewTurn`.
- The adapter writes replies, prompt answers, its own requests and updates on
  one ordered pipe. A permission or question read before a steer's reply was
  open when the adapter took the steer, or could have been.
- Restarting the adapter process drops everything it had not yet written and
  ends anything it was running. The session reopens from its saved history.
- These hold for the pinned versions. A pin change re-runs the agent goldens
  and the mid-turn stress steps before it merges.

## Requirements

- **MIDTURN-001** [model]: Nessa sends a prompt only when no turn is open, no steer waits for its reply and no restart is owed, so an agent never holds two prompts.
  Model rules: sdk-mid-turn-input#NoFold, sdk-mid-turn-input-codex#NoFold
  Required scenarios: a-message-typed-mid-turn-is-not-sent-as-a-prompt, a-prompt-waits-for-a-steer-reply, a-prompt-waits-for-an-owed-restart
- **MIDTURN-002** [model]: A message typed while a turn runs is steered into it, one steer at a time, on every agent that advertises steering, only while the turn runs and no permission or question from the agent is open. A message typed after Stop or while nothing runs is an ordinary next prompt.
  Model rules: sdk-mid-turn-input#NoFold, sdk-mid-turn-input#NoLeak
  Required scenarios: claude-steers-mid-turn, codex-steers-mid-turn, a-steer-waits-for-an-open-permission, a-message-typed-after-stop-is-a-next-prompt
- **MIDTURN-003** [model]: Every message gets exactly one ending: answered with the turn it joined, answered as its own next prompt, cancelled by Stop, or failed (shown as "may not have reached the agent") when the agent may hold it outside any turn Nessa owns. A message the agent took nothing of (`promptRequired`, or still waiting to be steered when the turn ends) goes as the next prompt. A message counted as answered was part of a turn the agent finished.
  Model rules: sdk-mid-turn-input#NothingStranded, sdk-mid-turn-input#AnsweredRan, sdk-mid-turn-input-codex#NothingStranded, sdk-mid-turn-input-codex#AnsweredRan
  Required scenarios: injected-message-answered-with-its-turn, prompt-required-goes-next, unsent-at-turn-end-goes-next
- **MIDTURN-004** [model]: Output shown in a turn comes only from that turn's prompt or a message that joined it. Output that arrives with no turn open, or after Stop, is never shown: once a restart is owed it is dropped, and otherwise the binding closes the agent it can no longer trust, which fails no message.
  Model rules: sdk-mid-turn-input#NoLeak, sdk-mid-turn-input-codex#NoLeak
  Required scenarios: stray-output-after-stop-is-dropped, output-of-a-stopped-turn-never-reaches-the-next
- **MIDTURN-005** [model]: Stop ends the turn and every message that joined it or waits to, and reaches a steer still waiting after its turn ended. A message whose steer still waits for its reply ends failed as in MIDTURN-003, since the agent may have taken it; the adapter close makes sure it never runs. When the agent may run input past a cancel (a steer waits for its reply, or Claude was steered in this turn) the binding closes the adapter at once instead of sending `session/cancel`.
  Model rules: sdk-mid-turn-input#NothingStranded, sdk-mid-turn-input#NoLeak, sdk-mid-turn-input#CancelledNeverRuns, sdk-mid-turn-input-codex#CancelledNeverRuns
  Required scenarios: stop-after-steer-cancels-both, stop-while-steer-waits, stop-reaches-a-steer-after-its-turn-ended
- **MIDTURN-006** [model]: When the agent may still hold input Nessa has ended, the binding closes it as soon as no turn runs, with no backoff, and the next message opens it again; nothing more is sent to the old one: the adapter close on Stop in MIDTURN-005, and a steer answered `startedNewTurn`, answered `injected` once the turn had ended, or not answered in time. Reading a question from the agent owes no restart, nor does Stop of a Codex turn whose steers were all answered.
  Model rules: sdk-mid-turn-input#NoFold, sdk-mid-turn-input#NoLeak, sdk-mid-turn-input-codex#NoFold
  Required scenarios: codex-started-new-turn-restarts, steer-then-stop-restarts, late-injected-restarts, steer-timeout-restarts
- **MIDTURN-007** [model]: A failed message is never given to the agent again, since the agent may already hold it in its saved history.
  Model rules: sdk-mid-turn-input#NoRegive, sdk-mid-turn-input-codex#NoRegive
  Required scenarios: failed-steer-is-not-resent
- **MIDTURN-008** [model]: The conversation view lists a message that joined a turn only beside that turn. When the window or its size bound lets a turn go, every message that joined it goes too; the running turn and what joined it stay; and a message whose turn falls before the newest records the view is folded from is left out. So a reader can always tell whether a listed joined message has ended.
  Model rules: sdk-mid-turn-input-window#JoinedWithTurn, sdk-mid-turn-input-window#RestReadsEnded, sdk-mid-turn-input-window#RunningListed
  Required scenarios: joined-message-leaves-with-its-turn, joined-message-of-a-turn-not-folded-in-is-left-out, joined-to-the-running-turn-stays
- **MIDTURN-009** [test]: A message that joined a turn is drawn where it joined: after what the agent had written when it arrived, and before what it wrote afterwards. One that arrived before the answer began stands above the whole answer. One that arrived in the middle of a message the agent named (`messageId`) stands after that message, so no message is cut in half; text the agent did not name is cut at the place itself. The answer's later pieces keep one turn: how it ended and its plan stand once, after the last piece, and a note, a model switch or an unreadable line left after a joined message stands below the whole answer in the main window, since nothing saved says where in the answer it came. `answerRuns` in `src/conversation/model/joined-messages.ts` is the one owner of the place, for the panel and the main window. A joined message whose turn is not listed, or with nothing to show, cuts no answer.
  Required scenarios: joined-before-the-answer-stands-above-it, joined-mid-answer-stands-between, joined-inside-a-named-message-stands-after-it, how-it-ended-stands-last, what-came-after-the-turn-stands-below-it

  | Joined when | What the chat shows, top to bottom |
  | --- | --- |
  | before any output | the turn's message, the joined message, the answer |
  | between two pieces | the turn's message, first piece, the joined message, second piece |
  | inside a named message | the turn's message, that whole agent message, the joined message, the rest |
  | after all output so far | the turn's message, the answer so far, the joined message; later output goes below |

- **MIDTURN-010** [model]: Stop ends the turn even when the agent never answers the cancel. The agent has the shutdown grace, counted from the first stop of that turn, to end it. After that the binding closes the adapter, the turn ends cancelled, and the next message opens it again. The same wait holds for a refusal that the agent ends its turn for, such as Codex's `cancel`, and for a stop by a review's deadline.
  Model rules: sdk-mid-turn-input#NoFold, sdk-mid-turn-input#NothingStranded, sdk-mid-turn-input-codex#NoFold
  Required scenarios: a-stop-the-agent-never-answers-closes-it-and-the-next-message-runs, a-chosen-codex-cancel-that-is-never-answered-closes-the-agent, a-review-deadline-stop-that-is-never-answered-closes-the-agent, a-setting-changed-after-stop-does-not-move-the-end-of-the-turn, a-close-after-stop-keeps-its-own-grace, stop-ends-a-frozen-agents-turn

  | Agent's answer | Second Stop | What happens |
  | --- | --- | --- |
  | within the grace | any | the turn ends as answered, the agent stays |
  | none | none | at the end of the grace the agent is closed, the turn is cancelled |
  | none | within the grace | the same moment; the wait does not start again |
  | none | the person closes the chat first | the close wins with its own grace and its own cause |

  | A setting is changed (model, approval mode) | What happens |
  | --- | --- |
  | after Stop, and the agent answers neither | the turn ends cancelled at the end of the same grace, and the change fails |
  | before Stop, and the agent does not answer it | Stop waits for the change; the change's own limit (5 seconds) closes the agent, and the turn ends failed |

## Review decisions

- Round 1 (independent review, 2026-12-07): four blockers, all from one
  cause: the first model let the adapter's state and Nessa's view change in
  the same step (a steer was taken and answered at once, a question was
  answered at once) and let typing and Stop happen only while a turn ran.
  The model now has the adapter take a steer and reply in separate steps,
  puts every Claude steer on the adapter's input queue first, and lets the
  person type and stop at any moment. Fixes: any steer followed by Stop owes
  a restart; no steer into a stopping turn; Stop reaches a steer still
  waiting after its turn; an interrupted message is resumed, never re-sent;
  a steer timeout is an ending; `AnsweredRan` added.
- Round 2 (independent review, 2026-12-07): two blockers and several highs,
  again from one cause: the model kept what the agent already holds only in
  the adapter, so a restart forgot it, and resuming an interrupted message
  gave the agent the same input twice; and a plain cancel could leave
  Claude's queued steer to run after Stop. Structural change: the model
  records what was given to the agent across restarts (`NoRegive`) and what
  a cancelled message still waits on (`CancelledNeverRuns`). Fixes: a
  message that may have reached the agent ends failed instead of being
  resumed; Stop closes the adapter when it may outlive a cancel; a restart
  is owed only in those cases (not on reading a question); the restart is
  the binding's own, through the single "session takes no prompt" owner,
  with no backoff; `cancel_turn` reaches a pending steer. One proposed
  control (Codex Stop while a steer waits, with a plain cancel) broke no
  rule: the late reply already owes a restart, so the adapter close there
  only makes Stop read as cancelled on both agents.
- Implementation (2026-12-07): four choices the model leaves open, each
  inside its rules. A steer still waiting at Stop ends failed, not
  cancelled: its reply never came, so the person is told it may not have
  reached the agent, and it is never sent again (`NoRegive`). A steer with
  no reply in time leaves its turn running, and the restart comes when that
  turn ends. An idle binding that owes a restart closes the adapter at once
  rather than waiting for the next message. Output with no turn open is
  dropped only once a restart is owed; before that it closes the agent, as
  output nobody asked for always has.
- Code review round 1 (independent, 2026-12-07): two highs, four mediums,
  two lows. Structural cause of the highs: a steer's ending and Stop's
  choice to close each had more than one owner. Now one function ends every
  sent-and-unconfirmed steer (no reply in time, a reply outside the turn,
  output of a turn the agent started for it, a failed reply, Stop, worker
  teardown) as `steering_unconfirmed`, and Stop's close is read after every
  command in every branch of the worker's loop. Stop also closes once a
  restart is owed. The window steers only while a turn runs and nothing
  waits ahead of the message, so nothing typed later overtakes a queued
  message, and it shows `steering_unconfirmed` as "May not have reached the
  agent" with no Send again. Left as is: a mid-turn message that falls back
  to the queue does not pick up waiting notes; Kiro and OpenCode advertise
  no steering, so their cancel answer is unchecked until they do.
- Code review round 2 (independent, 2026-12-07): the worker side held; one
  structural gap above it: whether a steer reached the agent was known only
  inside the worker, while resumption, the stop path and the service's
  "offer again" rule decided re-sending from the error alone. Now a message
  steered into a running turn that never ran as a turn of its own is never
  owed by resumption, and a steer handed to the provider that ends `Closed`
  (a stop that raced its reply) ends `steering_unconfirmed`. Output Codex
  writes for a turn it started itself while a turn is held is dropped.
  Accepted: a steer that fell back to the queue and was cut off by a restart
  before it ran is not resumed (the person sees it as not sent), and a
  message typed in the instant between Stop and the window learning of it
  may be refused once as closed.
- Codex review rounds 2 and 3 (2026-12-07): both findings were frames of the
  agent's own turn reaching the held turn by a path the detached check did
  not cover (a late startedNewTurn reply, then plans, reviews and questions).
  Structural change: one worker rule, "this frame speaks for another turn"
  (a stopped prompt, an expired stop, or a turn the agent started itself),
  now gates every turn-scoped frame: output and plans are dropped, reviews
  and questions are cancelled. The host's "did the steer reach the agent"
  rule also moved to its owners: the provider's own answer stands, and only
  a close that cut the wait after the provider took the steer ends it
  `steering_unconfirmed`; a close before that stays `closed`.
- Main chaos check, 2026-12-07 (after the merge): a read failed with
  "Injected conversation state is incomplete". A steer that waited, or fell
  back to a turn of its own, kept the event offset saved at admission while
  naming no target; once the window steered every mid-turn message, chaos
  reached it. Structural cause: the view's status, target and offset were
  each derived in a different place. One function (`injected_place` in the
  projection) now decides all three together: target and offset exactly
  while the message is injected.
- Main CI, 2026-12-07 (third finding after the merge, so the loop stopped
  and re-read the model): the conversation smoke expected a message sent
  while a review was open to be steered, and chaos waited for an ending of
  their own for messages that joined a turn. The product follows the model
  in both: MIDTURN-002 sends nothing during a review (`queued`, then its own
  turn), and MIDTURN-003 ends a joined message with its turn, which the view
  records once on the turn (`injected` + `steeringTarget`). Structural cause:
  every reader re-derived "has this message ended" and none followed the
  joined turn. One reader rule now does (`messageEnded` in
  scripts/mcp-test-server/evidence.mjs), used by chaos and stress, with
  probes that fail if a stuck joined message reads as ended or a finished
  one reads as stuck. The smoke asserts `queued` and the later own turn.
- Round 4 (main chaos seed 2 after #1959, 2026-12-08): joined messages still
  never came to rest. Reproduced locally (4 of 5 runs) and read from the view:
  each stuck message named a turn the view no longer listed. The view kept its
  newest 24 rows by letting the oldest go one at a time, so a turn left while
  a message that joined it stayed; restarts made it likely, since each resumed
  turn takes a row. Structural cause: the window had no rule for rows that
  belong together. MIDTURN-008 adds one (`leaving_together`, used by both the
  count and the size bound), modelled in MidTurnInputWindow.tla with three
  probes, and tested over every place of a turn and its message in a history
  longer than the window. An independent review of the first cut found that
  dropping strays inside `Projection::record` also ran for each record of an
  earlier-turns page and broke those reads, that the gap flags marked a pair
  leaving from the start as a gap, and that the size bound could empty the
  view: the stray check moved to the fold, flags follow whether the rows left
  from the start, and the last turn stays.
