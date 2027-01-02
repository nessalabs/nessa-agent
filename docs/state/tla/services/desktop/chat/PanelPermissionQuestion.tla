---------------- MODULE PanelPermissionQuestion ----------------
EXTENDS Naturals, FiniteSets, TLC
CONSTANTS Reviews, NoReview
VARIABLES phase, listed, front, settled, covers, shown, job, words, early, late
vars == <<phase, listed, front, settled, covers, shown, job, words, early, late>>

SettleFirst == TRUE
CoversAreFrozen == TRUE
WordsComeBack == TRUE
FrontKeepsPlace == TRUE
WordsStopAnswers == TRUE
WordsLeaveQuestions == TRUE
WaitsForLate == TRUE
Witness == TRUE

Idle == [verb |-> "none", left |-> {}, before |-> FALSE]
Symmetry == Permutations(Reviews)

Init ==
  /\ phase = [r \in Reviews |-> "unasked"]
  /\ listed = {} /\ front = NoReview /\ settled = FALSE /\ covers = {}
  /\ shown = {}
  /\ job = Idle /\ words = "draft" /\ early = "no" /\ late = NoReview

Ask(r) ==
  /\ phase[r] = "unasked"
  /\ phase' = [phase EXCEPT ![r] = "waiting"]
  /\ UNCHANGED <<listed, front, settled, covers, shown, job, words, early, late>>

Expire(r) ==
  /\ phase[r] = "waiting"
  /\ phase' = [phase EXCEPT ![r] = "closed"]
  /\ UNCHANGED <<listed, front, settled, covers, shown, job, words, early, late>>

View ==
  LET now == {r \in Reviews : phase[r] = "waiting"}
      stays == front \in now
  IN /\ now # listed
     /\ listed' = now
     /\ \/ /\ stays /\ FrontKeepsPlace
           /\ UNCHANGED <<front, settled, covers>>
        \/ /\ ~stays \/ ~FrontKeepsPlace
           /\ front' \in (IF now = {} THEN {NoReview} ELSE now)
           /\ settled' = IF FrontKeepsPlace THEN FALSE ELSE settled
           /\ covers' = {}
     /\ UNCHANGED <<phase, shown, job, words, early, late>>

Settle ==
  /\ front # NoReview /\ ~settled
  /\ settled' = TRUE /\ shown' = shown \cup {front}
  /\ UNCHANGED <<phase, listed, front, covers, job, words, early, late>>

Hide ==
  /\ settled /\ settled' = FALSE
  /\ UNCHANGED <<phase, listed, front, covers, shown, job, words, early, late>>

Choices ==
  /\ front # NoReview
  /\ covers' = IF covers = {} THEN listed ELSE {}
  /\ shown' = shown \cup covers'
  /\ UNCHANGED <<phase, listed, front, settled, job, words, early, late>>

Ready == front # NoReview /\ job = Idle /\ late = NoReview /\ (settled \/ ~SettleFirst)

Press(verb) ==
  /\ Ready
  /\ job' = [verb |-> verb, left |-> {front}, before |-> FALSE]
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, words, early, late>>

AllowAll ==
  /\ Ready /\ covers # {}
  /\ job' = [verb |-> "allow",
             left |-> IF CoversAreFrozen THEN covers \cap listed ELSE listed,
             before |-> FALSE]
  /\ job'.left # {}
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, words, early, late>>

Send ==
  /\ words = "draft"
  /\ words' = "held"
  /\ IF job = Idle THEN late' = NoReview ELSE late' \in job.left
  /\ job' = IF job # Idle /\ ~WordsStopAnswers THEN [job EXCEPT !.before = TRUE] ELSE Idle
  /\ phase' = IF WordsLeaveQuestions THEN phase
              ELSE [r \in Reviews |-> IF r \in listed /\ phase[r] = "waiting"
                                       THEN "closed" ELSE phase[r]]
  /\ early' = IF phase' # phase THEN "closed" ELSE early
  /\ UNCHANGED <<listed, front, settled, covers, shown>>

LateEnds ==
  /\ late # NoReview
  /\ \E end \in {"allowed", "closed"} :
       phase' = [phase EXCEPT ![late] = IF @ = "waiting" THEN end ELSE @]
  /\ late' = NoReview
  /\ early' = IF words = "sent" THEN "sent" ELSE early
  /\ UNCHANGED <<listed, front, settled, covers, shown, job, words>>

Answered(r) ==
  /\ r \in job.left /\ late = NoReview
  /\ phase' = [phase EXCEPT ![r] =
       IF @ # "waiting" THEN @ ELSE IF job.verb = "allow" THEN "allowed" ELSE "closed"]
  /\ job' = IF job.left = {r} THEN Idle ELSE [job EXCEPT !.left = @ \ {r}]
  /\ early' = IF job.verb = "allow" /\ job.before THEN "allowed" ELSE early
  /\ UNCHANGED <<listed, front, settled, covers, shown, words, late>>

Failed ==
  /\ job.left # {} /\ late = NoReview
  /\ job' = Idle
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, words, early, late>>

Deliver ==
  /\ words = "held" /\ (late = NoReview \/ ~WaitsForLate)
  /\ words' = "sent"
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, job, early, late>>

DeliverRefused ==
  /\ words = "held" /\ late = NoReview
  /\ words' = IF WordsComeBack THEN "draft" ELSE "lost"
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, job, early, late>>

Next ==
  \/ \E r \in Reviews : Ask(r) \/ Expire(r) \/ Answered(r)
  \/ View \/ Settle \/ Hide \/ Choices
  \/ Press("allow") \/ Press("deny") \/ AllowAll
  \/ LateEnds \/ Send \/ Failed \/ Deliver \/ DeliverRefused

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in [Reviews -> {"unasked", "waiting", "allowed", "closed"}]
  /\ listed \subseteq Reviews /\ covers \subseteq Reviews
  /\ front \in Reviews \cup {NoReview}
  /\ settled \in BOOLEAN
  /\ words \in {"draft", "held", "sent", "lost"}

FrontWaits == IF listed = {} THEN front = NoReview ELSE front \in listed
SettledWasShown == settled => front \in shown
AllowedWasShown == \A r \in Reviews : phase[r] = "allowed" => r \in shown
WordsAfterAnswers == early # "sent"
QuestionsKeepWaiting == early # "closed"
NothingAllowedAfterWords == early # "allowed"
WordsKept == words # "lost"
================================================================
