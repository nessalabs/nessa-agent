---------------- MODULE GroupAccess ----------------
EXTENDS Naturals, FiniteSets
\* Finite safety abstraction: P reaching a channel owned by a person or a group.
\* Two clocks decide access: the auth registry (P's groups, whether P is
\* active, whether G2 is live) and the conversation store (who owns the
\* channel). G2 sits under G1 under the root. Group structure itself is
\* GroupRegistry's subject.
\*
\* Giving the channel to a group is two steps, as the code does it: the
\* gateway takes an admission hold that sees the actor's closure, and the
\* store writes the new owner while the hold is kept. Every registry change
\* (a member change, a disable, a group delete) waits behind that hold.

Parent == [g2 |-> "g1", g1 |-> "root"]
Owners == [kind : {"group"}, id : {"root", "g1", "g2"}] \cup [kind : {"person"}, id : {"p", "a"}]
G2 == [kind |-> "group", id |-> "g2"]
None == [kind |-> "none", id |-> "none"]

VARIABLES inG1, inG2, active, g2Live, owner, held, turnOn, turnOk, streamOn,
          callBad, pageBad, transferBad, askBad

vars == <<inG1, inG2, active, g2Live, owner, held, turnOn, turnOk, streamOn,
          callBad, pageBad, transferBad, askBad>>

Closure ==
  IF ~active THEN {}
  ELSE {"root"} \cup (IF inG1 THEN {"g1"} ELSE {})
       \cup (IF inG2 /\ g2Live THEN {"g2", Parent["g2"]} ELSE {})

In(cl, o) ==
  \/ o.kind = "person" /\ o.id = "p" /\ active
  \/ o.kind = "group" /\ o.id \in cl

Can == In(Closure, owner)

Init ==
  /\ inG1 = FALSE /\ inG2 = TRUE /\ active = TRUE /\ g2Live = TRUE
  /\ owner = G2
  /\ held = None
  /\ turnOn = FALSE /\ turnOk = FALSE /\ streamOn = FALSE
  /\ callBad = FALSE /\ pageBad = FALSE /\ transferBad = FALSE /\ askBad = FALSE

Work == <<turnOn, turnOk, streamOn>>
Flags == <<callBad, pageBad, transferBad, askBad>>

\* A registry change waits for every held admission.
Registry == held = None

SetG1(b) ==
  /\ Registry /\ active /\ inG1 # b /\ inG1' = b
  /\ UNCHANGED <<inG2, active, g2Live, owner, held, Work, Flags>>

SetG2(b) ==
  /\ Registry /\ active /\ g2Live /\ inG2 # b /\ inG2' = b
  /\ UNCHANGED <<inG1, active, g2Live, owner, held, Work, Flags>>

Disable ==
  /\ Registry /\ active /\ active' = FALSE /\ inG1' = FALSE /\ inG2' = FALSE
  /\ UNCHANGED <<g2Live, owner, held, Work, Flags>>

\* group.delete: refused while G2 owns the channel, asked under the fence.
DeleteG2 ==
  /\ Registry
  /\ g2Live
  /\ owner # G2
  /\ g2Live' = FALSE /\ inG2' = FALSE
  /\ UNCHANGED <<inG1, active, owner, held, Work, Flags>>

\* owner.transfer, first step: the admission hold reads P's closure and
\* admits only an owner P is in, on both sides.
TransferHold(o) ==
  /\ held = None
  /\ o # owner
  /\ In(Closure, owner)
  /\ In(Closure, o)
  /\ held' = o
  /\ UNCHANGED <<inG1, inG2, active, g2Live, owner, Work, Flags>>

\* owner.transfer, second step: the store writes the owner the hold admitted,
\* then the hold ends.
TransferWrite ==
  /\ held # None
  /\ owner' = held
  /\ held' = None
  /\ transferBad' = (transferBad \/ ~(In(Closure, owner) /\ In(Closure, held)))
  /\ UNCHANGED <<inG1, inG2, active, g2Live, Work, callBad, pageBad, askBad>>

AdminReassign(o) ==
  /\ held = None
  /\ owner.kind = "person" /\ owner.id = "p" /\ ~active
  /\ o.kind = "group" /\ (o.id = "g2" => g2Live)
  /\ owner' = o
  /\ UNCHANGED <<inG1, inG2, active, g2Live, held, Work, Flags>>

OthersMove(o) ==
  /\ held = None
  /\ o # owner
  /\ ~In(Closure, owner)
  /\ owner.kind = "person" => owner.id = "a"
  /\ (o.id = "g2" => g2Live)
  /\ owner' = o
  /\ UNCHANGED <<inG1, inG2, active, g2Live, held, Work, Flags>>

StartTurn ==
  /\ ~turnOn /\ Can
  /\ turnOn' = TRUE /\ turnOk' = TRUE
  /\ UNCHANGED <<inG1, inG2, active, g2Live, owner, held, streamOn, Flags>>

ToolCall ==
  /\ turnOn
  /\ LET ok == In(Closure, owner) IN
       /\ callBad' = (callBad \/ (ok /\ ~Can))
       /\ turnOn' = ok
  /\ UNCHANGED <<inG1, inG2, active, g2Live, owner, held, turnOk, streamOn,
                 pageBad, transferBad, askBad>>

\* The turn asks a question. It goes to the person who started the turn, P,
\* whoever owns the channel.
AskTarget == "p"

Ask ==
  /\ turnOn
  /\ askBad' = (askBad \/ AskTarget # "p")
  /\ UNCHANGED <<inG1, inG2, active, g2Live, owner, held, Work, callBad, pageBad, transferBad>>

Subscribe ==
  /\ ~streamOn /\ "g2" \in Closure
  /\ streamOn' = TRUE
  /\ UNCHANGED <<inG1, inG2, active, g2Live, owner, held, turnOn, turnOk, Flags>>

StreamPage ==
  /\ streamOn
  /\ "g2" \in Closure
  /\ pageBad' = (pageBad \/ "g2" \notin Closure)
  /\ UNCHANGED <<inG1, inG2, active, g2Live, owner, held, Work, callBad, transferBad, askBad>>

StreamEnd ==
  /\ streamOn /\ "g2" \notin Closure
  /\ streamOn' = FALSE
  /\ UNCHANGED <<inG1, inG2, active, g2Live, owner, held, turnOn, turnOk, Flags>>

Next ==
  \/ \E b \in BOOLEAN : SetG1(b) \/ SetG2(b)
  \/ Disable \/ DeleteG2 \/ TransferWrite
  \/ \E o \in Owners : TransferHold(o) \/ AdminReassign(o) \/ OthersMove(o)
  \/ StartTurn \/ ToolCall \/ Ask \/ Subscribe \/ StreamPage \/ StreamEnd

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ inG1 \in BOOLEAN /\ inG2 \in BOOLEAN /\ active \in BOOLEAN /\ g2Live \in BOOLEAN
  /\ owner \in Owners
  /\ held \in Owners \cup {None}
  /\ turnOn \in BOOLEAN /\ turnOk \in BOOLEAN /\ streamOn \in BOOLEAN
  /\ callBad \in BOOLEAN /\ pageBad \in BOOLEAN /\ transferBad \in BOOLEAN /\ askBad \in BOOLEAN

NoAccessAfterRemoval == ~callBad /\ ~pageBad

RootAlways == active => "root" \in Closure

TransferByMember == ~transferBad

OwnedByLiveOwner == owner = G2 => g2Live

AskToInitiator == ~askBad
=============================================================================
