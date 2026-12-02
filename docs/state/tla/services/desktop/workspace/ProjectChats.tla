---- MODULE ProjectChats ----
\* The Chats tab of a project page in the Tasks layout. Chats lists the
\* project's chats. A click on a chat peeks at it: the chat opens over the
\* list, live, and the workspace's pane draws it. Opening a chat (from the
\* peek, or Return on a row) turns the Chats tab into that chat, in place, so
\* browsing the list never piles up tabs. A chat that already has a tab, and
\* the lead, are brought forward instead, and Chats stays. Command-click opens
\* the chat in a tab just right of Chats, behind it. The places slice owns the tabs and the workspace's focused pane
\* owns what is drawn, kept in step by the root reducer as in ProjectTabs.
\*
\* One project is modelled: its lead c1, one thread t with chat tab "chat",
\* and "other", which stands for any tab that draws no conversation (Tasks, a
\* task, a browser). x stands for a conversation outside the project. The
\* step rules are recorded by every step in flags of their own, so the
\* checker reads them as invariants of the state the step left.
EXTENDS Naturals, Sequences, FiniteSets

Kinds == {"chats", "chat", "other"}
Convs == {"c1", "t", "x"}

VARIABLES tabs, front, peek, inFront, ev, replaceOk, behindOk
vars == <<tabs, front, peek, inFront, ev, replaceOk, behindOk>>

Range(s) == {s[i] : i \in DOMAIN s}
Has(k) == k \in Range(tabs)
Index(s, k) == CHOOSE i \in DOMAIN s : s[i] = k
Remove(s, k) == SelectSeq(s, LAMBDA y : y # k)
Ensure(s, k) == IF k \in Range(s) THEN s ELSE Append(s, k)
\* Tab a swapped for tab k where it stands.
Swap(s, a, k) == [i \in DOMAIN s |-> IF s[i] = a THEN k ELSE s[i]]
\* Tab k put just to the right of tab a.
After(s, a, k) ==
  SubSeq(s, 1, Index(s, a)) \o <<k>> \o SubSeq(s, Index(s, a) + 1, Len(s))

Neighbour(s, k) ==
  LET i == Index(s, k) IN
  IF i < Len(s) THEN s[i + 1] ELSE IF i > 1 THEN s[i - 1] ELSE "lead"

\* The conversation a tab draws: Chats draws the chat it peeks at, if any;
\* the others draw none.
ConvOf(k, pk) ==
  IF k = "lead" THEN "c1" ELSE IF k = "chat" THEN "t" ELSE IF k = "chats" THEN pk ELSE "none"
Conv(k) == ConvOf(k, peek)
\* The pane after the tabs moved: a tab that draws a conversation opens it.
PaneOf(fr, pk, pane) == IF ConvOf(fr, pk) # "none" THEN ConvOf(fr, pk) ELSE pane

TypeOK ==
  /\ Range(tabs) \subseteq Kinds
  /\ front \in {"lead"} \cup Kinds
  /\ peek \in {"none", "c1", "t"}
  /\ inFront \in Convs
  /\ ev \in {"pick", "pickTab", "gone", "other"}
  /\ {replaceOk, behindOk} \subseteq BOOLEAN

Init ==
  /\ tabs = <<>> /\ front = "lead" /\ peek = "none" /\ inFront = "c1" /\ ev = "other"
  /\ replaceOk = TRUE /\ behindOk = TRUE

\* The + menu's Chats: the one Chats tab, opened or brought forward. Like
\* Tasks it draws no conversation, so the pane is left as it is.
AddChats ==
  /\ tabs' = Ensure(tabs, "chats") /\ front' = "chats" /\ ev' = "other"
  /\ inFront' = PaneOf("chats", peek, inFront)
  /\ UNCHANGED peek

\* The + menu's other kinds, or a task opened in its own tab.
AddOther ==
  /\ tabs' = Ensure(tabs, "other") /\ front' = "other" /\ ev' = "other"
  /\ UNCHANGED <<peek, inFront>>

Select(k) ==
  /\ (k = "lead" \/ Has(k))
  /\ front' = k /\ ev' = "other" /\ inFront' = PaneOf(k, peek, inFront)
  /\ UNCHANGED <<tabs, peek>>

Close(k) ==
  /\ Has(k)
  /\ LET fr == IF front = k THEN Neighbour(tabs, k) ELSE front IN
       /\ tabs' = Remove(tabs, k)
       /\ front' = fr
       /\ peek' = IF k = "chats" THEN "none" ELSE peek
       /\ inFront' = PaneOf(fr, IF k = "chats" THEN "none" ELSE peek, inFront)
  /\ ev' = "other"

\* A click on a chat in the Chats list peeks at it, over the list; a peek
\* steps to another chat the same way. Closing the peek leaves the pane as it
\* is, hidden behind the list.
Peek(s) ==
  /\ front = "chats"
  /\ peek' = s /\ inFront' = s /\ ev' = "other"
  /\ UNCHANGED <<tabs, front>>

Unpeek ==
  /\ front = "chats" /\ peek # "none"
  /\ peek' = "none" /\ ev' = "other"
  /\ UNCHANGED <<tabs, front, inFront>>

\* Opening a chat from the list or its peek. The peek ends.
Pick(s) ==
  /\ front = "chats"
  /\ CASE s = "c1" -> front' = "lead" /\ tabs' = tabs
       [] Has("chat") -> front' = "chat" /\ tabs' = tabs
       [] OTHER -> front' = "chat" /\ tabs' = Swap(tabs, "chats", "chat")
  /\ peek' = "none"
  /\ inFront' = PaneOf(front', "none", inFront) /\ ev' = "pick"

\* Command-click on a chat in the Chats list: a tab right of Chats, behind it.
PickTab ==
  /\ front = "chats"
  /\ tabs' = IF Has("chat") THEN tabs ELSE After(tabs, "chats", "chat")
  /\ ev' = "pickTab"
  /\ UNCHANGED <<front, peek, inFront>>

\* The workspace brings a conversation forward by itself (an agent, the
\* switcher): the lead is followed onto the lead tab, t into its chat tab.
\* One outside the project, x, comes forward here only while the page draws
\* no conversation (behind Chats or another tab); otherwise the page itself
\* is left, which ProjectTabs models.
Opened(s) ==
  /\ inFront' = s /\ ev' = "other"
  /\ CASE s = "c1" -> front' = "lead" /\ tabs' = tabs
       [] s = "t" -> front' = "chat" /\ tabs' = Ensure(tabs, "chat")
       [] OTHER -> front' = front /\ tabs' = tabs
  /\ s = "x" => Conv(front) = "none"
  /\ UNCHANGED peek

\* Thread t is deleted: its chat tab goes as if closed, and a peek at it ends.
Deleted ==
  /\ Has("chat") \/ peek = "t"
  /\ LET fr == IF front = "chat" THEN Neighbour(tabs, "chat") ELSE front
         pk == IF peek = "t" THEN "none" ELSE peek IN
       /\ tabs' = Remove(tabs, "chat")
       /\ front' = fr
       /\ peek' = pk
       /\ inFront' = IF inFront = "t" THEN PaneOf(fr, pk, "x") ELSE PaneOf(fr, pk, inFront)
  /\ ev' = "gone"

Move ==
  \/ AddChats \/ AddOther \/ PickTab \/ Deleted \/ Unpeek
  \/ \E k \in {"lead"} \cup Kinds : Select(k)
  \/ \E k \in Kinds : Close(k)
  \/ \E s \in {"c1", "t"} : Pick(s) \/ Peek(s)
  \/ \E s \in Convs : Opened(s)

StepRules ==
  /\ replaceOk' =
       ((ev' = "pick" /\ front' = "chat" /\ ~Has("chat"))
          => /\ ~("chats" \in Range(tabs'))
             /\ Len(tabs') = Len(tabs)
             /\ tabs'[Index(tabs, "chats")] = "chat")
  /\ behindOk' =
       (ev' = "pickTab"
          => /\ front' = front /\ inFront' = inFront
             /\ Has("chat") \/ tabs' = After(tabs, "chats", "chat"))

Next == Move /\ StepRules

Spec == Init /\ [][Next]_vars

FrontIsOpen == front = "lead" \/ Has(front)
\* One Chats tab, and one tab per chat.
NoTwice == Len(tabs) = Cardinality(Range(tabs))
\* A front tab that draws a conversation shows it in the workspace's pane.
DrawnIsInFront == Conv(front) # "none" => inFront = Conv(front)
\* Opening a chat always leaves the list for that chat.
PickLeavesList == ev = "pick" => front # "chats"
\* A peek lives only on the Chats tab.
PeekOnChats == peek # "none" => Has("chats")
\* A deleted thread is neither drawn nor peeked at.
NoDeletedDrawn == ev = "gone" => peek # "t" /\ front # "chat" /\ inFront # "t"
\* Picking a chat with no tab turns the Chats tab into it, where it stood.
PickReplacesChats == replaceOk
\* Command-click opens behind, just right of Chats; nothing in front moves.
PickTabBehind == behindOk
====
