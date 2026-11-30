---- MODULE ChangeGuideView ----
\* The guide in the desktop's changes store. Guides are kept by repository
\* root. The listing shown is whatever the latest applied changes.read said
\* (ChangeVersions.tla owns which answer that is), and the conversation's
\* folder can move to another repository once. changes.guide.read answers
\* with the root it read, and its answers travel in any order.
EXTENDS Naturals

CONSTANTS Roots, First, MaxEdits, MaxReads
None == [root |-> First, ver |-> 99]

VARIABLES disk, edits, root, shown, gstore, gissued, gAns, guide, high, top, current
vars == <<disk, edits, root, shown, gstore, gissued, gAns, guide, high, top, current>>

Init ==
  /\ disk = [r \in Roots |-> 0] /\ edits = 0 /\ root = First
  /\ shown = [root |-> First, ver |-> 0]
  /\ gstore = [r \in Roots |-> 99] /\ gissued = 0 /\ gAns = {}
  /\ guide = None /\ high = 0 /\ top = 0 /\ current = FALSE

Edit(r) ==
  /\ edits < MaxEdits /\ edits' = edits + 1
  /\ disk' = [disk EXCEPT ![r] = 1 - disk[r]]
  /\ UNCHANGED <<root, shown, gstore, gissued, gAns, guide, high, top, current>>

Move(r) ==
  /\ root = First /\ r # First /\ root' = r
  /\ UNCHANGED <<disk, edits, shown, gstore, gissued, gAns, guide, high, top, current>>

\* A listing is applied. A guide for another root goes; whether the guide is
\* current is decided again.
Show ==
  /\ shown' = [root |-> root, ver |-> disk[root]]
  /\ guide' = IF guide.root = root THEN guide ELSE None
  /\ current' = (guide'.ver # 99 /\ guide'.root = root /\ guide'.ver = disk[root])
  /\ UNCHANGED <<disk, edits, root, gstore, gissued, gAns, high, top>>

\* The agent stores a guide for the version the gateway's check accepted.
WriteGuide ==
  /\ gstore' = [gstore EXCEPT ![root] = disk[root]]
  /\ UNCHANGED <<disk, edits, root, shown, gissued, gAns, guide, high, top, current>>

\* changes.guide.read, with the next sequence number; the gateway answers
\* for the repository the folder is in now.
ReadGuide ==
  /\ gissued < MaxReads /\ gissued' = gissued + 1
  /\ gAns' = gAns \cup {[seq |-> gissued + 1, root |-> root, ver |-> gstore[root]]}
  /\ UNCHANGED <<disk, edits, root, shown, gstore, guide, high, top, current>>

\* A guide answer lands. It is applied only when it answers the latest read
\* issued and its root is the shown listing's.
GuideArrives ==
  \E a \in gAns:
    /\ gAns' = gAns \ {a}
    /\ IF a.seq = gissued /\ a.root = shown.root
       THEN /\ guide' = IF a.ver = 99 THEN None ELSE [root |-> a.root, ver |-> a.ver]
            /\ high' = a.seq
            /\ top' = IF a.seq > top THEN a.seq ELSE top
            /\ current' = (a.ver # 99 /\ a.ver = shown.ver)
       ELSE UNCHANGED <<guide, high, top, current>>
    /\ UNCHANGED <<disk, edits, root, shown, gstore, gissued>>

Next ==
  \/ \E r \in Roots: Edit(r) \/ Move(r)
  \/ Show \/ WriteGuide \/ ReadGuide \/ GuideArrives

\* A guide shown belongs to the repository of the listing shown.
GuideForShownRoot == guide.ver # 99 => guide.root = shown.root
\* An answer to an older guide read never replaces a newer one.
GuideNeverOlder == high = top
\* The guide is called current only when written for the shown listing.
GuideCurrentIsReal ==
  current => guide.ver # 99 /\ guide.root = shown.root /\ guide.ver = shown.ver

Spec == Init /\ [][Next]_vars
====
