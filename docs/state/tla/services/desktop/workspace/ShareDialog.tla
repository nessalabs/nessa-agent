------------------------------ MODULE ShareDialog ------------------------------
\* The owner's side of sharing (phase 8D). The window reads the shares on
\* one piece of work (shares.list) and sends a change naming the revision it
\* read (shares.set / shares.revoke with expectedRevision). The gateway alone
\* decides: a change lands only from the share's revision now, else it is
\* refused revision_moved and the window reads again. Someone else in the
\* owning team may change the same share at any time, and its end time may
\* pass. An answer to an older read is dropped by its sequence number.
EXTENDS Naturals
CONSTANT MaxRev, MaxSeq
VARIABLES role, rev, asked, reads, shownSeq, shownRev, shownRole, seenRev, saved
vars == <<role, rev, asked, reads, shownSeq, shownRev, shownRole, seenRev, saved>>
window == <<asked, reads, shownSeq, shownRev, shownRole, seenRev>>

\* "none": no share, stopped or past its end time.
Roles == {"none", "read", "use"}

Init == role = "none" /\ rev = 0
  /\ asked = 0 /\ reads = {} /\ shownSeq = 0 /\ shownRev = 0 /\ shownRole = "none"
  /\ seenRev = 0 /\ saved = TRUE

\* Nothing moves once a bad save is recorded, so a weakened model still fits
\* the checker's bound.
Healthy == saved

\* Someone else in the owning team changes the share, or its end passes.
Elsewhere(r) == rev < MaxRev /\ r # role /\ role' = r /\ rev' = rev + 1
  /\ UNCHANGED saved /\ UNCHANGED window

\* The window reads shares.list: what the gateway holds now.
Read == asked < MaxSeq /\ asked' = asked + 1
  /\ reads' = reads \cup {[seq |-> asked + 1, rev |-> rev, role |-> role]}
  /\ UNCHANGED <<role, rev, shownSeq, shownRev, shownRole, seenRev, saved>>

\* An answer arrives, in any order; only one newer than the shown one shows.
Answer == \E a \in reads :
  /\ reads' = reads \ {a}
  /\ (IF a.seq > shownSeq
       THEN shownSeq' = a.seq /\ shownRev' = a.rev /\ shownRole' = a.role
            /\ seenRev' = (IF a.rev > seenRev THEN a.rev ELSE seenRev)
       ELSE UNCHANGED <<shownSeq, shownRev, shownRole, seenRev>>)
  /\ UNCHANGED <<role, rev, asked, saved>>

\* The person picks an access, or Remove, on a row or in the dialog. The
\* change names the revision shown; the gateway takes it only from the
\* revision it holds now. Taken or refused, the window reads again.
Change(r) == rev < MaxRev /\ asked < MaxSeq /\ r # shownRole
  /\ (IF shownRev = rev
       THEN role' = r /\ rev' = rev + 1 /\ saved' = (saved /\ shownRev = rev)
       ELSE UNCHANGED <<role, rev, saved>>)
  /\ asked' = asked + 1
  /\ reads' = reads \cup {[seq |-> asked + 1, rev |-> rev', role |-> role']}
  /\ UNCHANGED <<shownSeq, shownRev, shownRole, seenRev>>

Next == Healthy /\ (Read \/ Answer \/ \E r \in Roles : Elsewhere(r) \/ Change(r))
Spec == Init /\ [][Next]_vars

TypeOK == role \in Roles /\ rev \in 0..MaxRev /\ asked \in 0..MaxSeq
  /\ shownSeq \in 0..MaxSeq /\ shownRev \in 0..MaxRev /\ shownRole \in Roles
  /\ seenRev \in 0..MaxRev /\ saved \in BOOLEAN

\* A change is saved only from the revision the person was shown.
SavedFromShown == saved
\* The window shows the newest answer it has shown, never an older one.
ShownIsNewest == shownRev = seenRev
\* What the window shows was true at some revision up to now.
ShownNeverAhead == shownRev <= rev
==============================================================================
