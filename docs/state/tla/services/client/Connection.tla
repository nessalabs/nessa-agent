---------------- MODULE Connection ----------------
EXTENDS Naturals, FiniteSets
\* Finite safety abstraction; stuttering and incomplete operations are allowed.
VARIABLES phase, attempt, candidate, terminated, closed, answers, quiet, asked, awake, slept, unanswered
link == <<phase, attempt, candidate, terminated, closed>>
silence == <<quiet, asked, awake, slept>>
vars == <<link, silence, answers, unanswered>>
AskAfter == 4
AnswerWithin == 3
Init == phase = "Connected" /\ attempt = 0 /\ candidate = FALSE /\ terminated = FALSE /\ closed = FALSE /\ answers = TRUE /\ quiet = 0 /\ asked = FALSE /\ awake = 0 /\ slept = FALSE /\ unanswered = FALSE
Quieten == quiet' = 0 /\ asked' = FALSE /\ awake' = 0 /\ slept' = FALSE
SameSilence == UNCHANGED <<silence, answers, unanswered>>
Lose == phase = "Connected" /\ attempt = 0 /\ phase' = "Reconnecting" /\ UNCHANGED <<attempt, candidate, terminated, closed>> /\ SameSilence
Attempt == phase = "Reconnecting" /\ attempt < 2 /\ ~candidate /\ attempt' = attempt + 1 /\ candidate' = TRUE /\ terminated' = FALSE /\ UNCHANGED <<phase, closed>> /\ SameSilence
CandidateClosed == phase = "Reconnecting" /\ candidate /\ candidate' = TRUE /\ terminated' = TRUE /\ UNCHANGED <<phase, attempt, closed>> /\ SameSilence
Adopt == phase = "Reconnecting" /\ candidate /\ ~closed /\ ~terminated /\ phase' = "Connected" /\ candidate' = FALSE /\ UNCHANGED <<attempt, terminated, closed>> /\ Quieten /\ answers' = TRUE /\ unanswered' = FALSE
Close == ~closed /\ phase' = "Closed" /\ closed' = TRUE /\ candidate' = FALSE /\ UNCHANGED <<attempt, terminated>> /\ SameSilence
Exhaust == phase = "Reconnecting" /\ attempt = 2 /\ ~candidate /\ phase' = "Closed" /\ closed' = TRUE /\ UNCHANGED <<attempt, candidate, terminated>> /\ SameSilence
RetryDead == phase = "Reconnecting" /\ candidate /\ terminated /\ candidate' = FALSE /\ UNCHANGED <<phase, attempt, terminated, closed>> /\ SameSilence
Vanish == phase = "Connected" /\ answers /\ answers' = FALSE /\ UNCHANGED <<link, silence, unanswered>>
Hear == phase = "Connected" /\ answers /\ Quieten /\ UNCHANGED <<link, answers, unanswered>>
AnswerIsDue == answers /\ asked /\ awake = 1
QuietStep(slowly) ==
  /\ phase = "Connected"
  /\ IF slowly THEN ~slept ELSE ~AnswerIsDue
  /\ UNCHANGED answers
  /\ IF ~asked /\ quiet + 1 = AskAfter
     THEN quiet' = 0 /\ asked' = TRUE /\ awake' = 0 /\ slept' = FALSE /\ UNCHANGED <<link, unanswered>>
     ELSE /\ quiet' = quiet + 1
          /\ asked' = asked
          /\ awake' = IF asked /\ ~slowly THEN awake + 1 ELSE awake
          /\ slept' = (slept \/ slowly)
          /\ IF asked /\ quiet + 1 = AnswerWithin
             THEN phase' = "Reconnecting" /\ attempt' = 0 /\ unanswered' = TRUE /\ UNCHANGED <<candidate, terminated, closed>>
             ELSE UNCHANGED <<link, unanswered>>
Next == RetryDead \/ Lose \/ Attempt \/ CandidateClosed \/ Adopt \/ Close \/ Exhaust \/ Vanish \/ Hear \/ QuietStep(FALSE) \/ QuietStep(TRUE)
Spec == Init /\ [][Next]_vars
TypeOK == phase \in {"Connected", "Reconnecting", "Closed"} /\ attempt \in 0..2 /\ candidate \in BOOLEAN /\ terminated \in BOOLEAN /\ closed \in BOOLEAN /\ answers \in BOOLEAN /\ quiet \in 0..AskAfter /\ asked \in BOOLEAN /\ awake \in 0..AskAfter /\ slept \in BOOLEAN /\ unanswered \in BOOLEAN
NoResurrection == closed => phase = "Closed"
NoDeadAdoption == phase = "Connected" => ~terminated
BoundedAttempts == attempt <= 2
AnsweringGatewayIsKept == unanswered => ~answers
SilenceEndsTheConnection == phase = "Connected" => quiet < (IF asked THEN AnswerWithin ELSE AskAfter)
=============================================================================
