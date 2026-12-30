---------------- MODULE PanelPermissionQuestion ----------------
EXTENDS Naturals, FiniteSets, TLC
CONSTANTS Reviews, NoReview
VARIABLES phase, listed, front, settled, covers, shown, job, words, early, late, owed
vars == <<phase, listed, front, settled, covers, shown, job, words, early, late, owed>>

SettleFirst == TRUE
CoversAreFrozen == TRUE
AnswersBeforeWords == TRUE
WordsComeBack == TRUE
FrontKeepsPlace == TRUE
WordsStopAnswers == TRUE
EveryRouteTurnsDown == TRUE
LoadedNotSettled == TRUE
WaitsForLate == TRUE
Witness == TRUE

Idle == [verb |-> "none", left |-> {}]
Symmetry == Permutations(Reviews)

Init ==
  /\ phase = [r \in Reviews |-> "unasked"]
  /\ listed = {} /\ front = NoReview /\ settled = FALSE /\ covers = {}
  /\ shown = {}
  /\ job = Idle /\ words = "draft" /\ early = "no" /\ late = NoReview /\ owed = {}

Ask(r) ==
  /\ phase[r] = "unasked"
  /\ phase' = [phase EXCEPT ![r] = "waiting"]
  /\ UNCHANGED <<listed, front, settled, covers, shown, job, words, early, late, owed>>

Expire(r) ==
  /\ phase[r] = "waiting"
  /\ phase' = [phase EXCEPT ![r] = "closed"]
  /\ UNCHANGED <<listed, front, settled, covers, shown, job, words, early, late, owed>>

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
     /\ UNCHANGED <<phase, shown, job, words, early, late, owed>>

Settle ==
  /\ front # NoReview /\ ~settled
  /\ settled' = TRUE /\ shown' = shown \cup {front}
  /\ UNCHANGED <<phase, listed, front, covers, job, words, early, late, owed>>

Hide ==
  /\ settled /\ settled' = FALSE
  /\ UNCHANGED <<phase, listed, front, covers, shown, job, words, early, late, owed>>

Choices ==
  /\ front # NoReview /\ words = "draft"
  /\ covers' = IF covers = {} THEN listed ELSE {}
  /\ shown' = shown \cup covers'
  /\ UNCHANGED <<phase, listed, front, settled, job, words, early, late, owed>>

Ready == front # NoReview /\ job = Idle /\ words # "held" /\ (settled \/ ~SettleFirst)

Press(verb) ==
  /\ Ready
  /\ job' = [verb |-> verb, left |-> {front}]
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, words, early, late, owed>>

AllowAll ==
  /\ Ready /\ covers # {}
  /\ job' = [verb |-> "allow",
             left |-> IF CoversAreFrozen THEN covers \cap listed ELSE listed]
  /\ job'.left # {}
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, words, early, late, owed>>

Send ==
  /\ words = "draft"
  /\ words' = "held" /\ owed' = listed
  /\ IF job = Idle THEN late' = NoReview ELSE late' \in job.left
  /\ \E left \in (IF EveryRouteTurnsDown THEN {listed} ELSE {listed, {}}) :
       job' = IF job.verb = "allow" /\ ~WordsStopAnswers THEN job
              ELSE [verb |-> "deny", left |-> IF settled \/ LoadedNotSettled THEN left ELSE {}]
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, early>>

LateEnds ==
  /\ late # NoReview
  /\ \E end \in {"allowed", "closed"} :
       phase' = [phase EXCEPT ![late] = IF @ = "waiting" THEN end ELSE @]
  /\ late' = NoReview
  /\ early' = IF words = "sent" THEN "sent" ELSE early
  /\ UNCHANGED <<listed, front, settled, covers, shown, job, words, owed>>

Answered(r) ==
  /\ r \in job.left /\ late = NoReview
  /\ phase' = [phase EXCEPT ![r] =
       IF @ # "waiting" THEN @ ELSE IF job.verb = "allow" THEN "allowed" ELSE "closed"]
  /\ job' = IF job.left = {r} THEN Idle ELSE [job EXCEPT !.left = @ \ {r}]
  /\ early' = IF job.verb = "allow" /\ words = "held" THEN "allowed" ELSE early
  /\ owed' = owed \ {r}
  /\ UNCHANGED <<listed, front, settled, covers, shown, words, late>>

Failed ==
  /\ job.left # {} /\ late = NoReview
  /\ job' = Idle /\ owed' = {}
  /\ words' = IF words # "held" THEN words ELSE IF WordsComeBack THEN "draft" ELSE "lost"
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, early, late>>

Deliver ==
  /\ words = "held" /\ (job.left = {} \/ ~AnswersBeforeWords)
  /\ late = NoReview \/ ~WaitsForLate
  /\ words' = "sent" /\ job' = Idle
  /\ early' = IF \E r \in owed : phase[r] = "waiting" THEN "sent" ELSE early
  /\ owed' = {}
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, late>>

DeliverRefused ==
  /\ words = "held" /\ job.left = {} /\ late = NoReview
  /\ owed' = {}
  /\ words' = "draft" /\ job' = Idle
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, early, late>>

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
NothingAllowedAfterWords == early # "allowed"
WordsKept == words # "lost"
================================================================
