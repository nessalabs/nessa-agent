---- MODULE ProjectTabs ----
\* The project pages of the Tasks layout. A project opens on its lead (the
\* project coordinator's chat) and keeps a row of tabs: Tasks, a task, a chat,
\* a browser. One owner keeps every project's tabs, keyed by project: the
\* project-tabs slice of the desktop store. The workspace's focused pane keeps
\* which conversation is drawn, and the root reducer keeps the two in step
\* inside one reduction: a tab that shows a conversation opens it in the
\* workspace, and a conversation the workspace brings forward is followed into
\* the tabs.
\*
\* The four step rules (ClickKeeps, TaskTabBehind, CloseToNeighbour,
\* OtherProjectKept) are recorded by every step in a flag of their own, so the
\* checker reads them as invariants of the state the step left.
\*
\* p1 is modelled in full: Tasks (with a page held inside it), one task tab,
\* one chat tab for thread t. A browser tab draws no conversation, so it moves
\* like a task tab. p2 stands for every other project, open on its lead.
\* c1 and c2 are the projects' leads, t a thread in p1. `ev` names the latest
\* event so the rules can say what each must leave.
EXTENDS Naturals, Sequences, FiniteSets

Kinds == {"tasks", "task", "chat"}
Places == {"all", "p1", "p2"}
Convs == {"c1", "t", "c2"}

VARIABLES shown, tabs, front, page, inFront, ev,
  clickOk, behindOk, neighbourOk, keptOk
vars == <<shown, tabs, front, page, inFront, ev, clickOk, behindOk, neighbourOk, keptOk>>

Range(s) == {s[i] : i \in DOMAIN s}
Has(k) == k \in Range(tabs)
Index(s, k) == CHOOSE i \in DOMAIN s : s[i] = k
Remove(s, k) == SelectSeq(s, LAMBDA x : x # k)
Ensure(s, k) == IF k \in Range(s) THEN s ELSE Append(s, k)

\* The tab that takes the front when the front tab closes: the one to its
\* right, else the one to its left, else the lead.
Neighbour(s, k) ==
  IF k \notin Range(s) THEN "lead" ELSE
  LET i == Index(s, k) IN
  IF i < Len(s) THEN s[i + 1] ELSE IF i > 1 THEN s[i - 1] ELSE "lead"

\* The conversation a p1 tab shows, or "none" for Tasks and a task.
Conv(k) == IF k = "lead" THEN "c1" ELSE IF k = "chat" THEN "t" ELSE "none"

\* Whether a conversation is drawn: the shown project's front tab is one.
ConvShown(sh, fr) == (sh = "p1" /\ Conv(fr) # "none") \/ sh = "p2"

\* The workspace's pane after the tabs moved: a tab that shows a
\* conversation opens it; otherwise the pane is left as it is.
Pane(sh, fr, pane) ==
  IF sh = "p1" /\ Conv(fr) # "none" THEN Conv(fr)
  ELSE IF sh = "p2" THEN "c2"
  ELSE pane

\* Following a conversation the workspace brought forward: a lead opens its
\* project on the lead, a thread opens (or finds) its chat tab.
Follow(s) ==
  /\ inFront' = s
  /\ CASE s = "c1" -> shown' = "p1" /\ front' = "lead" /\ tabs' = tabs
       [] s = "t" -> shown' = "p1" /\ tabs' = Ensure(tabs, "chat") /\ front' = "chat"
       [] s = "c2" -> shown' = "p2" /\ tabs' = tabs /\ front' = front

TypeOK ==
  /\ shown \in Places
  /\ Range(tabs) \subseteq Kinds
  /\ front \in {"lead"} \cup Kinds
  /\ page \in {"none", "i"}
  /\ inFront \in Convs
  /\ ev \in {"click", "dbl", "close", "gone", "back", "taskTab", "other"}
  /\ {clickOk, behindOk, neighbourOk, keptOk} \subseteq BOOLEAN

Init ==
  /\ shown = "all" /\ tabs = <<>> /\ front = "lead" /\ page = "none"
  /\ inFront = "c2" /\ ev = "other"
  /\ clickOk = TRUE /\ behindOk = TRUE /\ neighbourOk = TRUE /\ keptOk = TRUE

\* The sidebar's Tasks row: every project's tasks. Tabs are kept.
ShowAll ==
  /\ shown' = "all" /\ ev' = "other"
  /\ UNCHANGED <<tabs, front, page, inFront>>

\* A single click on a project brings back the tab that was last in front.
Click(p) ==
  /\ shown' = p /\ ev' = "click"
  /\ inFront' = Pane(p, front, inFront)
  /\ UNCHANGED <<tabs, front, page>>

\* A double click always opens the lead, however many tabs are open.
DoubleClick(p) ==
  /\ shown' = p /\ ev' = "dbl"
  /\ front' = IF p = "p1" THEN "lead" ELSE front
  /\ inFront' = IF p = "p1" THEN "c1" ELSE "c2"
  /\ UNCHANGED <<tabs, page>>

\* Choosing a tab of the shown project.
Select(k) ==
  /\ shown = "p1" /\ (k = "lead" \/ Has(k))
  /\ front' = k /\ ev' = "other"
  /\ inFront' = Pane("p1", k, inFront)
  /\ UNCHANGED <<shown, tabs, page>>

\* The + menu's Tasks: the one Tasks tab, opened or brought forward.
AddTasks ==
  /\ shown = "p1"
  /\ tabs' = Ensure(tabs, "tasks") /\ front' = "tasks" /\ ev' = "other"
  /\ UNCHANGED <<shown, page, inFront>>

\* A plain click on a task anywhere in the project opens it inside Tasks.
OpenTask ==
  /\ shown = "p1"
  /\ tabs' = Ensure(tabs, "tasks") /\ front' = "tasks" /\ page' = "i" /\ ev' = "other"
  /\ UNCHANGED <<shown, inFront>>

\* Command-click on a task opens it in its own tab, behind the one in front.
TaskTab ==
  /\ shown = "p1"
  /\ tabs' = Ensure(tabs, "task") /\ ev' = "taskTab"
  /\ UNCHANGED <<shown, front, page, inFront>>

\* Back inside Tasks returns to the list.
BackInTasks ==
  /\ shown = "p1" /\ front = "tasks" /\ page = "i"
  /\ page' = "none" /\ ev' = "back"
  /\ UNCHANGED <<shown, tabs, front, inFront>>

\* Back in a task tab goes to the Tasks list, opening it if it was closed.
BackInTask ==
  /\ shown = "p1" /\ front = "task"
  /\ tabs' = Ensure(tabs, "tasks") /\ front' = "tasks" /\ page' = "none" /\ ev' = "back"
  /\ UNCHANGED <<shown, inFront>>

\* Closing a tab. The lead has no close button. Closing the front tab hands
\* the front to its neighbour, and a conversation there is opened.
Close(k) ==
  /\ shown = "p1" /\ Has(k)
  /\ LET fr == IF front = k THEN Neighbour(tabs, k) ELSE front IN
       /\ tabs' = Remove(tabs, k)
       /\ front' = fr
       /\ page' = IF k = "tasks" THEN "none" ELSE page
       /\ inFront' = Pane("p1", fr, inFront)
  /\ ev' = "close"
  /\ UNCHANGED shown

\* Anything that opens a conversation in the workspace (Open thread on a
\* task, a card in a chat, the switcher, an agent) is followed into the tabs.
Opened(s) ==
  /\ Follow(s) /\ ev' = "other"
  /\ UNCHANGED page

\* The workspace moves its pane by itself (a pane closed, a split pane
\* focused). Drawn, the conversation it shows is followed; hidden behind
\* Tasks, a task or a browser, the tabs are left alone.
Moved(s) ==
  /\ s # inFront /\ ev' = "other"
  /\ IF ConvShown(shown, front)
       THEN Follow(s)
       ELSE /\ inFront' = s /\ UNCHANGED <<shown, tabs, front>>
  /\ UNCHANGED page

\* Thread t is deleted: its chat tab goes, as if closed, and the workspace
\* shows another conversation, s, unless the tabs now draw one.
Deleted(s) ==
  /\ Has("chat") /\ s \in {"c1", "c2"}
  /\ LET fr == IF front = "chat" THEN Neighbour(tabs, "chat") ELSE front IN
       /\ tabs' = Remove(tabs, "chat")
       /\ front' = fr
       /\ inFront' = IF inFront = "t" THEN Pane(shown, fr, s) ELSE Pane(shown, fr, inFront)
  /\ ev' = "gone"
  /\ UNCHANGED <<shown, page>>

\* Something that is not a conversation comes forward (a terminal, a widget):
\* the plain panes show it, and every project keeps its tabs. For the tabs the
\* plain panes are a place outside every project, like every-project Tasks,
\* so "all" stands for both.
Elsewhere ==
  /\ shown' = "all" /\ ev' = "other"
  /\ UNCHANGED <<tabs, front, page, inFront>>

\* Another project goes away while it shows: every project's tasks show.
OtherGone ==
  /\ shown = "p2" /\ shown' = "all" /\ ev' = "other"
  /\ UNCHANGED <<tabs, front, page, inFront>>

Move ==
  \/ ShowAll \/ Elsewhere \/ OtherGone
  \/ \E p \in {"p1", "p2"} : Click(p) \/ DoubleClick(p)
  \/ \E k \in {"lead"} \cup Kinds : Select(k)
  \/ AddTasks \/ OpenTask \/ TaskTab \/ BackInTasks \/ BackInTask
  \/ \E k \in Kinds : Close(k)
  \/ \E s \in Convs : Opened(s) \/ Moved(s) \/ Deleted(s)

\* What each step must leave, read off the step itself.
StepRules ==
  /\ clickOk' = (ev' = "click" => front' = front /\ tabs' = tabs /\ page' = page)
  /\ behindOk' = (ev' = "taskTab" => front' = front /\ shown' = shown /\ inFront' = inFront)
  /\ neighbourOk' =
       ((ev' \in {"close", "gone"} /\ Has(front) /\ ~(front \in Range(tabs')))
          => front' = Neighbour(tabs, front))
  /\ keptOk' =
       ((shown # "p1" /\ shown' # "p1" /\ ev' # "gone")
          => tabs' = tabs /\ front' = front /\ page' = page)

Next == Move /\ StepRules

Spec == Init /\ [][Next]_vars

\* The front tab is always one that is open; the lead is always there.
FrontIsOpen == front = "lead" \/ Has(front)
\* No tab is open twice: one Tasks tab, one tab per task, one per chat.
NoTwice == Len(tabs) = Cardinality(Range(tabs))
\* What is drawn agrees with the workspace: a project page whose front tab is
\* a conversation shows that conversation in the workspace's pane.
DrawnIsInFront ==
  /\ (shown = "p1" /\ Conv(front) # "none") => inFront = Conv(front)
  /\ shown = "p2" => inFront = "c2"
\* A deleted thread is never drawn.
NoDeletedDrawn == ev = "gone" => ~(shown = "p1" /\ front = "chat")
\* A task page is held only inside an open Tasks tab.
PageInTasks == page = "i" => Has("tasks")
\* A double click lands on the lead with its chat in front.
DoubleClickLead == (ev = "dbl" /\ shown = "p1") => front = "lead" /\ inFront = "c1"
\* Back never leaves a page held: it shows the list.
BackShowsList == ev = "back" => front = "tasks" /\ page = "none"

\* A single click on a project keeps the tab that was in front there.
ClickKeeps == clickOk
\* Command-click opens a tab behind: nothing in front moves.
TaskTabBehind == behindOk
\* Closing the front tab hands the front to its right neighbour, else its
\* left, else the lead.
CloseToNeighbour == neighbourOk
\* Moving between other places keeps p1's own tabs.
OtherProjectKept == keptOk
====
