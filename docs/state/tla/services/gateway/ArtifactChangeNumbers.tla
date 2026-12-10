---- MODULE ArtifactChangeNumbers ----
\* The change number of one artifact. Its versions live in the
\* conversation's session; its comments live in the comment store. Every
\* change of the artifact (a new version, a comment write, its removal) is
\* given a number, and a client applies an answer or event only when its
\* number is higher than the one it shows, so every change must get a
\* number higher than every change before it.
\* The number is the newest version plus the comment store's count of the
\* artifact's comment changes; a removal gets that plus one and is final.
\* A version is recorded, and the artifact removed, under the session lock.
\* A comment write first reads the session without the lock to pick the
\* version it names, then writes while holding the session lock: it reads
\* whether the artifact is listed and its newest version, and runs the
\* comment store's transaction, in one step.
\* Phase A's build has no comment writes; each of its behaviours is a
\* behaviour of this spec with Writes = {}, so the rule holds there too.
EXTENDS Naturals

CONSTANTS Writes, MaxVer

VARIABLES listed, newest, changes, req, top, regressed
vars == <<listed, newest, changes, req, top, regressed>>

\* listed, newest: the session lists the artifact, and its newest version.
\* changes: the comment store's count of the artifact's comment changes,
\*   kept in its row after the artifact's comments are removed.
\* req[w]: st (idle, picked, done) and ver, the version it picked.
\* top: the highest number a change was given so far.
\* regressed: some change was given a number no higher than one before it.

Init ==
  /\ listed = TRUE /\ newest = 1 /\ changes = 0
  /\ req = [w \in Writes |-> [st |-> "idle", ver |-> 0]]
  /\ top = 1 /\ regressed = FALSE

Numbered(n) ==
  /\ top' = IF n > top THEN n ELSE top
  /\ regressed' = (regressed \/ n <= top)

Version ==
  /\ listed /\ newest < MaxVer
  /\ newest' = newest + 1
  /\ Numbered(newest + 1 + changes)
  /\ UNCHANGED <<listed, changes, req>>

Unpublish ==
  /\ listed /\ listed' = FALSE
  /\ Numbered(newest + changes + 1)
  /\ UNCHANGED <<newest, changes, req>>

Pick(w) ==
  /\ req[w].st = "idle"
  /\ IF listed
     THEN \E v \in 1..newest : req' = [req EXCEPT ![w] = [st |-> "picked", ver |-> v]]
     ELSE req' = [req EXCEPT ![w].st = "done"]
  /\ UNCHANGED <<listed, newest, changes, top, regressed>>

Write(w) ==
  /\ req[w].st = "picked"
  /\ req' = [req EXCEPT ![w].st = "done"]
  /\ IF listed
     THEN /\ changes' = changes + 1
          /\ Numbered(newest + changes + 1)
     ELSE UNCHANGED <<changes, top, regressed>>
  /\ UNCHANGED <<listed, newest>>

Next == Version \/ Unpublish \/ \E w \in Writes : Pick(w) \/ Write(w)

Spec == Init /\ [][Next]_vars

ChangeNumberIncreases == ~regressed
====
