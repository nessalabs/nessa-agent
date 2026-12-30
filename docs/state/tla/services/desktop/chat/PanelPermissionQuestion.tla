---------------- MODULE PanelPermissionQuestion ----------------
EXTENDS Naturals, FiniteSets, TLC
CONSTANTS Reviews, NoReview
VARIABLES phase, listed, front, settled, covers, shown, job, words, early
vars == <<phase, listed, front, settled, covers, shown, job, words, early>>

SettleFirst == TRUE
CoversAreFrozen == TRUE
AnswersBeforeWords == TRUE
WordsComeBack == TRUE
FrontKeepsPlace == TRUE
WordsStopAnswers == TRUE
Witness == TRUE

Idle == [verb |-> "none", left |-> {}]
Symmetry == Permutations(Reviews)

Init ==
  /\ phase = [r \in Reviews |-> "unasked"]
  /\ listed = {} /\ front = NoReview /\ settled = FALSE /\ covers = {}
  /\ shown = {}
  /\ job = Idle /\ words = "draft" /\ early = "no"

Ask(r) ==
  /\ phase[r] = "unasked"
  /\ phase' = [phase EXCEPT ![r] = "waiting"]
  /\ UNCHANGED <<listed, front, settled, covers, shown, job, words, early>>

Expire(r) ==
  /\ phase[r] = "waiting"
  /\ phase' = [phase EXCEPT ![r] = "closed"]
  /\ UNCHANGED <<listed, front, settled, covers, shown, job, words, early>>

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
     /\ UNCHANGED <<phase, shown, job, words, early>>

Settle ==
  /\ front # NoReview /\ ~settled
  /\ settled' = TRUE /\ shown' = shown \cup {front}
  /\ UNCHANGED <<phase, listed, front, covers, job, words, early>>

Hide ==
  /\ settled /\ settled' = FALSE
  /\ UNCHANGED <<phase, listed, front, covers, shown, job, words, early>>

Choices ==
  /\ front # NoReview
  /\ covers' = IF covers = {} THEN listed ELSE {}
  /\ shown' = shown \cup covers'
  /\ UNCHANGED <<phase, listed, front, settled, job, words, early>>

Ready == front # NoReview /\ job = Idle /\ words # "held" /\ (settled \/ ~SettleFirst)

Press(verb) ==
  /\ Ready
  /\ job' = [verb |-> verb, left |-> {front}]
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, words, early>>

AllowAll ==
  /\ Ready /\ covers # {}
  /\ job' = [verb |-> "allow",
             left |-> IF CoversAreFrozen THEN covers \cap listed ELSE listed]
  /\ job'.left # {}
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, words, early>>

Send ==
  /\ words = "draft" /\ job.verb # "deny"
  /\ words' = "held"
  /\ job' = IF job.verb = "allow" /\ ~WordsStopAnswers THEN job
            ELSE [verb |-> "deny", left |-> IF settled THEN listed ELSE {}]
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, early>>

Answered(r) ==
  /\ r \in job.left
  /\ phase' = [phase EXCEPT ![r] =
       IF @ # "waiting" THEN @ ELSE IF job.verb = "allow" THEN "allowed" ELSE "closed"]
  /\ job' = IF job.left = {r} THEN Idle ELSE [job EXCEPT !.left = @ \ {r}]
  /\ early' = IF job.verb = "allow" /\ words = "held" THEN "allowed" ELSE early
  /\ UNCHANGED <<listed, front, settled, covers, shown, words>>

Failed ==
  /\ job.left # {}
  /\ job' = Idle
  /\ words' = IF words # "held" THEN words ELSE IF WordsComeBack THEN "draft" ELSE "lost"
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, early>>

Deliver ==
  /\ words = "held" /\ (job.left = {} \/ ~AnswersBeforeWords)
  /\ words' = "sent" /\ job' = Idle
  /\ early' = IF \E r \in job.left : phase[r] = "waiting" THEN "sent" ELSE early
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown>>

DeliverRefused ==
  /\ words = "held" /\ job.left = {}
  /\ words' = "draft" /\ job' = Idle
  /\ UNCHANGED <<phase, listed, front, settled, covers, shown, early>>

Next ==
  \/ \E r \in Reviews : Ask(r) \/ Expire(r) \/ Answered(r)
  \/ View \/ Settle \/ Hide \/ Choices
  \/ Press("allow") \/ Press("deny") \/ AllowAll
  \/ Send \/ Failed \/ Deliver \/ DeliverRefused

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
