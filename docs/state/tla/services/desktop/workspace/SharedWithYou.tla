----------------------------- MODULE SharedWithYou -----------------------------
\* The side of the person work is shared with (phase 8D). Their window reads
\* share.received and offers what the newest answer it shows says: Read
\* only, a Comment field, or the full composer. The gateway admits each read,
\* comment and send by the share it holds at that moment, which the owner
\* may change, stop, or let end at any time. A refused step shows "Your access
\* ended"; an answer that no longer reaches them does too.
EXTENDS Naturals
CONSTANT MaxSeq, MaxChanges
VARIABLES role, changes, asked, reads, shownSeq, top, offered, ended, acted, endedRight
vars == <<role, changes, asked, reads, shownSeq, top, offered, ended, acted, endedRight>>
flags == <<acted, endedRight>>

\* "none": not shared, stopped, or past its end.
Roles == {"none", "read", "comment", "use"}
Rank(r) == CASE r = "none" -> 0 [] r = "read" -> 1 [] r = "comment" -> 2 [] r = "use" -> 3

Init == role = "read" /\ changes = 0 /\ asked = 0 /\ reads = {} /\ shownSeq = 0
  /\ top = [seq |-> 0, role |-> "none"] /\ offered = "none" /\ ended = FALSE
  /\ acted = TRUE /\ endedRight = TRUE

Healthy == acted /\ endedRight

\* The owner changes the share, stops it, or its end passes.
Owner(r) == changes < MaxChanges /\ r # role /\ role' = r /\ changes' = changes + 1
  /\ UNCHANGED <<asked, reads, shownSeq, top, offered, ended>> /\ UNCHANGED flags

\* The window reads share.received.
Read == asked < MaxSeq /\ asked' = asked + 1
  /\ reads' = reads \cup {[seq |-> asked + 1, role |-> role]}
  /\ UNCHANGED <<role, changes, shownSeq, top, offered, ended>> /\ UNCHANGED flags

\* An answer arrives, in any order. The newest one shown sets what the view
\* offers; one that no longer reaches them ends the view.
Answer == \E a \in reads :
  /\ reads' = reads \ {a}
  /\ (IF a.seq > shownSeq
       THEN shownSeq' = a.seq /\ offered' = a.role /\ ended' = (a.role = "none")
       ELSE UNCHANGED <<shownSeq, offered, ended>>)
  /\ top' = (IF a.seq > top.seq THEN a ELSE top)
  /\ UNCHANGED <<role, changes, asked>> /\ UNCHANGED flags

\* They read (1), comment (2) or send (3): offered only up to what the view
\* shows, admitted only by the share the gateway holds now. Refused, the view
\* says their access ended.
Act(need) == ~ended /\ Rank(offered) >= need
  /\ (IF Rank(role) >= need
       THEN acted' = (acted /\ Rank(role) >= need) /\ UNCHANGED <<ended, endedRight>>
       ELSE ended' = TRUE /\ endedRight' = (endedRight /\ Rank(role) < need)
            /\ UNCHANGED acted)
  /\ UNCHANGED <<role, changes, asked, reads, shownSeq, top, offered>>

Next == Healthy /\ (Read \/ Answer \/ \E r \in Roles : Owner(r) \/ \E need \in 1..3 : Act(need))
Spec == Init /\ [][Next]_vars

TypeOK == role \in Roles /\ changes \in 0..MaxChanges /\ asked \in 0..MaxSeq
  /\ shownSeq \in 0..MaxSeq /\ offered \in Roles /\ ended \in BOOLEAN
  /\ acted \in BOOLEAN /\ endedRight \in BOOLEAN

\* Every step they took was one the share allowed at that moment.
ActedWithinShare == acted
\* The view offers what the newest answer said, never an older one that came later.
OfferedIsNewest == offered = top.role
\* "Your access ended" shows only after the gateway said so.
EndedOnlyWhenRefused == endedRight
==============================================================================
