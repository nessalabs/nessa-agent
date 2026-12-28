---- MODULE LiveDoc ----
\* One live document: two people change it at once through one session of the
\* gateway, the only writer of its change log. Versions and the agent's edits
\* are LiveDocVersions.tla.
\*
\* The text is the set of changes merged so far: a CRDT gives every holder of
\* the same set the same text, in any order. "seed" is the text the live
\* document starts from (its newest version); each person types one change.
\*
\* The session's memory is lost on a crash. The log is saved, one write at a
\* time. A write the gateway gave up on may still land later: `flight` holds
\* every write not yet landed or dropped, whichever session sent it.
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANT MaxGen

People == {"p1", "p2"}
Typed(p) == IF p = "p1" THEN "t1" ELSE "t2"
None == [op |-> "none"]

VARIABLES log, dropped, owner, flight, gen, open, mem, write, conn,
          have, acked, access, late
vars == <<log, dropped, owner, flight, gen, open, mem, write, conn,
          have, acked, access, late>>
storeVars == <<log, dropped, owner>>
sessionVars == <<gen, open, mem, write>>
memberVars == <<conn, have, acked, access>>

\* log: the changes in saved order. dropped: the tombstone of a deleted
\*   artifact's log. owner: the session that claimed the log last.
\* gen, open, mem, write: the session: its number, whether it is open, what
\*   it merged, its one write on the way.
\* conn[p]: the session p is connected to, 0 for none. have[p]: the changes
\*   in p's window. acked[p]: those p was told are saved.
\* late: a change was decided for a person after their access ended.

Range(s) == {s[i] : i \in 1..Len(s)}
Logged == Range(log)

Init ==
  /\ log = <<>> /\ dropped = FALSE /\ owner = 0 /\ flight = {}
  /\ gen = 0 /\ open = FALSE /\ mem = {} /\ write = None
  /\ conn = [p \in People |-> 0] /\ have = [p \in People |-> {}]
  /\ acked = [p \in People |-> {}] /\ access = [p \in People |-> TRUE]
  /\ late = FALSE

\* Everyone connected is told to join again; what they typed stays with them.
Close ==
  /\ open' = FALSE /\ mem' = {} /\ write' = None
  /\ conn' = [p \in People |-> 0]
  /\ UNCHANGED <<gen, have, acked, access>>

\* ---- The change log ----

\* A write lands only for the session that claimed the log last, and never
\* after the document was dropped.
Fits(w) == ~dropped /\ w.gen = owner

\* A saved change of the open session is shown to everyone connected, and
\* only then is it acked.
Land ==
  \E w \in flight :
    /\ flight' = flight \ {w}
    /\ log' = IF Fits(w) THEN Append(log, w.op) ELSE log
    /\ IF Fits(w) /\ w = write
       THEN /\ write' = None
            /\ have' = [p \in People |->
                         IF conn[p] = gen THEN have[p] \cup mem ELSE have[p]]
            /\ acked' = [p \in People |->
                          IF conn[p] = gen /\ w.op = Typed(p) THEN {w.op} ELSE acked[p]]
       ELSE UNCHANGED <<write, have, acked>>
    /\ UNCHANGED <<dropped, owner, gen, open, mem, conn, access, late>>

\* ---- The session ----

Ready == open /\ write = None

\* Opening claims the log and reads it in one step.
Open ==
  /\ ~open /\ gen < MaxGen /\ ~dropped
  /\ gen' = gen + 1 /\ owner' = gen + 1 /\ open' = TRUE
  /\ IF log = <<>>
     THEN LET w == [op |-> "seed", gen |-> gen + 1]
          IN write' = w /\ flight' = flight \cup {w} /\ mem' = {"seed"}
     ELSE write' = None /\ mem' = Logged /\ UNCHANGED flight
  /\ UNCHANGED <<log, dropped, memberVars, late>>

\* The store fails, its answer is lost, or the process dies. The session ends,
\* since its memory may be ahead of the log; the write may still land.
Lost ==
  /\ write # None /\ Close
  /\ \/ flight' = flight \ {write}
     \/ flight' = flight
  /\ UNCHANGED <<storeVars, late>>

Crash ==
  /\ Ready /\ gen < MaxGen /\ Close
  /\ UNCHANGED <<storeVars, flight, late>>

\* ---- People ----

Join(p) ==
  /\ Ready /\ conn[p] # gen /\ access[p]
  /\ conn' = [conn EXCEPT ![p] = gen]
  /\ have' = [have EXCEPT ![p] = @ \cup mem]
  /\ UNCHANGED <<storeVars, flight, sessionVars, acked, access, late>>

\* A person types whether connected or not.
Type(p) ==
  /\ "seed" \in have[p] /\ Typed(p) \notin have[p]
  /\ have' = [have EXCEPT ![p] = @ \cup {Typed(p)}]
  /\ UNCHANGED <<storeVars, flight, sessionVars, conn, acked, access, late>>

\* Access is asked for every change, when it is decided.
Change(p) ==
  /\ Ready /\ conn[p] = gen /\ Typed(p) \in have[p] /\ Typed(p) \notin mem
  /\ access[p]
  /\ late' = (late \/ ~access[p])
  /\ LET w == [op |-> Typed(p), gen |-> gen]
     IN write' = w /\ flight' = flight \cup {w}
  /\ mem' = mem \cup {Typed(p)}
  /\ UNCHANGED <<storeVars, gen, open, memberVars>>

Leave ==
  /\ conn["p1"] # 0 /\ conn' = [conn EXCEPT !["p1"] = 0]
  /\ UNCHANGED <<storeVars, flight, sessionVars, have, acked, access, late>>

\* The session is told and closes the person's connection in one step.
EndAccess ==
  /\ access["p2"]
  /\ access' = [access EXCEPT !["p2"] = FALSE]
  /\ conn' = [conn EXCEPT !["p2"] = 0]
  /\ UNCHANGED <<storeVars, flight, sessionVars, have, acked, late>>

\* The artifact was deleted: its log leaves a tombstone.
Drop ==
  /\ ~dropped /\ dropped' = TRUE /\ log' = <<>> /\ Close
  /\ UNCHANGED <<owner, flight, late>>

Next ==
  \/ Land \/ Lost \/ Open \/ Crash \/ EndAccess \/ Leave \/ Drop
  \/ \E p \in People : Join(p) \/ Type(p) \/ Change(p)

Spec == Init /\ [][Next]_vars

\* ---- Rules ----

\* What a person was told is saved is in the log.
SavedIsKept == dropped \/ \A p \in People : acked[p] \subseteq Logged

\* Nobody is shown a change the log could still lose.
ShownIsKept == dropped \/ \A p \in People : have[p] \ {Typed(p)} \subseteq Logged

\* With no write on its way the session holds exactly what is saved, and so
\* does every connected window that has nothing of its own left to save.
EndsTheSame ==
  (Ready /\ ~dropped) =>
    /\ mem = Logged
    /\ \A p \in People : (conn[p] = gen /\ have[p] \subseteq Logged) => have[p] = Logged

\* The starting text and each change are in the log at most once.
SavedOnce ==
  \A i, j \in 1..Len(log) : log[i] = log[j] => i = j

NothingAfterAccessEnds == ~late /\ (access["p2"] \/ conn["p2"] = 0)

GoneStaysGone == dropped => log = <<>>
====
