---------------- MODULE GroupAccess ----------------
EXTENDS Naturals, FiniteSets
\* Finite safety abstraction: P reaching a channel owned by a person or a group.
\* Two clocks decide access: the auth registry (P's groups and whether P is
\* active) and the conversation store (who owns the channel). G2 sits under G1
\* under the root. Group structure itself is GroupRegistry's subject.

Parent == [g2 |-> "g1", g1 |-> "root"]
Owners == [kind : {"group"}, id : {"root", "g1", "g2"}] \cup [kind : {"person"}, id : {"p", "a"}]

VARIABLES inG1, inG2, active, owner, turnOn, turnOk, streamOn, callBad, pageBad, transferBad

vars == <<inG1, inG2, active, owner, turnOn, turnOk, streamOn, callBad, pageBad, transferBad>>

Closure ==
  IF ~active THEN {}
  ELSE {"root"} \cup (IF inG1 THEN {"g1"} ELSE {}) \cup (IF inG2 THEN {"g2", Parent["g2"]} ELSE {})

In(cl, o) ==
  \/ o.kind = "person" /\ o.id = "p" /\ active
  \/ o.kind = "group" /\ o.id \in cl

Can == In(Closure, owner)

Init ==
  /\ inG1 = FALSE /\ inG2 = TRUE /\ active = TRUE
  /\ owner = [kind |-> "group", id |-> "g2"]
  /\ turnOn = FALSE /\ turnOk = FALSE /\ streamOn = FALSE
  /\ callBad = FALSE /\ pageBad = FALSE /\ transferBad = FALSE

Work == <<turnOn, turnOk, streamOn>>
Flags == <<callBad, pageBad, transferBad>>

SetG1(b) ==
  /\ active /\ inG1 # b /\ inG1' = b
  /\ UNCHANGED <<inG2, active, owner, Work, Flags>>

SetG2(b) ==
  /\ active /\ inG2 # b /\ inG2' = b
  /\ UNCHANGED <<inG1, active, owner, Work, Flags>>

Disable ==
  /\ active /\ active' = FALSE /\ inG1' = FALSE /\ inG2' = FALSE
  /\ UNCHANGED <<owner, Work, Flags>>

TransferByP(o) ==
  /\ o # owner
  /\ In(Closure, owner)
  /\ In(Closure, o)
  /\ owner' = o
  /\ transferBad' = (transferBad \/ ~(In(Closure, owner) /\ In(Closure, o)))
  /\ UNCHANGED <<inG1, inG2, active, Work, callBad, pageBad>>

AdminReassign(o) ==
  /\ owner.kind = "person" /\ owner.id = "p" /\ ~active
  /\ o.kind = "group"
  /\ owner' = o
  /\ UNCHANGED <<inG1, inG2, active, Work, Flags>>

OthersMove(o) ==
  /\ o # owner
  /\ ~In(Closure, owner)
  /\ owner.kind = "person" => owner.id = "a"
  /\ owner' = o
  /\ UNCHANGED <<inG1, inG2, active, Work, Flags>>

StartTurn ==
  /\ ~turnOn /\ Can
  /\ turnOn' = TRUE /\ turnOk' = TRUE
  /\ UNCHANGED <<inG1, inG2, active, owner, streamOn, Flags>>

ToolCall ==
  /\ turnOn
  /\ LET ok == In(Closure, owner) IN
       /\ callBad' = (callBad \/ (ok /\ ~Can))
       /\ turnOn' = ok
  /\ UNCHANGED <<inG1, inG2, active, owner, turnOk, streamOn, pageBad, transferBad>>

Subscribe ==
  /\ ~streamOn /\ "g2" \in Closure
  /\ streamOn' = TRUE
  /\ UNCHANGED <<inG1, inG2, active, owner, turnOn, turnOk, Flags>>

StreamPage ==
  /\ streamOn
  /\ "g2" \in Closure
  /\ pageBad' = (pageBad \/ "g2" \notin Closure)
  /\ UNCHANGED <<inG1, inG2, active, owner, Work, callBad, transferBad>>

StreamEnd ==
  /\ streamOn /\ "g2" \notin Closure
  /\ streamOn' = FALSE
  /\ UNCHANGED <<inG1, inG2, active, owner, turnOn, turnOk, Flags>>

Next ==
  \/ \E b \in BOOLEAN : SetG1(b) \/ SetG2(b)
  \/ Disable
  \/ \E o \in Owners : TransferByP(o) \/ AdminReassign(o) \/ OthersMove(o)
  \/ StartTurn \/ ToolCall \/ Subscribe \/ StreamPage \/ StreamEnd

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ inG1 \in BOOLEAN /\ inG2 \in BOOLEAN /\ active \in BOOLEAN
  /\ owner \in Owners
  /\ turnOn \in BOOLEAN /\ turnOk \in BOOLEAN /\ streamOn \in BOOLEAN
  /\ callBad \in BOOLEAN /\ pageBad \in BOOLEAN /\ transferBad \in BOOLEAN

NoAccessAfterRemoval == ~callBad /\ ~pageBad

RootAlways == active => "root" \in Closure

TransferByMember == ~transferBad
=============================================================================
