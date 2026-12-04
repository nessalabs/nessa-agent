---------------- MODULE CleanupProof ----------------
EXTENDS Naturals
\* One close of a live agent, its cleanup proof, and what may replace it.
\* Finite safety abstraction; stuttering and incomplete operations are allowed.
\* attGen and provGen are the lifecycle's attachment and provider generations.
\* The close's ticket names both; the proof is fenced on them.
VARIABLES work, att, attGen, provGen, ticket, released, finalized,
          proof, replaced, newer, supersededAtProof, ownRetired
vars == <<work, att, attGen, provGen, ticket, released, finalized,
          proof, replaced, newer, supersededAtProof, ownRetired>>
NoTicket == <<9, 9>>
None == 9
Superseded == replaced \/ newer

Init == /\ work = "Open" /\ att = "Live" /\ attGen = 0 /\ provGen = 0
        /\ ticket = NoTicket /\ released = FALSE /\ finalized = FALSE
        /\ proof = "None" /\ replaced = FALSE /\ newer = FALSE
        /\ supersededAtProof = FALSE /\ ownRetired = None

\* The provider fails by itself: admission is fenced before any cleanup
\* starts, and the attachment is still the live one.
SelfStop == /\ work = "Open" /\ att = "Live" /\ ticket = NoTicket
            /\ work' = "Fenced"
            /\ UNCHANGED <<att, attGen, provGen, ticket, released, finalized,
                           proof, replaced, newer, supersededAtProof, ownRetired>>

\* The close starts its cleanup attempt. A fresh stop retires the
\* attachment at once; one joining the fence keeps it live, because its
\* cleanup may still fail and leave the resources held.
StartClose == /\ work \in {"Open", "Fenced"} /\ ticket = NoTicket
              /\ LET gen == IF work = "Open" THEN attGen + 1 ELSE attGen
                 IN /\ attGen' = gen
                    /\ att' = IF work = "Open" THEN "Absent" ELSE att
                    /\ ticket' = <<gen, provGen>>
              /\ work' = "Stopping"
              /\ UNCHANGED <<provGen, released, finalized, proof, replaced,
                             newer, supersededAtProof, ownRetired>>

Release == /\ work = "Stopping" /\ ~released /\ released' = TRUE
           /\ UNCHANGED <<work, att, attGen, provGen, ticket, finalized,
                          proof, replaced, newer, supersededAtProof, ownRetired>>

\* Confirmed finalization retires an attachment the close left live, and
\* records the generation that its own retirement made.
Finalize == /\ work = "Stopping" /\ released /\ ~finalized
            /\ finalized' = TRUE
            /\ IF att = "Live"
                  THEN /\ attGen' = attGen + 1 /\ att' = "Absent"
                       /\ ownRetired' = attGen + 1
                  ELSE UNCHANGED <<attGen, att, ownRetired>>
            /\ UNCHANGED <<work, provGen, ticket, released, proof, replaced,
                           newer, supersededAtProof>>

\* A confirmed, audited stop opens the agent again (inside finalization in
\* the code, so before the caller records its proof).
Reopen == /\ work = "Stopping" /\ finalized /\ work' = "Open"
          /\ UNCHANGED <<att, attGen, provGen, ticket, released, finalized,
                         proof, replaced, newer, supersededAtProof, ownRetired>>

\* A replacement attachment starts: a new provider generation.
Reattach == /\ work = "Open" /\ att = "Absent" /\ provGen < 1
            /\ provGen' = provGen + 1 /\ att' = "Live"
            /\ replaced' = (ticket # NoTicket)
            /\ UNCHANGED <<work, attGen, ticket, released, finalized, proof,
                           newer, supersededAtProof, ownRetired>>

\* A newer close after reopening owes its own evidence: a fresh stop always
\* moves the attachment generation.
NewerClose == /\ work = "Open" /\ ticket # NoTicket /\ ~newer
              /\ attGen' = attGen + 1 /\ att' = "Absent" /\ newer' = TRUE
              /\ work' = "Closed"
              /\ UNCHANGED <<provGen, ticket, released, finalized, proof,
                             replaced, supersededAtProof, ownRetired>>

\* The close records its cleanup proof under the resource fence: the
\* provider generation is its own, and the attachment generation is the one
\* it named or the one its own retirement made.
Current == /\ provGen = ticket[2]
           /\ (attGen = ticket[1] \/ attGen = ownRetired)
Proof == /\ finalized /\ proof = "None"
         /\ proof' = IF Current THEN "Recorded" ELSE "Stale"
         /\ supersededAtProof' = Superseded
         /\ UNCHANGED <<work, att, attGen, provGen, ticket, released,
                        finalized, replaced, newer, ownRetired>>

Next == SelfStop \/ StartClose \/ Release \/ Finalize \/ Reopen \/ Reattach
        \/ NewerClose \/ Proof
Spec == Init /\ [][Next]_vars

TypeOK == /\ work \in {"Open", "Fenced", "Stopping", "Closed"}
          /\ att \in {"Live", "Absent"}
          /\ attGen \in 0..3 /\ provGen \in 0..1
          /\ ticket \in ({NoTicket} \union ((0..3) \X (0..1)))
          /\ released \in BOOLEAN /\ finalized \in BOOLEAN
          /\ proof \in {"None", "Recorded", "Stale"}
          /\ replaced \in BOOLEAN /\ newer \in BOOLEAN
          /\ supersededAtProof \in BOOLEAN
          /\ ownRetired \in (0..3) \union {None}

\* A close is refused as stale only when something newer replaced it.
\* Its own retirement of the attachment it closed is not a replacement.
StaleOnlyWhenSuperseded == proof = "Stale" => supersededAtProof
\* A proof is never recorded over a replacement or a newer close.
RecordedOnlyWhenCurrent == proof = "Recorded" => ~supersededAtProof
\* Only the close's own retirement is recorded as its own, and only once.
OwnRetirementFollowsTicket == ownRetired # None => ownRetired = ticket[1] + 1
=============================================================================
