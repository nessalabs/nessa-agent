---- MODULE ChangeGuideView ----
\* The guide in the desktop's changes store. Guides are kept by repository
\* root. The listing shown is whatever the latest applied changes.read said
\* (ChangeVersions.tla owns which answer that is), and the conversation's
\* folder can move to another repository once. changes.guide.read answers
\* with the root it read, and its answers travel in any order. The store
\* holds the answer to its latest guide read, and shows it only while its
\* root is the shown listing's, so a guide that lands before its listing
\* is shown once that listing is applied.
EXTENDS Naturals

CONSTANTS Roots, First, MaxEdits, MaxReads
None == [root |-> First, ver |-> 99]

VARIABLES disk, edits, root, shown, gstore, gissued, gAns, held, guide, high, top, current
vars == <<disk, edits, root, shown, gstore, gissued, gAns, held, guide, high, top, current>>

Init ==
  /\ disk = [r \in Roots |-> 0] /\ edits = 0 /\ root = First
  /\ shown = [root |-> First, ver |-> 0]
  /\ gstore = [r \in Roots |-> 99] /\ gissued = 0 /\ gAns = {} /\ held = None
  /\ guide = None /\ high = 0 /\ top = 0 /\ current = FALSE

Edit(r) ==
  /\ edits < MaxEdits /\ edits' = edits + 1
  /\ disk' = [disk EXCEPT ![r] = 1 - disk[r]]
  /\ UNCHANGED <<root, shown, gstore, gissued, gAns, held, guide, high, top, current>>

Move(r) ==
  /\ root = First /\ r # First /\ root' = r
  /\ UNCHANGED <<disk, edits, shown, gstore, gissued, gAns, held, guide, high, top, current>>

\* A listing is applied. The guide shown is the held answer when it is for
\* this root, and none otherwise; whether it is current is decided again.
Show ==
  /\ shown' = [root |-> root, ver |-> disk[root]]
  /\ guide' = IF held.root = root THEN held ELSE None
  /\ current' = (guide'.ver # 99 /\ guide'.root = root /\ guide'.ver = disk[root])
  /\ UNCHANGED <<disk, edits, root, gstore, gissued, gAns, held, high, top>>

\* The agent stores a guide for the version the gateway's check accepted.
WriteGuide ==
  /\ gstore' = [gstore EXCEPT ![root] = disk[root]]
  /\ UNCHANGED <<disk, edits, root, shown, gissued, gAns, held, guide, high, top, current>>

\* changes.guide.read, with the next sequence number; the gateway answers
\* for the repository the folder is in now.
ReadGuide ==
  /\ gissued < MaxReads /\ gissued' = gissued + 1
  /\ gAns' = gAns \cup {[seq |-> gissued + 1, root |-> root, ver |-> gstore[root]]}
  /\ UNCHANGED <<disk, edits, root, shown, gstore, held, guide, high, top, current>>

\* A guide answer lands. Only the answer to the latest read issued is held,
\* and it is shown only while its root is the shown listing's.
GuideArrives ==
  \E a \in gAns:
    /\ gAns' = gAns \ {a}
    /\ IF a.seq = gissued
       THEN /\ held' = IF a.ver = 99 THEN None ELSE [root |-> a.root, ver |-> a.ver]
            /\ guide' = IF held'.root = shown.root THEN held' ELSE None
            /\ high' = a.seq
            /\ top' = IF a.seq > top THEN a.seq ELSE top
            /\ current' = (guide'.ver # 99 /\ guide'.ver = shown.ver)
       ELSE UNCHANGED <<held, guide, high, top, current>>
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

\* A guide held for the shown listing's repository is the guide shown.
GuideShownWhenHeld == (held.ver # 99 /\ held.root = shown.root) => guide = held

Spec == Init /\ [][Next]_vars
====
