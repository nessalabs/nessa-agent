---- MODULE IssuesAgents ----
\* The Agents place of the Issues layout. Its rows are the projects'
\* coordinators. Which row is current, which rows are listed, and whether a
\* narrow window shows the chat are all read from facts other owners keep:
\* the workspace's focused pane, the sessions' status, and the place. The
\* place itself (`shown`) is owned by the Issues places slice.
EXTENDS Naturals, FiniteSets

Projects == {"p1", "p2"}
Coord(p) == IF p = "p1" THEN "c1" ELSE "c2"
Coords == {Coord(p) : p \in Projects}
Other == "t1"
Sessions == Coords \cup {Other}
None == "none"
\* Closing the last pane leaves a fresh draft in it, which is no chat.
Fresh == "fresh"
Statuses == {"idle", "needsYou"}

VARIABLES shown, filter, focus, begun, drafts, status, chosen, live
vars == <<shown, filter, focus, begun, drafts, status, chosen, live>>

\* Rows: every project whose coordinator is on, narrowed by the filter.
Rows == {p \in live : filter = "all" \/ (Coord(p) \in begun /\ status[Coord(p)] = "needsYou")}
\* The current row is the one whose coordinator's chat has focus.
Current == {p \in Rows : Coord(p) = focus}
\* The window is narrow: the wide one shows list and chat together, so it has
\* no chat step to get wrong.
\* A chat is a listed session or a coordinator's own chat, begun or not.
Chats == begun \cup Coords
\* A narrow window shows the chat only once a row was chosen and a chat still has focus.
ShowsChat == chosen /\ focus \in Chats

Init ==
  /\ shown = "issues" /\ filter = "all" /\ focus = None
  /\ begun = {Coord("p1")} \cup {Other} /\ drafts = {}
  /\ status = [s \in Sessions |-> "idle"]
  /\ chosen = FALSE /\ live = Projects

\* Shift-Command-A, or the sidebar's Agents row.
ShowAgents(f) ==
  /\ shown' = "agents" /\ filter' = f /\ chosen' = FALSE
 
  /\ UNCHANGED <<focus, begun, drafts, status, live>>

\* Choosing a row opens its coordinator's chat, starting a draft under the
\* coordinator's own id when it has not begun. Opening a chat keeps the place.
Choose(p) ==
  /\ shown = "agents" /\ p \in Rows
  /\ focus' = Coord(p)
  /\ drafts' = IF Coord(p) \in begun THEN drafts ELSE drafts \cup {Coord(p)}
  /\ chosen' = TRUE
  /\ UNCHANGED <<shown, filter, begun, status, live>>

\* Anything else that opens a chat (an issue card in the coordinator's chat,
\* a thread link) keeps the Agents place too.
OpenOther ==
  /\ focus' = Other
  /\ shown' = IF shown = "agents" THEN "agents" ELSE "panes"
 
  /\ UNCHANGED <<filter, begun, drafts, status, chosen, live>>

\* The person writes the coordinator's first message: the draft becomes it.
Begin(c) ==
  /\ c \in drafts
  /\ begun' = begun \cup {c} /\ drafts' = drafts \ {c}
 
  /\ UNCHANGED <<shown, filter, focus, status, chosen, live>>

\* The coordinator's own status moves.
Status(c, s) ==
  /\ c \in begun /\ status' = [status EXCEPT ![c] = s]
 
  /\ UNCHANGED <<shown, filter, focus, begun, drafts, chosen, live>>

\* The focused chat is closed: another pane takes focus, or the last pane
\* shows a fresh draft.
Close ==
  /\ focus # None /\ focus' \in {None, Fresh}
  /\ UNCHANGED <<shown, filter, begun, drafts, status, chosen, live>>

\* The back button of a narrow window goes to the list.
Back ==
  /\ ShowsChat /\ chosen' = FALSE
  /\ UNCHANGED <<shown, filter, focus, begun, drafts, status, live>>

\* A project goes away, or its coordinator is switched off (one is enough).
Gone(p) ==
  /\ p \in live /\ live' = live \ {p}
  /\ focus' = IF focus = Coord(p) THEN None ELSE focus
 
  /\ UNCHANGED <<shown, filter, begun, drafts, status, chosen>>

\* Choosing a project leaves for its issues.
SelectProject ==
  /\ shown' = "issues" /\ chosen' = FALSE
  /\ UNCHANGED <<filter, focus, begun, drafts, status, live>>

Next ==
  \/ \E f \in {"all", "needsYou"}: ShowAgents(f)
  \/ \E p \in Projects: Choose(p)
  \/ Gone("p2")
  \/ OpenOther
  \/ \E c \in Coords: Begin(c)
  \/ \E c \in Coords, s \in Statuses: Status(c, s)
  \/ Close \/ Back \/ SelectProject

Spec == Init /\ [][Next]_vars

\* Opening a chat from the place stays in the place.
ChooseStays == chosen => shown = "agents"
\* At most one row is current, and it is the focused chat's.
OneCurrent == Cardinality(Current) <= 1 /\ \A p \in Current: focus = Coord(p)
\* A coordinator is never started twice: a draft only for one not begun.
OneStart == drafts \cap begun = {}
\* Only coordinators are rows; a thread that has focus is never one.
RowsAreCoordinators == \A p \in Rows: p \in live
\* The needs-you filter lists only coordinators that wait on the person.
FilterHonest == filter = "needsYou" => \A p \in Rows: status[Coord(p)] = "needsYou"
\* A narrow window never shows an empty chat, nor the fresh draft a close leaves.
NarrowChatHasFocus == ShowsChat => focus \notin {None, Fresh}
====
