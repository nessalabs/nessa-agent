----------------------------- MODULE SharedProject -----------------------------
\* A project shared with a person: its Chats tab lists the chats the gateway
\* says the share reaches (shares.listSessions). The owner adds chats, moves one out
\* of the project, or stops the share at any time. Each answer is what the
\* gateway's Cedar admitted when it was made; the tab shows the newest one
\* it got, and a read cut short keeps what it held. Opening a chat is
\* admitted again then, by what reaches the person now, never by the list.
\* The tabs only the owner has (New, a browser) come from who views the page.
EXTENDS Naturals
CONSTANT Chats, MaxSeq, MaxChanges
VARIABLES shared, inProject, changes, asked, reads, shownSeq, top, listed, answered, leaked, ownTab, owns
vars == <<shared, inProject, changes, asked, reads, shownSeq, top, listed, answered, leaked, ownTab, owns>>
still == <<leaked, ownTab, owns>>

Reached == IF owns \/ shared THEN inProject ELSE {}
Viewer == IF owns THEN "owner" ELSE "shared"
\* Which tabs the page offers comes only from who views it.
OffersOwnerTabs(v) == v = "owner"

Init == owns \in BOOLEAN /\ shared = TRUE /\ inProject = {} /\ changes = 0
  /\ asked = 0 /\ reads = {} /\ shownSeq = 0
  /\ top = [seq |-> 0, rows |-> {}, complete |-> TRUE]
  /\ listed = {} /\ answered = {} /\ leaked = FALSE /\ ownTab = FALSE

\* The owner adds a chat to the project, moves one out, or stops or gives
\* back the share.
Add(c) == changes < MaxChanges /\ c \notin inProject /\ inProject' = inProject \cup {c}
  /\ changes' = changes + 1
  /\ UNCHANGED <<shared, asked, reads, shownSeq, top, listed, answered>> /\ UNCHANGED still
Leave(c) == changes < MaxChanges /\ c \in inProject /\ inProject' = inProject \ {c}
  /\ changes' = changes + 1
  /\ UNCHANGED <<shared, asked, reads, shownSeq, top, listed, answered>> /\ UNCHANGED still
Share(s) == ~owns /\ changes < MaxChanges /\ s # shared /\ shared' = s
  /\ changes' = changes + 1
  /\ UNCHANGED <<inProject, asked, reads, shownSeq, top, listed, answered>> /\ UNCHANGED still

\* The window asks shares.listSessions. The gateway answers the chats in the project
\* its Cedar admits now: every page, or only the first, which leaves some out.
Read == asked < MaxSeq /\ asked' = asked + 1
  /\ \E rows \in SUBSET Reached, complete \in BOOLEAN :
       /\ (complete => rows = Reached)
       /\ reads' = reads \cup {[seq |-> asked + 1, rows |-> rows, complete |-> complete]}
  /\ UNCHANGED <<shared, inProject, changes, shownSeq, top, listed, answered>> /\ UNCHANGED still

\* An answer arrives, in any order. Only one newer than the one shown moves
\* the list: a complete one replaces it, a cut-short one adds to it.
Answer == \E a \in reads :
  /\ reads' = reads \ {a}
  /\ answered' = answered \cup a.rows
  /\ top' = (IF a.seq > top.seq THEN a ELSE top)
  /\ (IF a.seq > shownSeq
       THEN shownSeq' = a.seq /\ listed' = (IF a.complete THEN a.rows ELSE listed \cup a.rows)
       ELSE UNCHANGED <<shownSeq, listed>>)
  /\ UNCHANGED <<shared, inProject, changes, asked>> /\ UNCHANGED still

\* They open a listed chat. The gateway admits the read by what reaches the
\* person now; a refused open reads the list again (Read).
Admit(c) == c \in Reached
Open(c) == c \in listed
  /\ leaked' = (leaked \/ (Admit(c) /\ c \notin Reached))
  /\ UNCHANGED <<shared, inProject, changes, asked, reads, shownSeq, top, listed, answered, ownTab, owns>>

\* The tab strip offers New and browser tabs by who views the page.
OwnerTab == OffersOwnerTabs(Viewer) /\ ownTab' = (ownTab \/ ~owns)
  /\ UNCHANGED <<shared, inProject, changes, asked, reads, shownSeq, top, listed, answered, leaked, owns>>

Next == Read \/ Answer \/ OwnerTab
  \/ \E c \in Chats : Add(c) \/ Leave(c) \/ Open(c)
  \/ \E s \in BOOLEAN : Share(s)
Spec == Init /\ [][Next]_vars

TypeOK == shared \in BOOLEAN /\ inProject \subseteq Chats /\ changes \in 0..MaxChanges
  /\ asked \in 0..MaxSeq /\ shownSeq \in 0..MaxSeq /\ listed \subseteq Chats
  /\ answered \subseteq Chats /\ leaked \in BOOLEAN /\ ownTab \in BOOLEAN /\ owns \in BOOLEAN

\* The list shows what the newest answer said, never an older one that came
\* later: a complete newest answer is the whole list.
ListedIsNewest == top.complete => listed = top.rows
\* Every chat the list shows was listed by an answer: the window makes none up.
ListedWasAnswered == listed \subseteq answered
\* A chat is read only while a share reaches it at that moment.
ReadWithinShare == ~leaked
\* The page never offers a tab only the owner has to a share.
NoTabOnlyTheOwnerHas == ~ownTab
==============================================================================
