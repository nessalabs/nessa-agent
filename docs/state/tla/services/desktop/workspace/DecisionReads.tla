---- MODULE DecisionReads ----
EXTENDS Naturals

CONSTANTS Reads

VARIABLES asked, outcome, shown, state, returned
vars == <<asked, outcome, shown, state, returned>>

Ids == 1..Reads
Answered == {r \in Ids : outcome[r] = "answered"}
Newest(s) == IF s = {} THEN 0 ELSE CHOOSE r \in s : \A o \in s : o <= r
StateOf(o) == CASE o = "pending" -> "reading"
              [] o = "answered" -> "read"
              [] o = "failed" -> "failed"

TypeOK ==
  /\ asked \in 0..Reads
  /\ outcome \in [Ids -> {"none", "pending", "answered", "failed"}]
  /\ shown \in 0..Reads
  /\ state \in {"none", "reading", "read", "failed"}
  /\ returned \in [Ids -> {"none", "list", "nothing"}]

Init ==
  /\ asked = 0
  /\ outcome = [r \in Ids |-> "none"]
  /\ shown = 0
  /\ state = "none"
  /\ returned = [r \in Ids |-> "none"]

Ask ==
  /\ asked < Reads
  /\ asked' = asked + 1
  /\ outcome' = [outcome EXCEPT ![asked + 1] = "pending"]
  /\ state' = "reading"
  /\ UNCHANGED <<shown, returned>>

Answer(r) ==
  /\ outcome[r] = "pending"
  /\ outcome' = [outcome EXCEPT ![r] = "answered"]
  /\ returned' = [returned EXCEPT ![r] = "list"]
  /\ IF r > shown
       THEN /\ shown' = r
            /\ state' = IF r = asked THEN "read" ELSE state
       ELSE UNCHANGED <<shown, state>>
  /\ UNCHANGED asked

Fail(r) ==
  /\ outcome[r] = "pending"
  /\ outcome' = [outcome EXCEPT ![r] = "failed"]
  /\ returned' = [returned EXCEPT ![r] = "nothing"]
  /\ state' = IF r = asked THEN "failed" ELSE state
  /\ UNCHANGED <<asked, shown>>

Next == Ask \/ \E r \in Ids : Answer(r) \/ Fail(r)

Spec == Init /\ [][Next]_vars

ShowsNewestAnswered == shown = Newest(Answered)

StateIsNewestAsked == asked > 0 => state = StateOf(outcome[asked])

CallerGetsOwnAnswer ==
  \A r \in Ids :
    /\ outcome[r] = "answered" <=> returned[r] = "list"
    /\ outcome[r] = "failed" <=> returned[r] = "nothing"
====
