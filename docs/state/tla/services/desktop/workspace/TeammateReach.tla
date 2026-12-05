---- MODULE TeammateReach ----
EXTENDS Naturals

\* One personal gateway P that the teammate's window reaches through its own
\* gateway. The organization's offers say whether P has something for the
\* teammate; the reach (`guestReaches` in @nessa/client) shows opening, live,
\* away or ended; P answers `share.received` over each live session. The
\* window holds, per reached gateway, the newest read it took and the chats
\* that read reaches, and registers a guest-only gateway for them.

CONSTANTS MaxGen, MaxSeq

None == "none"
Shown == {None, "opening", "live", "away", "ended"}

VARIABLES
  offered,   \* O's newest offers read names P
  reach,     \* what the reach shows
  gen,       \* reaches started so far: the window's generation for P
  seq,       \* share.received reads asked so far
  inflight,  \* reads asked and not answered: [g, n]
  held,      \* the window's entry for P
  newest     \* the newest read the window applied for this generation

vars == <<offered, reach, gen, seq, inflight, held, newest>>

NoEntry == [present |-> FALSE, gen |-> 0, away |-> FALSE,
            seq |-> 0, chats |-> FALSE, chatsGen |-> 0]

Read == [g : 0..MaxGen, n : 0..MaxSeq]

TypeOK ==
  /\ offered \in BOOLEAN
  /\ reach \in Shown
  /\ gen \in 0..MaxGen /\ seq \in 0..MaxSeq
  /\ inflight \subseteq Read
  /\ held.present \in BOOLEAN /\ held.away \in BOOLEAN /\ held.chats \in BOOLEAN
  /\ newest \in 0..MaxSeq

Init ==
  /\ offered = FALSE
  /\ reach = None /\ gen = 0 /\ seq = 0
  /\ inflight = {}
  /\ held = NoEntry
  /\ newest = 0

\* The organization's offers change.
Offer == /\ offered' = ~offered /\ UNCHANGED <<reach, gen, seq, inflight, held, newest>>

\* The window reads the offers: a newly offered gateway starts a reach and an
\* entry of a new generation; one no longer offered is let go with everything
\* the window held for it. An ended reach is not started again.
ReadOffers ==
  \/ /\ offered /\ ~held.present /\ gen < MaxGen
     /\ gen' = gen + 1
     /\ reach' = "opening"
     /\ held' = [NoEntry EXCEPT !.present = TRUE, !.gen = gen + 1]
     /\ newest' = 0
     /\ UNCHANGED <<offered, seq, inflight>>
  \/ /\ ~offered /\ held.present
     /\ reach' = None /\ held' = NoEntry /\ newest' = 0
     /\ UNCHANGED <<offered, gen, seq, inflight>>

\* The reach, as the library moves it.
Live ==
  /\ reach = "opening" /\ held.present
  /\ reach' = "live"
  /\ held' = [held EXCEPT !.away = FALSE]
  /\ UNCHANGED <<offered, gen, seq, inflight, newest>>

Away ==
  /\ reach = "live"
  /\ reach' = "away"
  /\ held' = [held EXCEPT !.away = TRUE]
  /\ UNCHANGED <<offered, gen, seq, inflight, newest>>

Reopen ==
  /\ reach \in {"live", "away"}
  /\ reach' = "opening"
  /\ held' = [held EXCEPT !.away = held.chats]
  /\ UNCHANGED <<offered, gen, seq, inflight, newest>>

Ended ==
  /\ reach \in {"opening", "live"} /\ held.present
  /\ reach' = "ended"
  /\ held' = [held EXCEPT !.chats = FALSE, !.away = FALSE]
  /\ UNCHANGED <<offered, gen, seq, inflight, newest>>

\* The window asks P what is shared, over the live session.
Ask ==
  /\ reach = "live" /\ held.present /\ seq < MaxSeq
  /\ seq' = seq + 1
  /\ inflight' = inflight \cup {[g |-> held.gen, n |-> seq + 1]}
  /\ UNCHANGED <<offered, reach, gen, held, newest>>

Applies(r) ==
  /\ held.present
  /\ reach = "live"
  /\ r.g = held.gen
  /\ r.n > held.seq

Answer ==
  \E r \in inflight :
    /\ inflight' = inflight \ {r}
    /\ IF Applies(r)
         THEN /\ held' = [held EXCEPT !.seq = r.n, !.chats = TRUE, !.chatsGen = r.g]
              /\ newest' = IF r.n > newest THEN r.n ELSE newest
         ELSE UNCHANGED <<held, newest>>
    /\ UNCHANGED <<offered, reach, gen, seq>>

Next == Offer \/ ReadOffers \/ Live \/ Away \/ Reopen \/ Ended \/ Ask \/ Answer

Spec == Init /\ [][Next]_vars

\* Chats are held only for a gateway the window holds an entry for.
WithdrawnHoldsNothing == ~held.present => ~held.chats

\* A reach that ended holds no chats.
EndedHoldsNothing == reach = "ended" => ~held.chats

\* Chats held were read in this generation of the reach.
ChatsFromThisReach == held.chats => held.chatsGen = held.gen

\* The read applied is the newest of this generation.
NewestApplied == held.present => held.seq = newest

\* Chats held while P is not live say it is away; live says nothing of away.
AwayShown == (held.chats /\ reach \in {"away", "opening"}) => held.away
LiveNotAway == reach = "live" => ~held.away
====
