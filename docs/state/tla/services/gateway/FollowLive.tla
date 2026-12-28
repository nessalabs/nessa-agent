----------------------------- MODULE FollowLive -----------------------------
EXTENDS Naturals

CONSTANTS MaxNow, Faults

VARIABLES
  now,      \* a fact with no place, such as which chats run
  told,     \* the gateway's side: what it told on this open, 0 for nothing yet
  wire,     \* the fact on its way, 0 for none
  shown,    \* what the caller shows
  linked,   \* whether the follow is open
  faults

vars == <<now, told, wire, shown, linked, faults>>

ToldAtOpen == 0
ToldAfterStart == 0

Init == now = 1 /\ told = 0 /\ wire = 0 /\ shown = 0 /\ linked = TRUE /\ faults = Faults
Change ==
  /\ now < MaxNow /\ now' = now + 1
  /\ UNCHANGED <<told, wire, shown, linked, faults>>
Tell ==
  /\ linked /\ wire = 0 /\ told # now
  /\ wire' = now /\ told' = now
  /\ UNCHANGED <<now, shown, linked, faults>>
Take ==
  /\ wire # 0 /\ shown' = wire /\ wire' = 0
  /\ UNCHANGED <<now, told, linked, faults>>
Cut ==
  /\ faults > 0 /\ linked
  /\ faults' = faults - 1 /\ linked' = FALSE /\ wire' = 0
  /\ UNCHANGED <<now, told, shown>>
StartAfresh ==
  /\ faults > 0 /\ linked /\ faults' = faults - 1
  /\ wire' = 0 /\ shown' = 0 /\ told' = ToldAfterStart
  /\ UNCHANGED <<now, linked>>
Open ==
  /\ ~linked /\ linked' = TRUE /\ told' = ToldAtOpen
  /\ UNCHANGED <<now, wire, shown, faults>>
Next == Change \/ Tell \/ Take \/ Cut \/ StartAfresh \/ Open
Spec == Init /\ [][Next]_vars /\ WF_vars(Tell) /\ WF_vars(Take) /\ WF_vars(Open)

NeverAhead == shown <= now
NeverStuck == ~ENABLED (Tell \/ Take \/ Open) => shown = now
Arrives == <>[](shown = now)
=============================================================================
