---- MODULE SharedReach ----
EXTENDS Naturals

\* What the window holds of work shared with the person, across the gateways
\* it reaches: S, one it is signed in to (the Mac, the organization's
\* gateway), and B, a colleague's own gateway reached through the Mac's guest
\* bridge. Each gateway answers `share.received` for itself; the window keeps,
\* per gateway, the newest read of that gateway's generation. A signed-in
\* gateway's generation is its account, so a reconnect as the same account
\* keeps what is held (saying away meanwhile); a bridged gateway's is its
\* reach, whose own steps are TeammateReach's. One view is open on a piece of
\* work as one gateway listed it: only that gateway's reads end it. The view
\* opens on S, which has generations to tell apart; one on B is the same. Only S
\* signs in again and drops its connection here; B's reach starts, drops and
\* ends as TeammateReach checks, which keeps the state space small.

CONSTANTS MaxGen, MaxSeq

G == {"S", "B"}

VARIABLES
  live,      \* per gateway: its session is live (else away, or not held)
  gen,       \* per gateway: generations started (S: sign-ins, B: reaches)
  seq,       \* share.received reads asked so far
  inflight,  \* reads asked and not answered
  held,      \* per gateway: the window's entry
  view       \* the open view: on which gateway, from which read on

vars == <<live, gen, seq, inflight, held, view>>

NoEntry == [present |-> FALSE, gen |-> 0, seq |-> 0, readGen |-> 0, lists |-> FALSE]
NoView == [open |-> FALSE, gw |-> "S", g |-> 0, opened |-> 0]

Read == [gw : G, g : 0..MaxGen, n : 1..MaxSeq, lists : BOOLEAN]

TypeOK ==
  /\ live \in [G -> BOOLEAN]
  /\ gen \in [G -> 0..MaxGen]
  /\ seq \in 0..MaxSeq
  /\ inflight \subseteq Read
  /\ view.open \in BOOLEAN /\ view.gw \in G

Init ==
  /\ live = [g \in G |-> FALSE]
  /\ gen = [g \in G |-> 0]
  /\ seq = 0 /\ inflight = {}
  /\ held = [g \in G |-> NoEntry]
  /\ view = NoView

\* A gateway comes to be held: the person signs in to S (a new account each
\* time), or the organization offers B (a new reach). It opens live.
Begin(g) ==
  /\ ~held[g].present /\ gen[g] < (IF g = "S" THEN MaxGen ELSE 1)
  /\ gen' = [gen EXCEPT ![g] = gen[g] + 1]
  /\ held' = [held EXCEPT ![g] = [NoEntry EXCEPT !.present = TRUE, !.gen = gen[g] + 1]]
  /\ live' = [live EXCEPT ![g] = TRUE]
  /\ UNCHANGED <<seq, inflight, view>>

\* The person signs out of S or removes it, or B is no longer offered or its
\* reach ended: the window lets go of everything it held for it.
Withdraw(g) ==
  /\ held[g].present
  /\ held' = [held EXCEPT ![g] = NoEntry]
  /\ live' = [live EXCEPT ![g] = FALSE]
  /\ UNCHANGED <<gen, seq, inflight, view>>

\* The gateway's connection drops and comes back: the same account, or the
\* same reach. The window keeps what it held, away meanwhile.
Drop(g) ==
  /\ held[g].present /\ live[g]
  /\ live' = [live EXCEPT ![g] = FALSE]
  /\ UNCHANGED <<gen, seq, inflight, held, view>>

Back(g) ==
  /\ held[g].present /\ ~live[g]
  /\ live' = [live EXCEPT ![g] = TRUE]
  /\ UNCHANGED <<gen, seq, inflight, held, view>>

\* The window asks a live gateway what it shares; the answer lists the work
\* or not.
Ask(g) ==
  /\ live[g] /\ held[g].present /\ seq < MaxSeq
  /\ seq' = seq + 1
  /\ \E lists \in BOOLEAN :
       inflight' = inflight \cup {[gw |-> g, g |-> held[g].gen, n |-> seq + 1, lists |-> lists]}
  /\ UNCHANGED <<live, gen, held, view>>

Applies(r) ==
  /\ held[r.gw].present
  /\ live[r.gw]
  /\ r.g = held[r.gw].gen
  /\ r.n > held[r.gw].seq

Answer ==
  \E r \in inflight :
    /\ inflight' = inflight \ {r}
    /\ IF Applies(r)
         THEN /\ held' = [held EXCEPT ![r.gw].seq = r.n, ![r.gw].lists = r.lists,
                                      ![r.gw].readGen = r.g]
         ELSE UNCHANGED held
    /\ UNCHANGED <<live, gen, seq, view>>

\* The person opens the work as a gateway's read lists it, or closes it.
Open(g) ==
  /\ ~view.open /\ held[g].present /\ held[g].lists
  /\ view' = [open |-> TRUE, gw |-> g, g |-> held[g].gen, opened |-> seq]
  /\ UNCHANGED <<live, gen, seq, inflight, held>>

Close ==
  /\ view.open /\ view' = NoView
  /\ UNCHANGED <<live, gen, seq, inflight, held>>

Next ==
  \/ Answer \/ Close
  \/ Drop("S") \/ Back("S") \/ Open("S")
  \/ \E g \in G : Begin(g) \/ Withdraw(g) \/ Ask(g)

Spec == Init /\ [][Next]_vars

\* The open view says access ended when a read of its own gateway, newer
\* than the view, no longer lists the work.
EndedBy(g) == held[g].present /\ held[g].gen = view.g /\ held[g].seq > view.opened /\ ~held[g].lists
ViewEnded == view.open /\ EndedBy(view.gw)

\* The view's gateway is no longer held in the generation it was opened in:
\* signed out, its offer withdrawn or its reach ended. The view says access
\* ended too, and reads nothing more from that gateway.
ViewGone == view.open /\ (~held[view.gw].present \/ held[view.gw].gen # view.g)
ShowsEnded == ViewEnded \/ ViewGone

\* A read ends the view only in the generation the view was opened in: a
\* read taken after signing in as another account never ends it.
EndedInItsGeneration == ViewEnded => held[view.gw].gen = view.g

\* A gateway the window no longer holds lists nothing.
WithdrawnHoldsNothing == \A g \in G : ~held[g].present => ~held[g].lists

\* What a gateway lists was read in its own generation.
ListedFromThisGeneration == \A g \in G : held[g].lists => held[g].readGen = held[g].gen

\* A dropped connection, as the same account or reach, keeps the read held.
KeptAcrossReconnect == \A g \in G : held[g].readGen = held[g].gen /\ held[g].gen > 0 => held[g].seq > 0

\* Access to the open work ends only by its own gateway's read.
RoutedHome == ViewEnded => (held[view.gw].present /\ ~held[view.gw].lists)
====
