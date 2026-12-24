----------------------------- MODULE SharedWithYou -----------------------------
\* The side of the person work is shared with (phase 8D). Their window reads
\* shares.listReceived and offers what the newest answer it shows says: Read
\* only, a Comment field, or the full composer. The gateway admits each read,
\* comment and send by the share it holds at that moment, which the owner
\* may change, stop, or let end at any time. Only an answer that no longer
\* reaches them shows "Your access ended": a refused step reads again, since
\* a refusal may be a share lowered under them. The owner and the person it
\* is shared with see the same view: what it offers comes only from who views
\* it (Viewer), so a step only the owner takes is never offered to a share.
EXTENDS Naturals
CONSTANT MaxSeq, MaxChanges
VARIABLES owns, role, changes, asked, reads, shownSeq, top, offered, ended, acted, ownStep
vars == <<owns, role, changes, asked, reads, shownSeq, top, offered, ended, acted, ownStep>>
flags == <<acted, ownStep>>

\* "none": not shared, stopped, or past its end.
Roles == {"none", "read", "comment", "use"}
Rank(r) == CASE r = "none" -> 0 [] r = "read" -> 1 [] r = "comment" -> 2 [] r = "use" -> 3
  [] r = "owner" -> 4

\* Who views the one view: its owner, or what the newest answer shown gives.
Viewer == IF owns THEN "owner" ELSE offered

Init == owns \in BOOLEAN /\ role = "read" /\ changes = 0 /\ asked = 0 /\ reads = {} /\ shownSeq = 0
  /\ top = [seq |-> 0, role |-> "none", gone |-> FALSE, complete |-> TRUE]
  /\ offered = "none" /\ ended = FALSE /\ acted = TRUE /\ ownStep = FALSE

Healthy == acted

\* The owner's own view reads no shares: it is theirs. For the person it is
\* shared with, the owner changes the share, stops it, or its end passes.
Owner(r) == ~owns /\ changes < MaxChanges /\ r # role /\ role' = r /\ changes' = changes + 1
  /\ UNCHANGED <<owns, asked, reads, shownSeq, top, offered, ended>> /\ UNCHANGED flags

\* The window reads shares.listReceived: every page of it, or only the first ones,
\* which may leave the share that reaches them unlisted.
Read == ~owns /\ asked < MaxSeq /\ asked' = asked + 1
  /\ \E complete \in BOOLEAN, listed \in {role, "none"} :
       /\ (complete => listed = role)
       /\ reads' = reads \cup {[seq |-> asked + 1, role |-> listed,
                                gone |-> role = "none", complete |-> complete]}
  /\ UNCHANGED <<owns, role, changes, shownSeq, top, offered, ended>> /\ UNCHANGED flags

\* An answer arrives, in any order. The newest one shown sets what the view
\* offers; a complete one that no longer reaches them ends the view.
Answer == \E a \in reads :
  /\ reads' = reads \ {a}
  /\ (IF a.seq > shownSeq
       THEN shownSeq' = a.seq /\ offered' = a.role /\ ended' = (a.role = "none" /\ a.complete)
       ELSE UNCHANGED <<shownSeq, offered, ended>>)
  /\ top' = (IF a.seq > top.seq THEN a ELSE top)
  /\ UNCHANGED <<owns, role, changes, asked>> /\ UNCHANGED flags

\* They read (1), comment (2) or send (3), or take a step only the owner
\* takes (4: stop, model, approvals, issue status): offered only up to what
\* the view gives its viewer, admitted only by what the gateway holds now. A
\* share is refused, the view reads again (Read) and waits for that answer.
Act(need) == ~ended /\ Rank(Viewer) >= need
  /\ ownStep' = (ownStep \/ (need = 4 /\ ~owns))
  /\ (IF owns \/ Rank(role) >= need
       THEN acted' = (acted /\ (owns \/ Rank(role) >= need)) /\ UNCHANGED ended
       ELSE UNCHANGED <<acted, ended>>)
  /\ UNCHANGED <<owns, role, changes, asked, reads, shownSeq, top, offered>>

Next == Healthy /\ (Read \/ Answer \/ \E r \in Roles : Owner(r) \/ \E need \in 1..4 : Act(need))
Spec == Init /\ [][Next]_vars

TypeOK == owns \in BOOLEAN /\ role \in Roles /\ changes \in 0..MaxChanges /\ asked \in 0..MaxSeq
  /\ shownSeq \in 0..MaxSeq /\ offered \in Roles /\ ended \in BOOLEAN
  /\ acted \in BOOLEAN /\ ownStep \in BOOLEAN

\* Every step they took was one the share allowed at that moment.
ActedWithinShare == acted
\* The view offers what the newest answer said, never an older one that came later.
OfferedIsNewest == offered = top.role
\* "Your access ended" shows only when the share no longer reached them.
EndedOnlyWhenGone == ended => top.gone
\* The one view never offers a step only the owner takes to a share.
OwnerStepsOnlyByOwner == ~ownStep
==============================================================================
