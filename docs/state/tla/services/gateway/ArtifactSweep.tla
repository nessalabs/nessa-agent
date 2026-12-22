---- MODULE ArtifactSweep ----
\* The sweep that removes files a stop left behind (ArtifactStore.tla),
\* against writes that are putting files beside it, and against a second
\* gateway that takes the store over while the first still runs. A
\* transaction of a gateway that lost the store is refused; its steps on
\* files are not. Every gateway of one store sees one directory.
EXTENDS Naturals, FiniteSets, TLC

Procs == {1, 2}

VARIABLES cur, files, pins, named, w, sw
vars == <<cur, files, pins, named, w, sw>>

\* cur: the gateway that owns the store. files: files on disk; "old" was
\* left by a stop before gateway 1 started. pins[p]: files p is writing, in
\* its memory. named: files a version names. w[p]: the one write of gateway
\* p: idle, pinned, put, named (its transaction is done, its pin is not yet
\* taken away), unsure (its transaction's outcome is unknown), done. sw: one sweep, by gateway p: st (off, listed, pinned,
\* read, refused, done), seen, held.

Init ==
  /\ cur = 1 /\ files = {"old"} /\ pins = [p \in Procs |-> {}] /\ named = {}
  /\ w = [p \in Procs |-> "idle"]
  /\ sw = [st |-> "off", p |-> 0, seen |-> {}, held |-> {}]

File(p) == IF p = 1 THEN "w1" ELSE "w2"
Runs(p) == p <= cur

\* Controls replace these.
Pinned(p) == {File(p)}
RefusesSweep(p) == p # cur
PinsWhenUnsure(p) == pins[p]

Pin(p) ==
  /\ w[p] = "idle" /\ Runs(p)
  /\ pins' = [pins EXCEPT ![p] = Pinned(p)] /\ w' = [w EXCEPT ![p] = "pinned"]
  /\ UNCHANGED <<cur, files, named, sw>>

Put(p) ==
  /\ w[p] = "pinned"
  /\ files' = files \cup {File(p)} /\ w' = [w EXCEPT ![p] = "put"]
  /\ UNCHANGED <<cur, pins, named, sw>>

\* The transaction names the file, or is refused and the file removed.
Commit(p) ==
  /\ w[p] = "put" /\ w' = [w EXCEPT ![p] = "named"]
  /\ IF p = cur THEN named' = named \cup {File(p)} /\ UNCHANGED files
                ELSE files' = files \ {File(p)} /\ UNCHANGED named
  /\ UNCHANGED <<cur, pins, sw>>

\* The database never said what became of the transaction. It can still land
\* while gateway p owns the store. The pin stays for as long as p runs.
Unsure(p) ==
  /\ w[p] = "put" /\ w' = [w EXCEPT ![p] = "unsure"]
  /\ pins' = [pins EXCEPT ![p] = PinsWhenUnsure(p)]
  /\ UNCHANGED <<cur, files, named, sw>>

Land(p) ==
  /\ w[p] = "unsure" /\ p = cur /\ w' = [w EXCEPT ![p] = "done"]
  /\ named' = named \cup {File(p)}
  /\ UNCHANGED <<cur, files, pins, sw>>

Unpin(p) ==
  /\ w[p] = "named" /\ w' = [w EXCEPT ![p] = "done"]
  /\ pins' = [pins EXCEPT ![p] = {}]
  /\ UNCHANGED <<cur, files, named, sw>>

TakeOver == cur = 1 /\ cur' = 2 /\ UNCHANGED <<files, pins, named, w, sw>>

\* The directory first, then what the gateway is writing, then the names,
\* in a transaction only the store's owner may make.
List(p) ==
  /\ sw.st = "off" /\ Runs(p)
  /\ sw' = [st |-> "listed", p |-> p, seen |-> files, held |-> {}]
  /\ UNCHANGED <<cur, files, pins, named, w>>

ReadPins ==
  /\ sw.st = "listed"
  /\ sw' = [sw EXCEPT !.st = "pinned", !.held = pins[sw.p]]
  /\ UNCHANGED <<cur, files, pins, named, w>>

ReadNames ==
  /\ sw.st = "pinned"
  /\ sw' = IF RefusesSweep(sw.p)
           THEN [sw EXCEPT !.st = "refused", !.seen = {}, !.held = {}]
           ELSE [sw EXCEPT !.st = "read", !.held = {},
                           !.seen = (@ \ sw.held) \ named]
  /\ UNCHANGED <<cur, files, pins, named, w>>

Unlink ==
  /\ sw.st = "read" /\ files' = files \ sw.seen
  /\ sw' = [sw EXCEPT !.st = "done", !.seen = {}]
  /\ UNCHANGED <<cur, pins, named, w>>

Next ==
  \/ TakeOver \/ ReadPins \/ ReadNames \/ Unlink
  \/ \E p \in Procs : Pin(p) \/ Put(p) \/ Commit(p) \/ Unsure(p) \/ Land(p)
                      \/ Unpin(p) \/ List(p)

Spec == Init /\ [][Next]_vars

\* Every version's bytes are there, whatever a sweep removed.
VersionHasBytes == named \subseteq files

\* A sweep that ran to its end removed what an earlier stop had left.
SweepRemovesLeftovers == sw.st = "done" => "old" \notin files
====
