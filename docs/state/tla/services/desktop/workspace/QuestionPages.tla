---- MODULE QuestionPages ----
\* A question an agent asked with its own question tool can ask several
\* things at once. The Needs you viewer shows each as its own page; the
\* person decides each page, and the answer to the whole question goes once,
\* when every page is decided. The gateway's chat list is the authority on
\* which question waits; the window's copy lags it. The agent can replace
\* its question, or stop waiting on it, at any moment. Decided pages belong
\* to the question they were decided for, never to the one that replaced
\* it.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxAsk
Pages == {"p1", "p2"}
Asks == 1..MaxAsk

VARIABLES next, waiting, listed, locks, flight, skip, decided, unsure, got, twice
vars == <<next, waiting, listed, locks, flight, skip, decided, unsure, got, twice>>

\* What the viewer offers: the question the list shows, unless answered here.
Shown == listed # 0 /\ listed \notin decided
Whole(a) == \A p \in Pages: <<a, p>> \in locks

Init ==
  /\ next = 1 /\ waiting = 0 /\ listed = 0 /\ locks = {}
  /\ flight = 0 /\ skip = FALSE /\ decided = {} /\ unsure = {} /\ got = {}
  /\ twice = FALSE

\* The agent asks, or replaces what it asked.
Ask ==
  /\ next <= MaxAsk /\ waiting' = next /\ next' = next + 1
  /\ UNCHANGED <<listed, locks, flight, skip, decided, unsure, got, twice>>

\* The agent stops waiting: answered in the chat, the turn ended.
Leave ==
  /\ waiting # 0 /\ waiting' = 0
  /\ UNCHANGED <<next, listed, locks, flight, skip, decided, unsure, got, twice>>

\* The window's list catches up with the gateway. Pages decided for a
\* question the list no longer shows are let go, unless its answer is going.
Sync ==
  /\ listed # waiting /\ listed' = waiting
  /\ locks' = {l \in locks: l[1] = waiting \/ l[1] = flight}
  /\ UNCHANGED <<next, waiting, flight, skip, decided, unsure, got, twice>>

\* Decide keeps a page's pick for the question the list shows; Change takes
\* it back. Neither while that question's answer is going: what went is what
\* was decided. An answer still going to a question it replaced does not stop
\* them.
Lock(p) ==
  /\ Shown /\ flight # listed
  /\ locks' = locks \cup {<<listed, p>>}
  /\ UNCHANGED <<next, waiting, listed, flight, skip, decided, unsure, got, twice>>
Unlock(p) ==
  /\ Shown /\ flight # listed /\ <<listed, p>> \in locks
  /\ locks' = locks \ {<<listed, p>>}
  /\ UNCHANGED <<next, waiting, listed, flight, skip, decided, unsure, got, twice>>

\* The answer goes once every page of the question the list shows is
\* decided, nothing else is going, and no earlier answer to it may have
\* arrived.
Send ==
  /\ Shown /\ flight = 0 /\ listed \notin unsure /\ Whole(listed)
  /\ flight' = listed /\ skip' = FALSE
  /\ UNCHANGED <<next, waiting, listed, locks, decided, unsure, got, twice>>

\* Skip declines the whole question, whatever was decided; it goes once too.
Decline ==
  /\ Shown /\ flight = 0 /\ listed \notin unsure
  /\ flight' = listed /\ skip' = TRUE
  /\ UNCHANGED <<next, waiting, listed, locks, decided, unsure, got, twice>>

\* The outcome. Sent: the gateway took it for that question, which stops
\* waiting if it still is. Refused (the question was replaced or left): it
\* never arrived. Unknown: it may have arrived, so it is never sent again.
Land ==
  /\ twice' = (twice \/ flight \in got) /\ got' = got \cup {flight}
  /\ waiting' = IF waiting = flight THEN 0 ELSE waiting
Settle ==
  /\ flight # 0
  /\ \/ /\ Land /\ decided' = decided \cup {flight} /\ UNCHANGED unsure
     \/ /\ Land /\ unsure' = unsure \cup {flight} /\ UNCHANGED decided
     \/ UNCHANGED <<decided, unsure, got, twice, waiting>>
  /\ flight' = 0 /\ skip' = FALSE
  /\ UNCHANGED <<next, listed, locks>>

Next ==
  /\ ~twice
  /\ \/ Ask \/ Leave \/ Sync \/ Send \/ Decline \/ Settle
     \/ \E p \in Pages: Lock(p) \/ Unlock(p)

\* An answer goes whole: every page of its question decided, and kept so
\* while it is going. A decline carries no picks.
WholeAnswer == (flight # 0 /\ ~skip) => Whole(flight)
\* No question gets the person's answer twice from this viewer.
AnsweredOnce == ~twice

Spec == Init /\ [][Next]_vars
====
