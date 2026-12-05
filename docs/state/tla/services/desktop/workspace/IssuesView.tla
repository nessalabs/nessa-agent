---- MODULE IssuesView ----
\* The desktop's copy of one project's issues: snapshot pages bound to the
\* subscription, and the ordered change feed from the head it captured. A page
\* is read and then applied, so a frame can land in between. Every change to
\* an issue, a comment included, stamps it with the next number of the
\* owner's one counter. Access can end the feed, and a shared board whose
\* access comes back opens again from nothing. The peek and the person's
\* moves are in IssuesMoves.tla, the store's incarnation in IssuesHistory.tla.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxSeq
Issues == {1, 2}
Max(a, b) == IF a >= b THEN a ELSE b
None == [state |-> "none", i |-> 1, s |-> 0]

VARIABLES seq, stamp, phase, cursor, paged, synced, page, held, high, drops, reopens
vars == <<seq, stamp, phase, cursor, paged, synced, page, held, high, drops, reopens>>
Zero == [i \in Issues |-> 0]

\* Every write to the held copy keeps the newest change seen.
Hold(h) == /\ held' = h /\ high' = [i \in Issues |-> Max(high[i], h[i])]
Newer(i, s) == [held EXCEPT ![i] = Max(held[i], s)]

Init ==
  /\ seq = 2 /\ stamp = [i \in Issues |-> i]
  /\ phase = "Idle" /\ cursor = 0 /\ paged = {} /\ synced = FALSE
  /\ page = None /\ held = Zero /\ high = Zero /\ drops = 0 /\ reopens = 0

\* An issue of another project of the same owner changes: the owner's one
\* counter moves on, and this project's feed sees only a gap.
Elsewhere ==
  /\ seq < MaxSeq /\ seq' = seq + 1
  /\ UNCHANGED <<stamp, phase, cursor, paged, synced, page, held, high, drops, reopens>>

\* Any reader-visible change to an issue (fields, assignments, a comment).
Change(i) ==
  /\ seq < MaxSeq
  /\ seq' = seq + 1 /\ stamp' = [stamp EXCEPT ![i] = seq + 1]
  /\ UNCHANGED <<phase, cursor, paged, synced, page, held, high, drops, reopens>>

\* Open the feed. After a drop it resumes (resumed: true), so the pages read
\* after the old head stay valid and paging carries on where it was.
\* The first time the head is captured, and the pages follow it.
Subscribe ==
  /\ phase \in {"Idle", "Down"}
  /\ IF phase = "Down"
     THEN /\ phase' = IF synced THEN "Live" ELSE "Loading"
          /\ UNCHANGED <<cursor, paged, synced>>
     ELSE /\ phase' = "Loading" /\ cursor' = seq /\ paged' = {} /\ synced' = FALSE
  /\ UNCHANGED <<seq, stamp, page, held, high, drops, reopens>>

\* The gateway reads the next page, in issue order. Its answer is in flight.
ReadPage(i) ==
  /\ phase = "Loading" /\ page.state = "none"
  /\ i \notin paged /\ \A j \in Issues: j < i => j \in paged
  /\ page' = [state |-> "read", i |-> i, s |-> stamp[i]]
  /\ UNCHANGED <<seq, stamp, phase, cursor, paged, synced, held, high, drops, reopens>>

\* The page answer lands, perhaps after a newer frame for the same issue.
ApplyPage ==
  /\ phase = "Loading" /\ page.state = "read"
  /\ paged' = paged \cup {page.i}
  /\ Hold(Newer(page.i, page.s))
  /\ page' = None
  /\ phase' = IF paged' = Issues THEN "Live" ELSE "Loading"
  /\ synced' = (paged' = Issues)
  /\ UNCHANGED <<seq, stamp, cursor, drops, reopens>>

\* The next frame: the issue with the lowest change number past the cursor,
\* as it stands now (several changes fold into one).
Deliver ==
  /\ phase \in {"Loading", "Live"}
  /\ \E i \in Issues:
       /\ stamp[i] > cursor
       /\ \A j \in Issues: stamp[j] > cursor => stamp[i] <= stamp[j]
       /\ cursor' = stamp[i]
       /\ Hold(Newer(i, stamp[i]))
  /\ UNCHANGED <<seq, stamp, phase, paged, synced, page, drops, reopens>>

\* A dropped connection loses a page answer in flight. What was paged stays.
\* One outage per run: a drop, or a refusal and its reopen.
Drop ==
  /\ phase \in {"Loading", "Live"} /\ drops + reopens < 1
  /\ phase' = "Down" /\ page' = None /\ drops' = drops + 1
  /\ UNCHANGED <<seq, stamp, cursor, paged, synced, held, high, reopens>>

\* Access revoked or the project deleted: the feed ends refused. The window
\* drops this project's copy and does not open the feed again. A page answer
\* already in flight still lands, and is dropped.
Refused ==
  /\ phase \in {"Loading", "Live"}
  /\ phase' = "Ended" /\ held' = Zero /\ high' = Zero
  /\ cursor' = 0 /\ paged' = {} /\ synced' = FALSE
  /\ UNCHANGED <<seq, stamp, page, drops, reopens>>

\* A shared board whose share is given back: the page's new follower finds
\* the copy ended and opens it again from nothing. The feed number moves on,
\* so a page answer from the refused feed is dropped when it lands.
Reopen ==
  /\ phase = "Ended" /\ drops + reopens < 1
  /\ phase' = "Idle" /\ page' = None /\ reopens' = reopens + 1
  /\ cursor' = 0 /\ paged' = {} /\ synced' = FALSE
  /\ UNCHANGED <<seq, stamp, held, high, drops>>

Next ==
  \/ \E i \in Issues: Change(i) \/ ReadPage(i)
  \/ Elsewhere \/ Subscribe \/ ApplyPage \/ Deliver \/ Drop \/ Refused \/ Reopen

\* Nothing the window holds is older than something it already showed.
NeverBackwards == \A i \in Issues: held[i] = high[i]
\* Nothing the window holds is newer than the store.
HeldIsReal == \A i \in Issues: held[i] <= stamp[i]
\* Live: every issue whose last change the cursor covers is held at it.
LiveIsComplete ==
  phase = "Live" => \A i \in Issues: stamp[i] <= cursor => held[i] = stamp[i]
\* A refused feed leaves nothing of the project on screen until it opens again.
EndedHoldsNothing == phase = "Ended" => \A i \in Issues: held[i] = 0

Spec == Init /\ [][Next]_vars
====
