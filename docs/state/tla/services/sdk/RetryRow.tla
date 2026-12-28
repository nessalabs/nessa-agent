---------------- MODULE RetryRow ----------------
EXTENDS Naturals, Sequences
\* One person's message and the chain of tries the gateway sends for it.
\* Each try runs, then completes, fails for a passing reason (a retry can fix
\* it), fails for good (sign-in, refusal), is stopped by the person, or is
\* stopped by the host before the agent was given its words (unsent). A
\* passing failure or an unsent try leaves the work owed while the chain has a successor left
\* (Resumption::MAX_RESUMES) and nothing moved past it: the gateway sends the
\* next try after its backoff. The person can send a new message, which moves
\* past an owed failure; the host can decline an owed failure. The retry
\* loop can give up on a conversation it could not open `attempts` times in
\* a row (`spent`), leaving it to its next opening, which takes it up again.
\*
\* The projection publishes, per try, its status, `resumedFrom` and the
\* history's owed rule; the gateway keeps `retryOwed` only while the retry
\* loop will send the try (`failure_retry`). The window folds the chain into
\* one message and derives the caption and the failure mark from the newest
\* try alone (`model/retry.ts`). The rules below hold that fold to the truth.
\*
\* A try's scheduling log holds two facts. Its ending edge, the first edge
\* that left Queued or Running, says how the try ended. A later NotResumed
\* edge, which the host appends when it declines the owed work or finds the
\* chain spent, says only that no try follows. The projection reads a try's
\* status from the ending edge (`InvocationRecord::ending`), so the later
\* edge never turns a failure into a stop.
CONSTANT MaxResumes
VARIABLES tries, moved, edges, spent
vars == <<tries, moved, edges, spent>>
Status == {"running", "completed", "passing", "final", "stopped", "unsent"}
LeavesWork == {"passing", "unsent"}
Latest == tries[Len(tries)]
\* `edges` is the newest try's saved scheduling log from its ending edge on:
\* empty while it runs, then the stage of the ending edge, then the stage of
\* a NotResumed edge if the host records one.
EndingStage == IF edges = <<>> THEN "open" ELSE edges[1]
LastStage == IF edges = <<>> THEN "open" ELSE edges[Len(edges)]
declined == Len(edges) > 1
\* What the projection publishes as the newest try's status: a stop when the
\* stage it reads is Cancelled, else what the try's result says.
Shown == IF EndingStage = "cancelled" THEN "stopped" ELSE Latest
\* The history's owed rule (`owed_turn_ids` with a successor left).
HistoryOwed ==
  /\ Latest \in LeavesWork
  /\ Len(tries) <= MaxResumes
  /\ ~moved /\ ~declined
\* The truth: a try will follow by itself.
Owed == HistoryOwed /\ ~spent
\* What the gateway publishes: the history's mark, kept only while the
\* retry loop holds it.
RetryOwed == HistoryOwed /\ ~spent
\* The agent was given the words in no try, a newer message went past it (`moved`,
\* which a usage limit ahead of it counts as too), and
\* nobody decided about it. A decision can be a person's stop, so it says no more.
NeverGiven == \A i \in 1..Len(tries) : tries[i] = "unsent"
NotSent == NeverGiven /\ moved /\ ~declined
Caption ==
  IF RetryOwed THEN "waiting"
  ELSE IF NotSent THEN "unsent"
  ELSE IF Shown \in {"passing", "final"} THEN "failed"
  ELSE IF Len(tries) = 1 THEN "none"
  ELSE IF Shown = "running" THEN "running"
  ELSE IF Shown = "completed" THEN "recovered"
  ELSE "stopped"
Ended == Latest # "running"
\* A failure is said in one place, the caption above the person's message
\* (Saurav, 2026-12-02): the reply under it draws no Failed line of its own.
FailedInCaption == Caption = "failed"
FailedUnderReply == FALSE
\* How many failure marks the person sees for this message.
FailureMarks ==
  (IF FailedInCaption THEN 1 ELSE 0) + (IF FailedUnderReply THEN 1 ELSE 0)
\* How many copies of the person's words are shown: the chain is one row.
Bubbles == 1

Init == tries = <<"running">> /\ moved = FALSE /\ edges = <<>> /\ spent = FALSE
\* A stop, by a person or by the host, ends a try on a Cancelled edge; every
\* other end settles it.
Settle(s) ==
  /\ Latest = "running"
  /\ tries' = [tries EXCEPT ![Len(tries)] = s]
  /\ edges' = <<IF s \in {"stopped", "unsent"} THEN "cancelled" ELSE "settled">>
  /\ UNCHANGED <<moved, spent>>
\* The gateway's retry loop: due, opened, the owed try is resumed.
Resume ==
  /\ Owed
  /\ tries' = Append(tries, "running")
  /\ edges' = <<>>
  /\ UNCHANGED <<moved, spent>>
\* A newer message from the person moves past an owed failure.
MoveOn ==
  /\ ~moved /\ Ended
  /\ moved' = TRUE
  /\ UNCHANGED <<tries, edges, spent>>
\* The host declines an owed failure (NotResumed).
Decline ==
  /\ Owed
  /\ edges' = Append(edges, "cancelled")
  /\ UNCHANGED <<tries, moved, spent>>
\* The retry loop takes up a failure whose chain is spent: the SDK records
\* NotResumed on it and leaves it ended (`Resumed::Exhausted`).
Exhaust ==
  /\ Latest \in LeavesWork /\ Len(tries) = MaxResumes + 1
  /\ ~moved /\ ~declined
  /\ edges' = Append(edges, "cancelled")
  /\ UNCHANGED <<tries, moved, spent>>
\* The retry loop could not open the conversation `attempts` times in a row.
GiveUp ==
  /\ Owed
  /\ spent' = TRUE
  /\ UNCHANGED <<tries, moved, edges>>
\* The conversation's next opening takes the owed work up again.
Reopen ==
  /\ spent /\ HistoryOwed
  /\ spent' = FALSE
  /\ UNCHANGED <<tries, moved, edges>>
Next ==
  \/ \E s \in Status \ {"running"} : Settle(s)
  \/ Resume \/ MoveOn \/ Decline \/ Exhaust \/ GiveUp \/ Reopen
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ tries \in Seq(Status) /\ Len(tries) \in 1..(MaxResumes + 1)
  /\ \A i \in 1..(Len(tries) - 1) : tries[i] \in LeavesWork
  /\ moved \in BOOLEAN /\ spent \in BOOLEAN
  /\ edges \in Seq({"settled", "cancelled"}) /\ Len(edges) <= 2
  /\ (edges = <<>>) <=> (Latest = "running")
\* How a try ended is never rewritten by a later decision about its work:
\* whatever edges follow, the status published is the one its result gave.
EndKept == Shown = IF Latest = "unsent" THEN "stopped" ELSE Latest
\* The gateway appends NotResumed only to a try that ended owing work, never
\* to one a person stopped or that is still running.
DeclinedIsEnded == declined => 
  /\ Latest \in LeavesWork
  /\ edges[1] = IF Latest = "unsent" THEN "cancelled" ELSE "settled"
\* The chain never runs past its successors.
TriesBounded == Len(tries) <= MaxResumes + 1
\* One message, one bubble, at most one failure mark, however many tries.
OneRow == Bubbles = 1 /\ FailureMarks <= 1
\* The caption waits exactly when the gateway will send another try.
WaitingIsOwed == (Caption = "waiting") <=> (Ended /\ Owed)
\* A failure the gateway will retry is never drawn as the message's end.
NoFailureWhileOwed == Owed => FailureMarks = 0
\* Once no retry follows, a failed newest try is said once.
FinalFailureShown ==
  (Latest \in {"passing", "final"} /\ ~Owed) => FailureMarks = 1
\* A first try that did not fail and will not be retried has no caption.
FirstTryQuiet ==
  (Len(tries) = 1 /\ ~Owed /\ Latest \notin {"passing", "final", "unsent"}) => Caption = "none"
\* "Not sent" is said exactly when the agent was given the words in no try and
\* a newer message left them behind, so a message that may have reached it never says so.
NotSentIsTrue ==
  (Caption = "unsent") <=>
    ((\A i \in 1..Len(tries) : tries[i] = "unsent")
      /\ moved /\ ~declined)
\* "Retried" is said only for a chain that had more than one try.
RecoveredMeansRetried == Caption = "recovered" => Len(tries) > 1
=============================================================================
