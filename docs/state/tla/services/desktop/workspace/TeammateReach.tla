---- MODULE TeammateReach ----
EXTENDS Naturals

\* One personal gateway P that the teammate's window reaches through its own
\* gateway. The organization's offers say whether P has something for the
\* teammate; the reach (`guestReaches` in @nessa/client) shows opening, live,
\* away or ended; P answers `shares.listReceived` over each live session. The
\* window holds, per reached gateway, the newest read it took and the chats
\* that read reaches, and registers a guest-only gateway for them. The window
\* reads offers through the organization the Mac is linked to; while that
\* organization can't be reached, the window keeps what it holds.

CONSTANTS MaxGen, MaxSeq

None == "none"
Shown == {None, "opening", "live", "away", "ended"}

VARIABLES
  offered,   \* O's newest offers read names P
  reach,     \* what the reach shows
  gen,       \* reaches started so far: the window's generation for P
  seq,       \* shares.listReceived reads asked so far
  inflight,  \* reads asked and not answered: [g, n]
  held,      \* the window's entry for P
  newest,    \* the newest read the window applied for this generation
  linked,    \* the Mac is linked to the organization
  orgUp,     \* the window can reach the organization
  told,      \* the last offers read or unlink the window took named P
  route,     \* the route P's chats were first given while held: 0 when not held
  stale      \* a read of another reach was ever taken

vars == <<offered, reach, gen, seq, inflight, held, newest, linked, orgUp, told, route, stale>>
link == <<linked, orgUp, told>>
kept == <<route, stale>>

NoEntry == [present |-> FALSE, gen |-> 0, route |-> 0, away |-> FALSE,
            seq |-> 0, chats |-> FALSE]

Read == [g : 0..MaxGen, n : 0..MaxSeq]

TypeOK ==
  /\ offered \in BOOLEAN
  /\ reach \in Shown
  /\ gen \in 0..MaxGen /\ seq \in 0..MaxSeq
  /\ inflight \subseteq Read
  /\ held.present \in BOOLEAN /\ held.away \in BOOLEAN /\ held.chats \in BOOLEAN
  /\ newest \in 0..MaxSeq
  /\ linked \in BOOLEAN /\ orgUp \in BOOLEAN /\ told \in BOOLEAN
  /\ route \in 0..MaxGen /\ stale \in BOOLEAN

Init ==
  /\ offered = FALSE
  /\ reach = None /\ gen = 0 /\ seq = 0
  /\ inflight = {}
  /\ held = NoEntry
  /\ newest = 0
  /\ linked = TRUE /\ orgUp = TRUE /\ told = FALSE
  /\ route = 0 /\ stale = FALSE

\* The organization's offers change.
Offer == /\ offered' = ~offered /\ UNCHANGED <<reach, gen, seq, inflight, held, newest, link, kept>>

\* The window loses or regains the organization: it keeps what it holds.
OrgDown == /\ orgUp /\ orgUp' = FALSE /\ UNCHANGED <<offered, reach, gen, seq, inflight, held, newest, linked, told, route, stale>>
OrgBack == /\ ~orgUp /\ orgUp' = TRUE /\ UNCHANGED <<offered, reach, gen, seq, inflight, held, newest, linked, told, route, stale>>

\* The Mac says it is linked no more, or the window is no longer signed in to
\* the organization it is linked to: the window lets go of every reached
\* gateway.
Unlink ==
  /\ linked /\ linked' = FALSE
  /\ reach' = None /\ held' = NoEntry /\ newest' = 0 /\ told' = FALSE /\ route' = 0
  /\ UNCHANGED <<offered, gen, seq, inflight, orgUp, stale>>

\* The window's client of the organization or of the Mac was replaced: the
\* reaches start again as a new generation, and P keeps its entry, its route
\* and its chats, which say P is away until the new reach is live.
Restart ==
  /\ linked /\ orgUp /\ held.present /\ gen < MaxGen
  /\ gen' = gen + 1
  /\ reach' = "opening"
  /\ held' = [held EXCEPT !.gen = gen + 1, !.away = held.chats]
  /\ UNCHANGED <<offered, seq, inflight, newest, link, kept>>

\* The window reads the offers: a newly offered gateway starts a reach and an
\* entry of a new generation; one no longer offered is let go with everything
\* the window held for it. An ended reach is not started again.
ReadOffers ==
  /\ linked /\ orgUp
  /\ \/ /\ offered /\ ~held.present /\ gen < MaxGen
     /\ gen' = gen + 1
     /\ reach' = "opening"
     /\ held' = [NoEntry EXCEPT !.present = TRUE, !.gen = gen + 1, !.route = gen + 1]
     /\ route' = gen + 1
     /\ newest' = 0 /\ told' = TRUE
     /\ UNCHANGED <<offered, seq, inflight, linked, orgUp, stale>>
  \/ /\ ~offered /\ held.present
     /\ reach' = None /\ held' = NoEntry /\ newest' = 0 /\ told' = FALSE /\ route' = 0
     /\ UNCHANGED <<offered, gen, seq, inflight, linked, orgUp, stale>>

\* The reach, as the library moves it.
Live ==
  /\ reach = "opening" /\ held.present
  /\ reach' = "live"
  /\ held' = [held EXCEPT !.away = FALSE]
  /\ UNCHANGED <<offered, gen, seq, inflight, newest, link, kept>>

Away ==
  /\ reach = "live"
  /\ reach' = "away"
  /\ held' = [held EXCEPT !.away = TRUE]
  /\ UNCHANGED <<offered, gen, seq, inflight, newest, link, kept>>

Reopen ==
  /\ reach \in {"live", "away"}
  /\ reach' = "opening"
  /\ held' = [held EXCEPT !.away = held.chats]
  /\ UNCHANGED <<offered, gen, seq, inflight, newest, link, kept>>

Ended ==
  /\ reach \in {"opening", "live"} /\ held.present
  /\ reach' = "ended"
  /\ held' = [held EXCEPT !.chats = FALSE, !.away = FALSE]
  /\ UNCHANGED <<offered, gen, seq, inflight, newest, link, kept>>

\* The window asks P what is shared, over the live session.
Ask ==
  /\ reach = "live" /\ held.present /\ seq < MaxSeq
  /\ seq' = seq + 1
  /\ inflight' = inflight \cup {[g |-> held.gen, n |-> seq + 1]}
  /\ UNCHANGED <<offered, reach, gen, held, newest, link, kept>>

Applies(r) ==
  /\ held.present
  /\ reach = "live"
  /\ r.g = held.gen
  /\ r.n > held.seq

Answer ==
  \E r \in inflight :
    /\ inflight' = inflight \ {r}
    /\ IF Applies(r)
         THEN /\ held' = [held EXCEPT !.seq = r.n, !.chats = TRUE]
              /\ newest' = IF r.n > newest THEN r.n ELSE newest
              /\ stale' = (stale \/ r.g # held.gen)
         ELSE UNCHANGED <<held, newest, stale>>
    /\ UNCHANGED <<offered, reach, gen, seq, link, route>>

Next == Offer \/ OrgDown \/ OrgBack \/ Unlink \/ Restart \/ ReadOffers \/ Live \/ Away \/ Reopen \/ Ended \/ Ask \/ Answer

Spec == Init /\ [][Next]_vars

\* Chats are held only for a gateway the window holds an entry for.
WithdrawnHoldsNothing == ~held.present => ~held.chats

\* A reach that ended holds no chats.
EndedHoldsNothing == reach = "ended" => ~held.chats

\* Every read taken was asked in the reach it was taken in.
ChatsFromThisReach == ~stale

\* P's chats keep the route they were first given for as long as P is held.
OneRouteWhileHeld == held.present => held.route = route

\* The read applied is the newest of this generation.
NewestApplied == held.present => held.seq = newest

\* Chats held while P is not live say it is away; live says nothing of away.
AwayShown == (held.chats /\ reach \in {"away", "opening"}) => held.away
LiveNotAway == reach = "live" => ~held.away

\* The window keeps P until an offers read or an unlink says otherwise.
KeptUntilTold == told => held.present
====
