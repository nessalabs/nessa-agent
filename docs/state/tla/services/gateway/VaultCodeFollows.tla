---- MODULE VaultCodeFollows ----
EXTENDS Naturals
VARIABLES sealedTo, relock, account, made, asked, current, late, answer
vars == <<sealedTo, relock, account, made, asked, current, late, answer>>

None == 0
Others == 3
Codes == 1..3

TypeOK ==
  /\ sealedTo \in 0..3 /\ account \in 0..3 /\ made \in 0..2
  /\ asked \in 0..3 /\ late \in 0..3 /\ answer \in 0..3
  /\ relock \in BOOLEAN /\ current \in BOOLEAN

Init ==
  /\ sealedTo = None /\ relock = FALSE /\ made = 0
  /\ account \in {None, Others}
  /\ asked = None /\ current = TRUE /\ late = None /\ answer = None

NewCode ==
  /\ made < 2
  /\ made' = made + 1 /\ sealedTo' = made + 1 /\ relock' = TRUE
  /\ UNCHANGED <<account, asked, current, late, answer>>

UseThePersonsCode ==
  /\ account # None /\ sealedTo # account
  /\ sealedTo' = account
  /\ UNCHANGED <<relock, account, made, asked, current, late, answer>>

Send ==
  /\ relock /\ asked = None /\ answer = None
  /\ asked' = sealedTo /\ current' = TRUE
  /\ UNCHANGED <<sealedTo, relock, account, made, late, answer>>

GiveUp ==
  /\ asked # None
  /\ late' = (IF current THEN asked ELSE late) /\ asked' = None
  /\ UNCHANGED <<sealedTo, relock, account, made, current, answer>>

CloudLocks ==
  /\ asked # None /\ current
  /\ account' = asked /\ asked' = None /\ late' = None
  /\ answer' \in {asked, None}
  /\ UNCHANGED <<sealedTo, relock, made, current>>

CloudRefuses ==
  /\ asked # None /\ ~current /\ asked' = None
  /\ UNCHANGED <<sealedTo, relock, account, made, current, late, answer>>

LateArrives ==
  /\ late # None
  /\ account' = late /\ late' = None /\ current' = FALSE
  /\ UNCHANGED <<sealedTo, relock, made, asked, answer>>

Hear ==
  /\ answer # None /\ answer' = None
  /\ relock' = (relock /\ answer # sealedTo)
  /\ UNCHANGED <<sealedTo, account, made, asked, current, late>>

Next ==
  \/ NewCode \/ UseThePersonsCode \/ Send \/ GiveUp
  \/ CloudLocks \/ CloudRefuses \/ LateArrives \/ Hear

Spec == Init /\ [][Next]_vars

AccountFollowsTheCode == (sealedTo # None /\ account # sealedTo) => relock
====
