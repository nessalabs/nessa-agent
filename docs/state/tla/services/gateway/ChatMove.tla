------------------------------ MODULE ChatMove ------------------------------
\* One chat, this computer, and one box. `place` and `trip` are this
\* computer's saved decision. `far` is the chat as the box keeps it. An order
\* to the box may be sent from the moment its decision is saved. It stays in
\* `sent`, so it can arrive late, twice or never. `newest`
\* is the last thing that was said anywhere and is still kept somewhere.
EXTENDS Naturals

CONSTANTS MaxTrip, MaxSaid

VARIABLES place, trip, here, far, sent, runs, newest, told, wrong
vars == <<place, trip, here, far, sent, runs, newest, told, wrong>>

NoChat == [stands |-> "none", trip |-> 0, said |-> 0]

Init ==
  /\ place = "here" /\ trip = 0 /\ here = 0 /\ far = NoChat /\ sent = {}
  /\ runs = "nowhere" /\ newest = 0 /\ told = TRUE /\ wrong = "nothing"

Note(bad, what) == wrong' = IF bad THEN what ELSE wrong

Leave ==
  /\ place = "here" /\ runs # "here" /\ trip < MaxTrip /\ far.stands # "gone"
  /\ place' = "going" /\ trip' = trip + 1
  /\ sent' = sent \cup {[kind |-> "copy", trip |-> trip + 1, said |-> here]}
  /\ UNCHANGED <<here, far, runs, newest, told, wrong>>
StayHere ==
  /\ place = "going" /\ place' = "here"
  /\ UNCHANGED <<trip, here, far, sent, runs, newest, told, wrong>>
SaveThere ==
  /\ place = "going" /\ far.stands = "held" /\ far.trip = trip
  /\ place' = "there" /\ sent' = sent \cup {[kind |-> "open", trip |-> trip, said |-> 0]}
  /\ UNCHANGED <<trip, here, far, runs, newest, told, wrong>>
TurnBack ==
  /\ place = "there" /\ trip < MaxTrip
  /\ place' = "returning" /\ trip' = trip + 1
  /\ sent' = sent \cup {[kind |-> "hold", trip |-> trip + 1, said |-> 0]}
  /\ UNCHANGED <<here, far, runs, newest, told, wrong>>
StayThere ==
  /\ place = "returning" /\ far.stands # "gone"
  /\ place' = "there" /\ sent' = sent \cup {[kind |-> "open", trip |-> trip, said |-> 0]}
  /\ UNCHANGED <<trip, here, far, runs, newest, told, wrong>>
SaveHere ==
  /\ place = "returning" /\ far.stands = "held" /\ far.trip = trip
  /\ here' = far.said /\ place' = "here"
  /\ UNCHANGED <<trip, far, sent, runs, newest, told, wrong>>
GiveUp ==
  /\ place # "here" /\ far.stands = "gone"
  /\ place' = "here" /\ told' = TRUE
  /\ UNCHANGED <<trip, here, far, sent, runs, newest, wrong>>

CanTake(t) == far.stands # "gone" /\ t > far.trip
CanOpen(t) == far.stands = "held" /\ t >= far.trip
CanHold(t) == far.stands \in {"held", "open"} /\ t > far.trip

TakeCopy(m) ==
  /\ m.kind = "copy" /\ CanTake(m.trip)
  /\ far' = [stands |-> "held", trip |-> m.trip, said |-> m.said]
  /\ UNCHANGED <<place, trip, here, sent, runs, newest, told, wrong>>
Open(m) ==
  /\ m.kind = "open" /\ CanOpen(m.trip)
  /\ far' = [far EXCEPT !.stands = "open", !.trip = m.trip]
  /\ UNCHANGED <<place, trip, here, sent, runs, newest, told, wrong>>
Hold(m) ==
  /\ m.kind = "hold" /\ CanHold(m.trip) /\ runs # "there"
  /\ far' = [far EXCEPT !.stands = "held", !.trip = m.trip]
  /\ UNCHANGED <<place, trip, here, sent, runs, newest, told, wrong>>

RunHere ==
  /\ place = "here" /\ runs # "here" /\ newest < MaxSaid
  /\ Note(runs = "there" \/ here # newest \/ ~told, "two chats")
  /\ runs' = "here" /\ here' = newest + 1 /\ newest' = newest + 1
  /\ UNCHANGED <<place, trip, far, sent, told>>
RunThere ==
  /\ far.stands = "open" /\ runs # "there" /\ newest < MaxSaid
  /\ Note(runs = "here" \/ far.said # newest, "two chats")
  /\ runs' = "there" /\ far' = [far EXCEPT !.said = newest + 1]
  /\ newest' = newest + 1
  /\ UNCHANGED <<place, trip, here, sent, told>>
Ends ==
  /\ runs # "nowhere" /\ runs' = "nowhere"
  /\ UNCHANGED <<place, trip, here, far, sent, newest, told, wrong>>
BoxGoes ==
  /\ far.stands \in {"none", "held", "open"}
  /\ far' = [far EXCEPT !.stands = "gone"]
  /\ runs' = IF runs = "there" THEN "nowhere" ELSE runs
  /\ newest' = here
  /\ told' = (newest = here)
  /\ UNCHANGED <<place, trip, here, sent, wrong>>

Nessa ==
  \/ Leave \/ StayHere \/ SaveThere \/ TurnBack \/ StayThere \/ SaveHere \/ GiveUp
Box == \E m \in sent : TakeCopy(m) \/ Open(m) \/ Hold(m)
World == RunHere \/ RunThere \/ Ends \/ BoxGoes
Next == wrong = "nothing" /\ (Nessa \/ Box \/ World)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ place \in {"here", "going", "there", "returning"}
  /\ trip \in 0..MaxTrip /\ here \in 0..MaxSaid /\ newest \in 0..MaxSaid
  /\ far \in [stands: {"none", "held", "open", "gone"}, trip: 0..MaxTrip, said: 0..MaxSaid]
  /\ runs \in {"nowhere", "here", "there"}

OneChat == wrong # "two chats"
OpenOnlyWhenSaved == far.stands = "open" => place \in {"there", "returning"}
HomeIsNewest == place = "here" => (here = newest /\ told)
Arrived == far.stands = "held" /\ far.trip = trip
NeverStuck ==
  /\ (place # "here" /\ far.stands = "gone" => ENABLED GiveUp)
  /\ (place = "going" /\ far.stands # "gone" => CanTake(trip) \/ Arrived)
  /\ (place = "there" /\ far.stands # "gone" => far.stands = "open" \/ CanOpen(trip))
  /\ (place = "returning" /\ far.stands # "gone" => CanHold(trip) \/ Arrived)
=============================================================================
