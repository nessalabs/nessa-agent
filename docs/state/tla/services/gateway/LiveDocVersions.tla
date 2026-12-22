---- MODULE LiveDocVersions ----
\* Versions of a live document and the agent's edits to it. How changes are
\* saved and shared is LiveDoc.tla; this keeps its one write at a
\* time and assumes its session claim.
\*
\* The changes are
\*   "seed"  the text the live document starts from,
\*   "more"  a person's typing somewhere else in the text,
\*   "take"  a person's change that takes away the text the agent looks for,
\*   "edit"  the agent's edit_artifact, valid only while that text is there.
\*
\* Two owners that commit separately: the change log, which saves a change
\* together with the versions it owes, and the artifact store, which makes
\* them. A call to either may land after its session is gone.
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANT Restarts

Typing == {"more", "take"}
None == [op |-> "none"]

VARIABLES log, points, copied, versions, seen, mem, write, restarts, agent
vars == <<log, points, copied, versions, seen, mem, write, restarts, agent>>
logVars == <<log, points, copied>>
artifactVars == <<versions, seen>>
sessionVars == <<mem, write, restarts>>

\* log: the changes in saved order. points: the versions owed, [seq, by].
\* copied: the changes a saved copy replaced.
\* mem, write: what the session merged and its one write on the way.
\* versions: [seq, by, text]. seen: the last seq the artifact store settled.
\* agent: its one request: idle, asked, answered, refused.

Range(s) == {s[i] : i \in 1..Len(s)}
Logged == Range(log)
Text(n) == {log[i] : i \in 1..n}
SeqOf(op) == CHOOSE i \in 1..Len(log) : log[i] = op
Max(s) == CHOOSE n \in s : \A m \in s : m <= n
Head1 == Cardinality(mem)

Init ==
  /\ log = <<"seed">> /\ points = {} /\ copied = 0
  /\ versions = <<[seq |-> 1, by |-> "people", text |-> {"seed"}]>> /\ seen = 1
  /\ mem = {"seed"} /\ write = None /\ restarts = 0 /\ agent = "idle"

\* ---- The change log ----

\* The change and the versions it owes are one write.
Landed(w) ==
  /\ log' = IF w.op = "cut" THEN log ELSE Append(log, w.op)
  /\ points' = points \cup w.points

Land ==
  /\ write # None /\ Landed(write) /\ write' = None
  /\ UNCHANGED <<copied, artifactVars, mem, restarts, agent>>

\* The session is lost and another claims the log. A write on its way landed
\* before the claim, its answer lost, or never lands (LiveDoc.tla).
Restart ==
  /\ restarts < Restarts /\ restarts' = restarts + 1
  /\ write # None \/ points # {}
  /\ IF write = None THEN UNCHANGED <<log, points>>
     ELSE Landed(write) \/ UNCHANGED <<log, points>>
  /\ write' = None /\ mem' = {log'[i] : i \in 1..Len(log')}
  /\ UNCHANGED <<copied, artifactVars, agent>>

\* ---- The session ----

Ready == write = None

Send(op, owed) ==
  /\ write' = [op |-> op, points |-> owed]
  /\ mem' = IF op = "cut" THEN mem ELSE mem \cup {op}
  /\ UNCHANGED restarts

Change(op) ==
  /\ Ready /\ op \notin mem /\ Send(op, {})
  /\ UNCHANGED <<logVars, artifactVars, agent>>

\* A saved copy replaces the changes before it, once all of them are in a
\* version that was made.
Copy ==
  /\ Ready /\ points = {} /\ seen = Head1 /\ copied < Head1 /\ Head1 > 1 /\ copied' = Head1
  /\ UNCHANGED <<log, points, artifactVars, sessionVars, agent>>

\* ---- Versions ----

Unversioned == Max({q.seq : q \in points} \cup {seen}) < Head1
People == [seq |-> Head1, by |-> "people"]

Cut ==
  /\ Ready /\ Unversioned /\ Send("cut", {People})
  /\ UNCHANGED <<logVars, artifactVars, agent>>

First == CHOOSE q \in points : \A r \in points : q.seq <= r.seq

\* The artifact store settles a place in the log once; a call for that place
\* or an earlier one changes nothing.
Record(q) ==
  /\ q.seq > seen
  /\ seen' = q.seq
  /\ versions' = Append(versions, [seq |-> q.seq, by |-> q.by, text |-> Text(q.seq)])
  /\ UNCHANGED <<logVars, sessionVars, agent>>

\* The oldest version owed is asked for first. Its call may land after its
\* session is gone.
Make == points # {} /\ Record(First)

\* A call sent again, or answered late, names a place already settled.
Repeat == Len(versions) < 5 /\ \E n \in 1..seen : Record([seq |-> n, by |-> "people"])

\* The log forgets a version owed once the artifact store has settled it.
Made ==
  /\ points # {} /\ First.seq <= seen /\ points' = points \ {First}
  /\ UNCHANGED <<log, copied, artifactVars, sessionVars, agent>>

\* ---- The agent ----

\* Asked again under the same id after a lost answer. Its receipt is the log
\* entry itself. What people typed first gets a version of its own.
Edit ==
  /\ Ready /\ agent \in {"idle", "asked"} /\ "edit" \notin mem
  /\ IF "take" \in mem
     THEN agent' = "refused" /\ UNCHANGED <<sessionVars>>
     ELSE /\ agent' = "asked"
          /\ Send("edit", (IF Unversioned THEN {People} ELSE {})
                          \cup {[seq |-> Head1 + 1, by |-> "agent"]})
  /\ UNCHANGED <<logVars, artifactVars>>

Answer ==
  /\ Ready /\ agent = "asked" /\ "edit" \in mem /\ SeqOf("edit") <= seen
  /\ agent' = "answered"
  /\ UNCHANGED <<logVars, artifactVars, sessionVars>>

Next ==
  \/ Land \/ Restart \/ Copy \/ Cut \/ Make
  \/ Repeat \/ Made \/ Edit \/ Answer \/ \E op \in Typing : Change(op)

Spec == Init /\ [][Next]_vars

\* ---- Rules ----

\* However often it is asked, the edit is saved once.
EditSavedOnce == Cardinality({i \in 1..Len(log) : log[i] = "edit"}) <= 1

\* The edit was saved while the text it names was there.
EditFindsItsText ==
  \A i, j \in 1..Len(log) : (log[i] = "take" /\ log[j] = "edit") => j < i

\* A version is the text at its place in the log, later ones further on.
VersionsAreSavedCopies ==
  /\ \A i \in 1..Len(versions) : versions[i].text = Text(versions[i].seq)
  /\ \A i, j \in 1..Len(versions) : i < j => versions[i].seq < versions[j].seq

\* The agent's version holds its edit and nobody else's new words, and
\* people's versions never hold the edit as new.
AgentVersionIsItsEdit ==
  \A i \in 2..Len(versions) :
    LET new == versions[i].text \ versions[i - 1].text
    IN (versions[i].by = "agent") = ("edit" \in new) /\ ("edit" \in new => new = {"edit"})

\* An edit the agent was told is done is in a version.
AnsweredHasVersion ==
  agent = "answered" => \E i \in 1..Len(versions) : "edit" \in versions[i].text

\* A version still owed can be rebuilt: no saved copy went past it.
OwedCanBeMade == \A q \in points : q.seq <= seen \/ q.seq >= copied
====
