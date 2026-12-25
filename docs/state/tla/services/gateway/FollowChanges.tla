---------------------------- MODULE FollowChanges ----------------------------
EXTENDS Integers, Sequences

CONSTANTS MaxHead, Room, Faults

VARIABLES
  scope,     \* which history, and what of it the caller may read
  head,      \* the newest change
  kept,      \* the oldest change a follow can go on from
  allowed,   \* whether the caller may read
  linked,    \* whether there is a connection
  follow,    \* the gateway's side: whether it follows, and the place it sent last
  down,      \* on the way to the caller: a change, or the end of the follow
  phase,     \* the caller's side
  waiting,   \* changes received and not yet taken
  held,      \* the place of the last change the caller took
  due,       \* fresh starts still owed: one at first, one per place that was lost
  faults     \* faults left to happen

vars == <<scope, head, kept, allowed, linked, follow, down, phase, waiting, held,
          due, faults>>

Nowhere == [scope |-> 0, at |-> 0]
Newest == [scope |-> scope, at |-> head]
Off == [on |-> FALSE, told |-> Nowhere]
GoesOn(place) == place.scope = scope /\ place.at >= kept
Name(one) == one
CanGoOn(place) == Name(place.scope) = Name(scope) /\ place.at >= kept
OpensFrom == held
Fits == Len(waiting) < Room
MayRead == allowed
Over == phase = "thrown"

Init ==
  /\ scope = 1 /\ head = 1 /\ kept = 1 /\ allowed = TRUE /\ linked = TRUE
  /\ follow = Off /\ down = <<>>
  /\ phase = "between" /\ waiting = <<>> /\ held = Nowhere
  /\ due = 1 /\ faults = Faults

Change ==
  /\ head < MaxHead /\ ~Over
  /\ head' = head + 1
  /\ UNCHANGED <<scope, kept, allowed, linked, follow, down, phase, waiting, held, due, faults>>

Fault == faults > 0 /\ ~Over /\ faults' = faults - 1

Forget ==
  /\ Fault /\ kept < head
  /\ kept' = head /\ due' = due + 1
  /\ UNCHANGED <<scope, head, allowed, linked, follow, down, phase, waiting, held>>

Replace ==
  /\ Fault
  /\ \E at \in 1..head : head' = at /\ kept' = at
  /\ scope' = scope + 1 /\ due' = due + 1
  /\ UNCHANGED <<allowed, linked, follow, down, phase, waiting, held>>

Revoke ==
  /\ Fault /\ allowed
  /\ allowed' = FALSE
  /\ UNCHANGED <<scope, head, kept, linked, follow, down, phase, waiting, held, due>>

Lose ==
  /\ Fault /\ linked
  /\ linked' = FALSE /\ down' = <<>> /\ follow' = Off
  /\ phase' = IF phase = "following" THEN "between" ELSE phase
  /\ UNCHANGED <<scope, head, kept, allowed, waiting, held, due>>

Connect ==
  /\ ~linked /\ ~Over /\ linked' = TRUE
  /\ UNCHANGED <<scope, head, kept, allowed, follow, down, phase, waiting, held, due, faults>>

Open ==
  /\ phase = "between" /\ linked /\ waiting = <<>>
  /\ phase' = "following" /\ down' = <<>>
  /\ follow' = [on |-> TRUE, told |-> OpensFrom]
  /\ UNCHANGED <<scope, head, kept, allowed, linked, waiting, held, due, faults>>

Tell(whole, to) ==
  /\ down' = <<[kind |-> "change", whole |-> whole, after |-> follow.told, to |-> to,
                true |-> whole \/ GoesOn(follow.told), may |-> allowed]>>
  /\ follow' = [follow EXCEPT !.told = to]

Send ==
  /\ follow.on /\ MayRead /\ down = <<>>
  /\ IF CanGoOn(follow.told)
     THEN \E at \in (follow.told.at + 1)..head : Tell(FALSE, [scope |-> scope, at |-> at])
     ELSE Tell(TRUE, Newest)
  /\ UNCHANGED <<scope, head, kept, allowed, linked, phase, waiting, held, due, faults>>

End(kind) ==
  /\ follow.on /\ down = <<>>
  /\ down' = <<[kind |-> kind, whole |-> FALSE, after |-> Nowhere, to |-> Nowhere,
                true |-> TRUE, may |-> TRUE]>>
  /\ follow' = Off
  /\ UNCHANGED <<scope, head, kept, allowed, linked, phase, waiting, held, due>>

Refuse == ~allowed /\ End("refused") /\ UNCHANGED faults
LetGo == Fault /\ End("again")

Receive ==
  /\ down # <<>> /\ down' = <<>>
  /\ LET frame == Head(down) IN
     IF frame.kind = "refused" THEN phase' = "refused" /\ UNCHANGED <<follow, waiting>>
     ELSE IF frame.kind = "again" THEN phase' = "between" /\ UNCHANGED <<follow, waiting>>
     ELSE IF frame.whole THEN waiting' = <<frame>> /\ UNCHANGED <<follow, phase>>
     ELSE IF Fits THEN waiting' = Append(waiting, frame) /\ UNCHANGED <<follow, phase>>
     ELSE /\ phase' = "between" /\ follow' = Off
          /\ UNCHANGED waiting
  /\ UNCHANGED <<scope, head, kept, allowed, linked, held, due, faults>>

Take ==
  /\ waiting # <<>>
  /\ waiting' = Tail(waiting) /\ held' = Head(waiting).to
  /\ due' = IF Head(waiting).whole THEN due - 1 ELSE due
  /\ UNCHANGED <<scope, head, kept, allowed, linked, follow, down, phase, faults>>

Throw ==
  /\ phase = "refused" /\ waiting = <<>>
  /\ phase' = "thrown"
  /\ UNCHANGED <<scope, head, kept, allowed, linked, follow, down, waiting, held, due, faults>>

Works ==
  \/ Connect \/ Open \/ Send \/ Refuse \/ Receive \/ Take \/ Throw
Next ==
  \/ Works \/ Change \/ Forget \/ Replace \/ Revoke \/ Lose \/ LetGo

Spec ==
  /\ Init /\ [][Next]_vars
  /\ WF_vars(Connect) /\ WF_vars(Open) /\ WF_vars(Send) /\ WF_vars(Refuse)
  /\ WF_vars(Receive) /\ WF_vars(Take) /\ WF_vars(Throw)

Before(i) == IF i = 1 THEN held ELSE waiting[i - 1].to
NoGapAndNoRepeat ==
  \A i \in 1..Len(waiting) :
    waiting[i].whole \/ (waiting[i].after = Before(i) /\ waiting[i].to.at > Before(i).at)
Frames == {waiting[i] : i \in 1..Len(waiting)} \cup {down[i] : i \in 1..Len(down)}
NothingLost == \A frame \in Frames : frame.true
OneStartPerLoss == due >= 0
NothingReadAfterRevoke == \A frame \in Frames : frame.may
OnlyARefusalIsThrown == phase \in {"refused", "thrown"} => ~allowed
ThrowsLast == phase = "thrown" => waiting = <<>>
Bounded == Len(waiting) <= Room
UpToDate == phase = "thrown" \/ (allowed /\ held = Newest)
NeverStuck == ~ENABLED Works => UpToDate
Arrives == <>[]UpToDate
=============================================================================
