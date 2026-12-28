---- MODULE LiveDocWhole ----
\* A whole document saved over the version its writer read, while people type
\* in the live text. How versions are owed and made is LiveDocVersions.tla;
\* here one is owed at a time and the artifact store never fails.
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Typing, Asks, Restarts

None == "none"
Whole == "whole"

VARIABLES log, owed, versions, mem, write, restarts, asks, state, base, at
vars == <<log, owed, versions, mem, write, restarts, asks, state, base, at>>
askVars == <<asks, state, base, at>>

\* log: the changes in saved order; the text at a place is the changes up to
\* it. owed: the place a version is owed for, 0 for none. versions: the place
\* each version is the text of. mem, write: the changes the session merged and
\* its one write on the way, a change or a version owed.
\* state: idle, read, asked, answered, stale. base: the version read. at: where
\* the log was when the save was refused. asks: how often it was sent.

Text(n) == {log[i] : i \in 1..n}
Newest == Len(versions)
Head1 == Cardinality(mem)
Max(a, b) == IF a > b THEN a ELSE b
InAVersion == Max(owed, versions[Newest])
Unversioned == InAVersion < Head1
Ready == write = None

Init ==
  /\ log = <<"seed">> /\ owed = 0 /\ versions = <<1>> /\ mem = {"seed"}
  /\ write = None /\ restarts = 0
  /\ asks = 0 /\ state = "idle" /\ base = 0 /\ at = 0

\* ---- The change log ----

\* A whole document is saved together with the version it owes.
Landed(w) ==
  /\ log' = IF w = "cut" THEN log ELSE Append(log, w)
  /\ owed' = IF w \in {"cut", Whole} THEN Len(log') ELSE owed

Land ==
  /\ ~Ready /\ Landed(write) /\ write' = None
  /\ UNCHANGED <<versions, mem, restarts, askVars>>

\* The session is lost. Its write landed, its answer lost, or never lands.
Restart ==
  /\ restarts < Restarts /\ restarts' = restarts + 1 /\ ~Ready
  /\ Landed(write) \/ UNCHANGED <<log, owed>>
  /\ write' = None /\ mem' = {log'[i] : i \in 1..Len(log')}
  /\ UNCHANGED <<versions, askVars>>

\* ---- The session ----

Send(w) ==
  /\ write' = w /\ mem' = IF w = "cut" THEN mem ELSE mem \cup {w}
  /\ UNCHANGED <<log, owed, versions, restarts>>

Type(t) == Ready /\ t \notin mem /\ Send(t) /\ UNCHANGED askVars

\* Done, five minutes, the last writer left, or a save that met typing.
Cut == Ready /\ Unversioned /\ owed = 0 /\ Send("cut") /\ UNCHANGED askVars

Make ==
  /\ owed # 0 /\ versions' = Append(versions, owed) /\ owed' = 0
  /\ UNCHANGED <<log, mem, write, restarts, askVars>>

\* ---- The writer of the whole document ----

Read ==
  /\ state = "idle" /\ state' = "read" /\ base' = Newest
  /\ UNCHANGED <<log, owed, versions, mem, write, restarts, asks, at>>

\* Sent, and sent again after a lost answer. It replaces the live text only
\* while that is still the text of the version read. Typing in no version yet
\* is made one first (Cut), so whoever is refused can read what was in the way.
Save ==
  /\ Ready /\ state \in {"read", "asked"} /\ asks < Asks /\ asks' = asks + 1
  /\ Whole \notin mem /\ owed = 0
  /\ ~Unversioned
  /\ IF base = Newest
     THEN state' = "asked" /\ at' = at /\ Send(Whole)
     ELSE /\ state' = "stale" /\ at' = Head1
          /\ UNCHANGED <<log, owed, versions, mem, write, restarts>>
  /\ UNCHANGED base

\* The receipt is the log entry; the answer waits for the version.
Answer ==
  /\ Ready /\ state = "asked"
  /\ \E i \in 1..Newest : Whole \in Text(versions[i])
  /\ state' = "answered"
  /\ UNCHANGED <<log, owed, versions, mem, write, restarts, asks, base, at>>

Next ==
  \/ Land \/ Restart \/ Cut \/ Make \/ Read \/ Save \/ Answer
  \/ \E t \in Typing : Type(t)

Spec == Init /\ [][Next]_vars

\* ---- Rules ----

\* However often it is asked, the document is saved once.
WholeSavedOnce == Cardinality({i \in 1..Len(log) : log[i] = Whole}) <= 1

\* It replaced exactly the text its writer had read.
WholeReplacesWhatWasRead ==
  \A i \in 1..Len(log) : log[i] = Whole => Text(i - 1) = Text(versions[base])

\* Whoever is refused can read everything that was in the way.
RefusedCanReadAgain == state = "stale" => at <= InAVersion

\* A save that landed is never answered with a refusal when it is asked again.
SavedIsNotRefused == state = "stale" => Whole \notin Text(Len(log))

\* Once its writer is told it is done, it is in a version of its own.
AnsweredHasItsVersion ==
  state = "answered" => \E i \in 2..Newest :
    Text(versions[i]) \ Text(versions[i - 1]) = {Whole}
====
