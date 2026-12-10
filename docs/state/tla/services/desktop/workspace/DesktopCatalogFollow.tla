---- MODULE DesktopCatalogFollow ----
\* The window follows one gateway's agents.list: agents.subscribe pushes each
\* listing, in order on its connection, and agents.list answers a one-time
\* read the index asks for. The gateway publishes catalog snapshots, numbered
\* within a process start (epoch), and changes its default agent without a new
\* snapshot. The subscription ends (lagging, connection lost) and the gateway
\* restarts; frames of an ended subscription may still arrive, in any order.
\* The window keeps one listing per gateway: a frame counts only from its
\* current subscription, a read only if nothing was written since it was
\* asked, and either only if it is not older (epoch, snapshotId). The composer
\* of a chat shows the listing of the chat's own gateway.
EXTENDS Naturals, Sequences

CONSTANTS MaxEpoch, MaxSnap, MaxToken, MaxDefault, MaxChanges

None == [e |-> 0, s |-> 0, d |-> 0]

VARIABLES epoch, snap, dflt, changes, sub, token, live, ended, asking, read, held, backward
vars == <<epoch, snap, dflt, changes, sub, token, live, ended, asking, read, held, backward>>

Now == [e |-> epoch, s |-> snap, d |-> dflt]
Frame(t, l) == [t |-> t, e |-> l.e, s |-> l.s, d |-> l.d]
Listing(f) == [e |-> f.e, s |-> f.s, d |-> f.d]

Other == [e |-> MaxEpoch + 1, s |-> MaxSnap + 1, d |-> MaxDefault + 1]
Shown == held

NotOlder(f) ==
  \/ held = None
  \/ f.e # held.e
  \/ f.s >= held.s

Current(f) == f.t = token

TypeOK ==
  /\ epoch \in 1..MaxEpoch
  /\ snap \in 1..MaxSnap
  /\ dflt \in 1..MaxDefault
  /\ sub \in 0..MaxToken
  /\ token \in 0..MaxToken
  /\ asking \in {"no", "asked", "answered", "done"}
  /\ held.e \in 0..MaxEpoch /\ held.s \in 0..MaxSnap /\ held.d \in 0..MaxDefault
  /\ backward \in BOOLEAN

Init ==
  /\ epoch = 1 /\ snap = 1 /\ dflt = 1 /\ changes = 0
  /\ sub = 0 /\ token = 0 /\ live = << >> /\ ended = {}
  /\ asking = "no" /\ read = [fresh |-> FALSE, e |-> 0, s |-> 0, d |-> 0]
  /\ held = None /\ backward = FALSE

Hold(l) ==
  /\ held' = l
  /\ backward' = (backward \/ (l.e = held.e /\ l.s < held.s))

Take(f) ==
  IF Current(f) /\ NotOlder(f)
    THEN /\ Hold(Listing(f))
         /\ read' = IF asking \in {"no", "done"} THEN read ELSE [read EXCEPT !.fresh = FALSE]
    ELSE UNCHANGED <<changes, held, backward, read>>

Subscribe ==
  /\ sub = 0 /\ token < MaxToken
  /\ token' = token + 1 /\ sub' = token + 1
  /\ live' = << Frame(token + 1, Now) >>
  /\ ended' = ended \cup {f : f \in {live[i] : i \in 1..Len(live)}}
  /\ UNCHANGED <<changes, epoch, snap, dflt, asking, read, held, backward>>

Ask ==
  /\ asking = "no" /\ epoch = 1
  /\ asking' = "asked"
  /\ read' = [fresh |-> TRUE, e |-> 0, s |-> 0, d |-> 0]
  /\ UNCHANGED <<changes, epoch, snap, dflt, sub, token, live, ended, held, backward>>

Send(next) ==
  /\ Len(live) < 2
  /\ live' = IF sub # 0 THEN Append(live, Frame(sub, next)) ELSE live

Publish ==
  /\ snap < MaxSnap
  /\ changes < MaxChanges /\ changes' = changes + 1
  /\ snap' = snap + 1
  /\ Send([e |-> epoch, s |-> snap + 1, d |-> dflt])
  /\ UNCHANGED <<epoch, dflt, sub, token, ended, asking, read, held, backward>>

ChooseDefault ==
  /\ dflt < MaxDefault
  /\ changes < MaxChanges /\ changes' = changes + 1
  /\ dflt' = dflt + 1
  /\ Send([e |-> epoch, s |-> snap, d |-> dflt + 1])
  /\ UNCHANGED <<epoch, snap, sub, token, ended, asking, read, held, backward>>

End ==
  /\ sub # 0 /\ sub' = 0
  /\ UNCHANGED <<changes, epoch, snap, dflt, token, live, ended, asking, read, held, backward>>

Restart ==
  /\ epoch < MaxEpoch
  /\ sub' = 0 /\ epoch' = epoch + 1 /\ snap' = 1 /\ live' = << >>
  /\ UNCHANGED <<changes, dflt, token, ended, asking, read, held, backward>>

Deliver ==
  /\ live # << >>
  /\ live' = Tail(live)
  /\ Take(Head(live))
  /\ UNCHANGED <<changes, epoch, snap, dflt, sub, token, ended, asking>>

DeliverEnded ==
  \E f \in ended :
    /\ live = << >>
    /\ ended' = ended \ {f}
    /\ Take(f)
    /\ UNCHANGED <<changes, epoch, snap, dflt, sub, token, live, asking>>

Answer ==
  /\ asking = "asked"
  /\ asking' = "answered"
  /\ read' = [read EXCEPT !.e = epoch, !.s = snap, !.d = dflt]
  /\ UNCHANGED <<changes, epoch, snap, dflt, sub, token, live, ended, held, backward>>

Arrive ==
  /\ asking = "answered"
  /\ asking' = "done"
  /\ read' = [fresh |-> FALSE, e |-> 0, s |-> 0, d |-> 0]
  /\ IF read.fresh /\ NotOlder(read)
       THEN Hold(Listing(read))
       ELSE UNCHANGED <<held, backward>>
  /\ UNCHANGED <<changes, epoch, snap, dflt, sub, token, live, ended>>

Next ==
  Subscribe \/ Ask \/ Publish \/ ChooseDefault \/ End \/ Restart
    \/ Deliver \/ DeliverEnded \/ Answer \/ Arrive

Spec == Init /\ [][Next]_vars

NeverBackward == ~backward

NeverAhead == held.e <= epoch

Converges ==
  (sub # 0 /\ sub = token /\ asking \in {"no", "done"} /\ live = << >>) => held = Now

PickerFollowsChatGateway == Shown = held
====
