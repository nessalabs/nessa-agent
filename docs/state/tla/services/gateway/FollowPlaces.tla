---------------------------- MODULE FollowPlaces ----------------------------
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Callers, MaxOpens, Places, Faults

VARIABLES
  opened,   \* opens made so far
  mine,     \* each caller's open, 0 when it has none
  up,       \* opens and stops on their way, in order
  served,   \* the opens the gateway serves
  down,     \* the frame on its way: which open, and whether it ends it
  refused,  \* an open the gateway had no place for
  strayed,  \* a frame was taken for another open's
  faults

vars == <<opened, mine, up, served, down, refused, strayed, faults>>

Name(open) == open
Stopped(open) == {other \in served : Name(other) = Name(open)}
Takes(caller, open) == mine[caller] # 0 /\ Name(mine[caller]) = Name(open)
None == [caller \in Callers |-> 0]
StopFor(open) == <<[stop |-> TRUE, open |-> open]>>

Init ==
  /\ opened = 0 /\ mine = None /\ up = <<>> /\ served = {} /\ down = <<>>
  /\ refused = FALSE /\ strayed = FALSE /\ faults = Faults

Open(caller) ==
  /\ mine[caller] = 0 /\ opened < MaxOpens
  /\ opened' = opened + 1
  /\ mine' = [mine EXCEPT ![caller] = opened + 1]
  /\ up' = Append(up, [stop |-> FALSE, open |-> opened + 1])
  /\ UNCHANGED <<served, down, refused, strayed, faults>>

GiveUp(caller) ==
  /\ mine[caller] # 0
  /\ mine' = [mine EXCEPT ![caller] = 0]
  /\ up' = up \o StopFor(mine[caller])
  /\ UNCHANGED <<opened, served, down, refused, strayed, faults>>

Serve ==
  /\ up # <<>> /\ up' = Tail(up)
  /\ LET asked == Head(up) IN
     IF asked.stop THEN served' = served \ Stopped(asked.open) /\ UNCHANGED refused
     ELSE IF Cardinality(served) < Places
          THEN served' = served \cup {asked.open} /\ UNCHANGED refused
          ELSE refused' = TRUE /\ UNCHANGED served
  /\ UNCHANGED <<opened, mine, down, strayed, faults>>

Send(open) ==
  /\ open \in served /\ down = <<>>
  /\ down' = <<[open |-> open, ends |-> FALSE]>>
  /\ UNCHANGED <<opened, mine, up, served, refused, strayed, faults>>

End(open) ==
  /\ open \in served /\ down = <<>> /\ faults > 0
  /\ faults' = faults - 1
  /\ down' = <<[open |-> open, ends |-> TRUE]>> /\ served' = served \ {open}
  /\ UNCHANGED <<opened, mine, up, refused, strayed>>

Receive ==
  /\ down # <<>> /\ down' = <<>>
  /\ LET frame == Head(down) IN
     /\ strayed' = (strayed \/ \E caller \in Callers :
                      Takes(caller, frame.open) /\ mine[caller] # frame.open)
     /\ mine' = [caller \in Callers |->
                   IF frame.ends /\ Takes(caller, frame.open) THEN 0 ELSE mine[caller]]
  /\ UNCHANGED <<opened, up, served, refused, faults>>

Lose ==
  /\ faults > 0 /\ faults' = faults - 1
  /\ mine' = None /\ up' = <<>> /\ served' = {} /\ down' = <<>>
  /\ UNCHANGED <<opened, refused, strayed>>

Works ==
  \/ \E caller \in Callers : Open(caller) \/ GiveUp(caller)
  \/ Serve \/ Receive \/ Lose \/ \E open \in 1..MaxOpens : Send(open) \/ End(open)
Next == ~refused /\ ~strayed /\ Works
Spec == Init /\ [][Next]_vars

Followed == {mine[caller] : caller \in Callers} \ {0}
ServesWhatIsFollowed ==
  up = <<>> => (served \subseteq Followed /\ (down = <<>> => served = Followed))
AlwaysAPlace == ~refused
OnlyMyChanges == ~strayed
=============================================================================
