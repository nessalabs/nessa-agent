---- MODULE SharedReach ----
EXTENDS Naturals

\* What the window holds of work shared with the person, across the gateways
\* it reaches: S, one it is signed in to (the Mac, the organization's
\* gateway), and B, a colleague's own gateway reached through the Mac's guest
\* bridge. Each gateway answers `shares.listReceived` for itself; the window keeps,
\* per gateway, the newest read of that gateway's generation. A signed-in
\* gateway's generation is its account, so a reconnect as the same account
\* keeps what is held (saying away meanwhile); a bridged gateway's is its
\* reach's route, kept when the window's clients restart, so B is held again
\* after a restart even when its reach had ended; its reach's own steps are
\* TeammateReach's. One view is open on a piece of work as one gateway listed
\* it: only that gateway's reads end it, and once it shows access ended it
\* stays so until a read of that gateway, asked after it ended, lists the
\* work again, or it is closed. A view on S, which has generations to tell apart,
\* is explored with both gateways; a view on B, for its restart, with S not
\* held. Only S signs in again and drops its connection here, which keeps the
\* state space small.

CONSTANTS MaxGen, MaxSeq

G == {"S", "B"}

VARIABLES
  live,      \* per gateway: its session is live (else away, or not held)
  gen,       \* per gateway: generations started (S: sign-ins, B: reaches)
  seq,       \* shares.listReceived reads asked so far
  inflight,  \* reads asked and not answered
  held,      \* per gateway: the window's entry
  view,      \* the open view: on which gateway, from which read on
  ended,     \* the open view keeps that its access ended (the view's latch)
  endedAt,   \* reads asked when the latch was set: only a later one lifts it
  seen       \* observer: the open view has shown its access ended

vars == <<live, gen, seq, inflight, held, view, ended, endedAt, seen>>

NoEntry == [present |-> FALSE, gen |-> 0, seq |-> 0, readGen |-> 0, lists |-> FALSE]
NoView == [open |-> FALSE, gw |-> "S", g |-> 0, opened |-> 0]

Read == [gw : G, g : 0..MaxGen, n : 1..MaxSeq, lists : BOOLEAN]

TypeOK ==
  /\ live \in [G -> BOOLEAN]
  /\ gen \in [G -> 0..MaxGen]
  /\ seq \in 0..MaxSeq
  /\ inflight \subseteq Read
  /\ view.open \in BOOLEAN /\ view.gw \in G
  /\ ended \in BOOLEAN /\ endedAt \in 0..MaxSeq /\ seen \in BOOLEAN

Init ==
  /\ live = [g \in G |-> FALSE]
  /\ gen = [g \in G |-> 0]
  /\ seq = 0 /\ inflight = {}
  /\ held = [g \in G |-> NoEntry]
  /\ view = NoView
  /\ ended = FALSE /\ endedAt = 0 /\ seen = FALSE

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

\* The window's clients are replaced and B's reach starts again on the same
\* route, even one that had ended: held again, with nothing read yet. Reads
\* asked before it are dropped (the reach's own generation, TeammateReach).
\* Explored only under a view open on it, the one case a restart changes.
Restart(g) ==
  /\ ~held[g].present /\ gen[g] > 0 /\ view.open /\ view.gw = g
  /\ held' = [held EXCEPT ![g] = [NoEntry EXCEPT !.present = TRUE, !.gen = gen[g]]]
  /\ live' = [live EXCEPT ![g] = TRUE]
  /\ inflight' = {r \in inflight : r.gw # g}
  /\ UNCHANGED <<gen, seq, view>>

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

\* A view on B is explored with S never held: S's own view covers both.
OnlyB == gen["S"] = 0

Step ==
  \/ Answer
  \/ Drop("S") \/ Back("S") \/ Open("S") \/ Restart("B")
  \/ OnlyB /\ Open("B")
  \/ ~(view.open /\ view.gw = "B") /\ Begin("S")
  \/ Begin("B")
  \/ \E g \in G : Withdraw(g) \/ Ask(g)


\* The open view says access ended when a read of its own gateway, newer
\* than the view, no longer lists the work.
EndedBy(g) == held[g].present /\ held[g].gen = view.g /\ held[g].seq > view.opened /\ ~held[g].lists
ViewEnded == view.open /\ EndedBy(view.gw)

\* The view's gateway is no longer held in the generation it was opened in:
\* signed out, its offer withdrawn or its reach ended. The view says access
\* ended too, and reads nothing more from that gateway.
ViewGone == view.open /\ (~held[view.gw].present \/ held[view.gw].gen # view.g)
ShowsEnded == ended \/ ViewEnded \/ ViewGone

\* The view's gateway, in the generation it was opened in, lists the work.
Listed(h) == h[view.gw].present /\ h[view.gw].gen = view.g /\ h[view.gw].lists

\* A read of the view's gateway asked after the latch was set lists the work
\* again: the share came back.
ListedAgain(h, at) == Listed(h) /\ h[view.gw].seq > at

\* The view keeps that its access ended, whatever its gateway does next,
\* until a read asked after it ended lists the work again. The window
\* latches every view; the latch is checked on B, whose route outlives its
\* reach. On S a later sign-in is another generation, and a grant given back
\* takes a third read, past what the state cap lets this model hold.
Latched == view.gw = "B" /\ (ended \/ ViewEnded \/ ViewGone)
LatchedAt == IF ended THEN endedAt ELSE seq

Next ==
  /\ Step
  /\ ended' = (view.open /\ view'.open /\ Latched /\ ~ListedAgain(held', LatchedAt))
  /\ endedAt' = (IF ended' THEN LatchedAt ELSE 0)
  /\ seen' = (view.open /\ view'.open /\ view.gw = "B" /\ (seen \/ ShowsEnded))

Spec == Init /\ [][Next]_vars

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
\* A view that showed its access ended shows the work live again only while
\* its own gateway, in the view's generation, lists it.
EndedUntilListedAgain == seen /\ ~ShowsEnded => Listed(held)

\* Once a read asked after the view ended lists the work again, the view
\* shows it live: the share came back.
ListedAgainShowsLive == ended => ~ListedAgain(held, endedAt)
====
