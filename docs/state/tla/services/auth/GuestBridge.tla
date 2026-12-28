---------------- MODULE GuestBridge ----------------
\* Finite safety abstraction of a teammate's own gateway L bridging their
\* window to a chat shared from someone's personal gateway P (track G, G-L).
\*
\* Authorities, each read where it is used and never copied:
\* - O's registry: whether a live offer from P reaches Kai (`offer`);
\* - L's dial for (Kai, P): the newest statement handed to it (`held`), the
\*   only statement anything presents to the relay or to P, and the one
\*   bridge under it (`bridge`), which presents exactly that statement;
\* - the relay's live table: whether P is connected to it (`relayUp`);
\* - the window's reach for P: its generation (`gen`, bumped when a read
\*   starts or ends the reach), what its newest read said (`seen`), and what
\*   it shows (`shown`).
\* Answers carry the generation they were asked under; only the current
\* generation's apply. Statements are numbered by signing order (higher is
\* newer); `live` is whether L's clock still holds it unexpired.

EXTENDS Naturals

MaxGen == 2
MaxStmt == 3
Shown == {"nothing", "opening", "live", "away", "retry"}

VARIABLES offer, seen, gen, asks, signed, held, given, ups, bridge,
          relayUp, shown, honest

vars == <<offer, seen, gen, asks, signed, held, given, ups, bridge,
          relayUp, shown, honest>>

NoHeld == [has |-> FALSE, n |-> 0, live |-> FALSE]
NoBridge == [has |-> FALSE, n |-> 0, live |-> TRUE]

Max(a, b) == IF a >= b THEN a ELSE b

TypeOK ==
  /\ offer \in BOOLEAN /\ seen \in BOOLEAN /\ gen \in 0..MaxGen
  /\ asks \subseteq [gen: 0..MaxGen, n: 0..MaxStmt]
  /\ signed \in 0..MaxStmt
  /\ held \in [has: BOOLEAN, n: 0..MaxStmt, live: BOOLEAN]
  /\ given \in 0..MaxStmt
  /\ ups \subseteq 0..MaxGen
  /\ bridge \in [has: BOOLEAN, n: 0..MaxStmt, live: BOOLEAN]
  /\ relayUp \in BOOLEAN /\ shown \in Shown /\ honest \in BOOLEAN

Init ==
  /\ offer = FALSE /\ seen = FALSE /\ gen = 0 /\ asks = {} /\ signed = 0
  /\ held = NoHeld /\ given = 0 /\ ups = {} /\ bridge = NoBridge
  /\ relayUp = TRUE /\ shown = "nothing" /\ honest = TRUE

\* guests.hangUp: L forgets the dial and closes its bridge.
HangUp ==
  /\ held' = NoHeld /\ given' = 0
  /\ bridge' = NoBridge

\* The owner shares with Kai, or stops; O keeps or drops the offer.
SetOffer ==
  /\ offer' = ~offer
  /\ UNCHANGED <<seen, gen, asks, signed, held, given, ups, bridge,
                 relayUp, shown, honest>>

\* P sleeps or wakes: it leaves or rejoins the relay.
SetRelay ==
  /\ relayUp' = ~relayUp
  /\ UNCHANGED <<offer, seen, gen, asks, signed, held, given, ups, bridge,
                 shown, honest>>

\* The window reads O's offers. A read that changes whether P is offered
\* starts a new generation; one that no longer reaches P hangs up.
ReadOffers ==
  /\ offer # seen /\ gen < MaxGen
  /\ gen' = gen + 1
  /\ seen' = offer
  /\ IF offer
       THEN /\ UNCHANGED <<held, given, bridge>>
            /\ shown' = "retry"
       ELSE /\ HangUp /\ shown' = "nothing"
  /\ UNCHANGED <<offer, asks, signed, ups, relayUp, honest>>

\* The window asks O for a statement for L's guest key (first, on a retry,
\* or on the two-minute refresh). O signs only while an offer reaches Kai.
Ask ==
  /\ seen /\ offer /\ signed < MaxStmt
  /\ signed' = signed + 1
  /\ asks' = asks \cup {[gen |-> gen, n |-> signed + 1]}
  /\ UNCHANGED <<offer, seen, gen, held, given, ups, bridge, relayUp,
                 shown, honest>>

\* O's answer reaches the window, which hands it to L (guests.dial). An
\* answer of an older generation is dropped. L keeps the newer of the held
\* and the handed statement, and answers success either way; when it took
\* the handed one and a bridge is open, L refreshes P with it.
Answer ==
  \E a \in asks :
    /\ asks' = asks \ {a}
    /\ IF a.gen = gen /\ seen
         THEN /\ given' = Max(given, a.n)
              /\ IF held.has /\ held.n >= a.n
                   THEN UNCHANGED <<held, bridge>>
                   ELSE /\ held' = [has |-> TRUE, n |-> a.n, live |-> TRUE]
                        /\ bridge' = IF bridge.has
                                       THEN [bridge EXCEPT !.n = a.n]
                                       ELSE bridge
              /\ shown' = IF shown = "retry" THEN "opening" ELSE shown
              /\ ups' = IF shown = "retry" THEN ups \cup {gen} ELSE ups
         ELSE UNCHANGED <<given, held, bridge, shown, ups>>
    /\ UNCHANGED <<offer, seen, gen, signed, relayUp, honest>>

\* L's clock passes the held statement's end: new upgrades are refused; P
\* alone ends a live session (Close).
Expire ==
  /\ held.live
  /\ held' = [held EXCEPT !.live = FALSE]
  /\ UNCHANGED <<offer, seen, gen, asks, signed, given, ups, bridge,
                 relayUp, shown, honest>>

\* L takes the window's upgrade (its own L credential, no ticket) and, with
\* a live held statement, joins the relay. The org relay checks the
\* statement first: P off the relay with a live statement is Offline
\* (away); a refusal of any kind is retried with a fresh statement.
Upgrade ==
  \E u \in ups :
    LET current == u = gen /\ seen
        admitted == held.has /\ held.live
    IN /\ ups' = ups \ {u}
       /\ bridge' = IF current /\ admitted /\ relayUp
                      THEN [has |-> TRUE, n |-> held.n, live |-> held.live]
                      ELSE bridge
       /\ shown' = IF ~current THEN shown
                    ELSE IF ~admitted THEN "retry"
                    ELSE IF relayUp THEN "live"
                    ELSE "away"
       /\ honest' = (honest /\ (shown' = "away" /\ shown # "away"
                                   => ~relayUp /\ held.has /\ held.live))
       /\ UNCHANGED <<offer, seen, gen, asks, signed, held, given, relayUp>>

\* An away or refused reach tries again after a pause.
Retry ==
  /\ seen /\ shown = "away"
  /\ shown' = "retry"
  /\ UNCHANGED <<offer, seen, gen, asks, signed, held, given, ups, bridge,
                 relayUp, honest>>

\* The bridge closes: P ended the session (its statement expired or was
\* refused), or P left the relay.
Close ==
  /\ bridge.has
  /\ bridge' = NoBridge
  /\ shown' = IF shown = "live" THEN "retry" ELSE shown
  /\ UNCHANGED <<offer, seen, gen, asks, signed, held, given, ups,
                 relayUp, honest>>

\* P refuses the statement L refreshed the bridge with; L closes the bridge
\* rather than present an older one, and the window signs again.
RefreshRefused ==
  /\ bridge.has
  /\ bridge' = NoBridge
  /\ shown' = IF shown = "live" THEN "retry" ELSE shown
  /\ UNCHANGED <<offer, seen, gen, asks, signed, held, given, ups,
                 relayUp, honest>>

Next ==
  \/ SetOffer \/ SetRelay \/ ReadOffers \/ Ask \/ Answer \/ Expire
  \/ Upgrade \/ Retry \/ Close \/ RefreshRefused

Spec == Init /\ [][Next]_vars

\* A bridge exists only under a held dial, and presents its statement.
NoBridgeWithoutDial == bridge.has => held.has /\ bridge.n = held.n

\* After a read that no longer reaches P, L holds nothing for it, and no
\* answer of an earlier generation brings it back.
HangUpSticks == held.has => seen

\* L holds the newest statement handed to it.
NewestStatement == held.has => held.n = given

\* A bridge is opened only with a statement L's clock held live.
BridgeOpenedLive == bridge.has => bridge.live

\* Live only with a bridge; anything only while the newest read reaches P;
\* away only when the relay said P is off it with a live statement.
ShownHonest ==
  /\ (shown = "live" => bridge.has)
  /\ (shown # "nothing" => seen)
  /\ honest

\* The window is never left opening with nothing in flight for it.
NotStuck == shown = "opening" => gen \in ups

=============================================================================
