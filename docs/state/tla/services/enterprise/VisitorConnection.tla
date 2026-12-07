---------------- MODULE VisitorConnection ----------------
\* Finite safety abstraction of a visitor's window connecting to resource
\* org B. Person p of home org A opens work B shared with p. The window holds
\* its own key. B owns an offer, a pointer that says "B shared something with
\* p", which the enterprise carries to p's orgs. The window asks A for a
\* statement toward B that binds (person, window key), dials B's address
\* directly, and proves the key. Whether B accepts the statement's signer and
\* person at all is VisitorSession.tla; this model follows the connection.
\*
\* Authorities, each read where it is used and never copied:
\* - B: the offer for p (`offer`: live, and its revision, bumped each time B
\*   makes it again; an offer is resource, person and revision, and a
\*   re-made one may point at different work), and each window's
\*   connection. Two windows of p may both be connected, each on its own
\*   key and statement. B decides every dial
\*   and every refresh against its own offer, never against what the dial
\*   says;
\* - A: who is signed in to the window that asks it to sign, read only when
\*   A signs. A binds the statement to that person and that window's key;
\* - each window: its key (the window's name here) and the dial it has in
\*   flight to B, which carries a statement and names the offer revision the
\*   window read from its home org's copy.
\*
\* Windows: w1 and w2 belong to p. wx belongs to r, another member of A,
\* with whom B shared nothing. w1 may also dial with a statement A signed
\* for w2's key. A window asks A for a statement as it dials or refreshes,
\* so the statement it holds is folded into the dial.
\* Time moves in ticks; a statement lives `Life` ticks from its signing.

EXTENDS Naturals

Life == 2
MaxRev == 2
Windows == {"w1", "w2", "wx"}
People == {"p", "r"}
Holder(w) == IF w = "wx" THEN "r" ELSE "p"
States == {"idle", "dialing", "open", "closed"}

\* Guards a negative control turns off.
CheckLiveOffer == TRUE
CheckOfferForPerson == TRUE
CheckCloseOnWithdraw == TRUE
CheckKeyMatch == TRUE
CheckBindCaller == TRUE
CheckDialRevision == TRUE
CheckExpiry == TRUE
CheckExpiryCloses == TRUE
CheckRefreshOnlyOpen == TRUE

VARIABLES offer, win, seen, staleOpened, reopened

vars == <<offer, win, seen, staleOpened, reopened>>

\* One record per window. While dialing it is the dial in flight: the
\* offer revision it names, and the statement it carries (person, key, age).
\* A connection B closed, for any reason, is `closed`.
\* While open it is B's connection for that window and the statement the
\* connection rests on; the revision is no longer read and is kept at 1.
Idle == [st |-> "idle", rev |-> 1, person |-> "p", key |-> "w1", age |-> 0]
Closed == [Idle EXCEPT !.st = "closed"]
Win == [st: States, rev: 1..MaxRev, person: People, key: Windows,
        age: 0..Life]

\* The person A binds into a statement for window v's key.
Bound(v) == IF CheckBindCaller THEN Holder(v) ELSE "p"

TypeOK ==
  /\ offer \in [live: BOOLEAN, rev: 1..MaxRev]
  /\ win \in [Windows -> Win]
  /\ seen \subseteq {"refresh", "w1expired"}
  /\ staleOpened \in BOOLEAN /\ reopened \in BOOLEAN

Init ==
  /\ offer = [live |-> TRUE, rev |-> 1]
  /\ win = [w \in Windows |-> Idle]
  /\ seen = {}
  /\ staleOpened = FALSE /\ reopened = FALSE

\* B has a live offer for person x.
OfferLiveFor(x) == x = "p" /\ offer.live

\* B withdraws its offer. Every open connection of p ends in the same step.
Withdraw ==
  /\ offer.live
  /\ offer' = [offer EXCEPT !.live = FALSE]
  /\ win' = [w \in Windows |->
              IF CheckCloseOnWithdraw /\ win[w].st = "open"
                   /\ win[w].person = "p"
                THEN Closed ELSE win[w]]
  /\ UNCHANGED <<seen, staleOpened, reopened>>

\* B makes the offer again, under a new revision.
Remake ==
  /\ ~offer.live /\ offer.rev < MaxRev
  /\ offer' = [live |-> TRUE, rev |-> offer.rev + 1]
  /\ UNCHANGED <<win, seen, staleOpened, reopened>>

\* A window that sees a live offer asks A for a statement and dials B with
\* it, naming the offer revision it read. w1 may carry the statement A
\* signed for w2's key instead. A new dial is the only way a closed
\* connection opens again.
DialB(w) ==
  /\ offer.live /\ win[w].st \in {"idle", "closed"}
  /\ \E v \in {w} \cup (IF w = "w1" THEN {"w2"} ELSE {}) :
       win' = [win EXCEPT ![w] = [st |-> "dialing", rev |-> offer.rev,
                                  person |-> Bound(v), key |-> v, age |-> 0]]
  /\ UNCHANGED <<offer, seen, staleOpened, reopened>>

\* B decides a dial from window w, which has proved the key w. It checks
\* its own offer and the statement the dial carries.
Accepts(w, d) ==
  /\ CheckLiveOffer => offer.live
  /\ CheckOfferForPerson => d.person = "p"
  /\ CheckDialRevision => d.rev = offer.rev
  /\ CheckKeyMatch => d.key = w
  /\ CheckExpiry => d.age < Life

\* wx's timing does not matter to any rule, so its dial is decided as it
\* arrives.
DialX ==
  LET d == [st |-> "dialing", rev |-> offer.rev, person |-> Bound("wx"),
            key |-> "wx", age |-> 0]
  IN /\ offer.live /\ win["wx"].st \in {"idle", "closed"}
     /\ Accepts("wx", d)
     /\ win' = [win EXCEPT !["wx"] = [d EXCEPT !.st = "open", !.rev = 1]]
     /\ UNCHANGED <<offer, seen, staleOpened, reopened>>

Decide(w) ==
  /\ win[w].st = "dialing"
  /\ IF Accepts(w, win[w])
       THEN /\ win' = [win EXCEPT ![w].st = "open", ![w].rev = 1]
            /\ staleOpened' = (staleOpened \/ win[w].rev # offer.rev)
       ELSE /\ win' = [win EXCEPT ![w] = Idle]
            /\ UNCHANGED staleOpened
  /\ UNCHANGED <<offer, seen, reopened>>

\* Before the statement expires, the window asks A for a fresh one for its
\* own key and presents it on the connection. B checks it as it
\* checks a dial.
Refresh(w) ==
  /\ IF CheckRefreshOnlyOpen THEN win[w].st = "open"
                             ELSE win[w].st \in {"open", "closed"}
  /\ Bound(w) = win[w].person
  /\ CheckLiveOffer => offer.live
  /\ win' = [win EXCEPT ![w] = [st |-> "open", rev |-> 1,
                                person |-> Bound(w), key |-> w, age |-> 0]]
  /\ reopened' = (reopened \/ win[w].st = "closed")
  /\ seen' = seen \cup {"refresh"}
  /\ UNCHANGED <<offer, staleOpened>>

\* B closes a connection for a reason of its own.
Close(w) ==
  /\ win[w].st = "open"
  /\ win' = [win EXCEPT ![w] = Closed]
  /\ UNCHANGED <<offer, seen, staleOpened, reopened>>

Aged(c) ==
  CASE c.st = "dialing" /\ c.age < Life -> [c EXCEPT !.age = Life]
    [] c.st = "open" /\ c.age + 1 < Life -> [c EXCEPT !.age = @ + 1]
    [] c.st = "open" /\ CheckExpiryCloses -> Closed
    [] c.st = "open" -> [c EXCEPT !.age = Life]
    [] OTHER -> c

\* Time passes. Statements age in connections; a connection whose statement
\* expires ends. A dial is either still in time or arrives too late.
Tick ==
  /\ \E w \in Windows : win[w].st = "open"
                        \/ (win[w].st = "dialing" /\ win[w].age < Life)
  /\ win' = [w \in Windows |-> Aged(win[w])]
  /\ seen' = IF win'["w1"].st = "closed" /\ win["w1"].st = "open"
               THEN seen \cup {"w1expired"} ELSE seen
  /\ UNCHANGED <<offer, staleOpened, reopened>>

\* ---- rules ----

Open(w) == win[w].st = "open"

\* After B has processed a withdrawal, no connection is open for a person
\* with no live offer from B.
SessionNeedsLiveOffer ==
  \A w \in Windows : Open(w) => OfferLiveFor(win[w].person)

\* A connection is open only for the key the statement names, held by a
\* window of that person.
KeyBoundToPerson ==
  \A w \in Windows : Open(w) => win[w].key = w /\ win[w].person = Holder(w)

\* A dial for an older offer revision never opens a connection.
StaleDialDropped == ~staleOpened

\* An open connection always rests on a statement that has not expired.
NoConnectionPastStatement ==
  \A w \in Windows : Open(w) => win[w].age < Life

\* A connection B closed is not reopened without a new dial.
ClosedStaysClosed == ~reopened

Healthy ==
  /\ SessionNeedsLiveOffer /\ KeyBoundToPerson /\ StaleDialDropped
  /\ NoConnectionPastStatement /\ ClosedStaysClosed

Next ==
  /\ Healthy
  /\ \/ Withdraw \/ Remake \/ Tick
     \/ DialX
     \/ \E w \in Windows \ {"wx"} : DialB(w) \/ Decide(w)
     \/ \E w \in Windows : Refresh(w) \/ Close(w)

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NeverOpen == \A w \in Windows : ~Open(w)
NeverTwoWindows == ~(Open("w1") /\ Open("w2"))
NeverRefreshed == "refresh" \notin seen
NeverReconnected == ~("w1expired" \in seen /\ Open("w1"))
NeverWithdrawnWhileDialing ==
  ~(\E w \in Windows : win[w].st = "dialing" /\ ~offer.live)
NeverStaleDialPending ==
  ~(\E w \in Windows : win[w].st = "dialing" /\ win[w].rev # offer.rev
                       /\ offer.live)
NeverClosedByWithdrawal == ~(\E w \in Windows : win[w].st = "closed" /\ ~offer.live)

Witness == TRUE
=============================================================================
