---- MODULE ChangeGuideView ----
\* The guide in the desktop's changes store. Guides are kept by repository
\* root. The store starts with no listing; the listing shown is whatever the
\* latest applied changes.read said (ChangeVersions.tla owns which answer
\* that is), and the conversation's folder can move to another repository
\* once. changes.read and changes.guide.read are issued together, both
\* answer with the root they read, and their answers travel in any order.
EXTENDS Naturals

CONSTANTS Roots, First, NoRoot, MaxEdits, MaxReads
NoGuide == 99
NoAnswer == [seq |-> 0, root |-> NoRoot, ver |-> NoGuide]
NoShown == [root |-> NoRoot, ver |-> NoGuide]

VARIABLES disk, edits, root, shown, gstore, gissued, gAns, kept, guide,
          latest, before
vars == <<disk, edits, root, shown, gstore, gissued, gAns, kept, guide,
          latest, before>>

Init ==
  /\ disk = [r \in Roots |-> 0] /\ edits = 0 /\ root = First
  /\ shown = [root |-> NoRoot, ver |-> NoGuide]
  /\ gstore = [r \in Roots |-> NoGuide] /\ gissued = 0 /\ gAns = {}
  /\ kept = NoAnswer /\ guide = NoShown
  /\ latest = NoAnswer /\ before = 0

\* Someone edits the repository the folder is in now.
Edit(r) ==
  /\ r = root /\ edits < MaxEdits /\ edits' = edits + 1
  /\ disk' = [disk EXCEPT ![r] = 1 - disk[r]]
  /\ UNCHANGED <<root, shown, gstore, gissued, gAns, kept, guide, latest, before>>

Move(r) ==
  /\ root = First /\ r # First /\ root' = r
  /\ UNCHANGED <<disk, edits, shown, gstore, gissued, gAns, kept, guide, latest, before>>

\* The guide shown is the kept answer when it is for the shown listing's
\* root, else none.
ShowFrom(k, s) ==
  guide' = IF k.root = s.root THEN [root |-> k.root, ver |-> k.ver] ELSE NoShown

\* A listing is applied.
Show ==
  /\ shown' = [root |-> root, ver |-> disk[root]]
  /\ ShowFrom(kept, shown')
  /\ UNCHANGED <<disk, edits, root, gstore, gissued, gAns, kept, latest, before>>

\* The agent stores a guide for the version the gateway's check accepted.
\* Only the first repository gets one, so a guide shown for the second is
\* always the wrong one.
WriteGuide ==
  /\ root = First
  /\ gstore' = [gstore EXCEPT ![root] = disk[root]]
  /\ UNCHANGED <<disk, edits, root, shown, gissued, gAns, kept, guide, latest, before>>

\* changes.guide.read, with the next sequence number; the gateway answers
\* for the repository the folder is in now.
ReadGuide ==
  /\ gissued < MaxReads /\ gissued' = gissued + 1
  /\ gAns' = gAns \cup {[seq |-> gissued + 1, root |-> root, ver |-> gstore[root]]}
  /\ UNCHANGED <<disk, edits, root, shown, gstore, kept, guide, latest, before>>

\* A guide answer lands. The answer to the latest read issued is kept,
\* whatever its root, and shown only while its root is the shown listing's.
GuideArrives ==
  \E a \in gAns:
    /\ gAns' = gAns \ {a}
    /\ latest' = IF a.seq = gissued THEN a ELSE latest
    /\ before' = kept.seq
    /\ IF a.seq = gissued
       THEN /\ kept' = a
            /\ ShowFrom(kept', shown)
       ELSE UNCHANGED <<kept, guide>>
    /\ UNCHANGED <<disk, edits, root, shown, gstore, gissued>>

Next ==
  \/ \E r \in Roots: Edit(r) \/ Move(r)
  \/ Show \/ WriteGuide \/ ReadGuide \/ GuideArrives

\* A guide shown belongs to the repository of the listing shown.
GuideForShownRoot == guide.ver # NoGuide => guide.root = shown.root
\* An answer to an older guide read never replaces a newer one.
\* before is the read kept just before the last answer landed.
GuideNeverOlder == kept.seq >= before
\* Whatever the order the two answers came in, the guide shown is the latest
\* guide answer whenever that answer is for the shown repository.
GuideIsLatestAnswer ==
  latest.seq > 0 => guide.ver = IF latest.root = shown.root THEN latest.ver ELSE NoGuide
\* The store does not keep whether the guide is current: it is worked out
\* from the guide and the listing shown each time it is read.
Current == guide.ver # NoGuide /\ guide.root = shown.root /\ guide.ver = shown.ver

Spec == Init /\ [][Next]_vars
====
