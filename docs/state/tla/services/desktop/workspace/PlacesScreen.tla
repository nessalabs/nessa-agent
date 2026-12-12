---- MODULE PlacesScreen ----
\* Places is a screen of its own. nessa's mark at the sidebar's foot turns
\* the window from Tasks (the chats) to Places: the sidebar lists the places
\* and the chosen place's page stands over everything beside the sidebar.
\* Shared with you is a page like a place's.
\*
\* The sidebar view reducer (`workspace/model/sidebar-view.ts`) is the one
\* owner of which screen shows. Two kinds of input reach the window while a
\* page shows:
\*
\* - Work brought in front: a chat opened or focused by a key, a notice, an
\*   agent or the switcher; the Agents overview; a new channel; any window
\*   key that acts on the chats. These turn the window back to Tasks, so
\*   nothing opens out of sight under the page.
\* - The window's columns: the sidebar shown, hidden, dragged or folded by
\*   the window's width; the session list or the right panel changed by an
\*   agent or a fold. The page is not made of those columns, so it stays.
\*
\* On a page the titlebar offers no right panel or session list controls,
\* and their keys are declined. A maximized right panel neither covers the
\* page nor makes its sidebar unreachable; it is still maximized when Tasks
\* comes back.
EXTENDS Naturals

MaxFront == 1

VARIABLES view, sidebar, list, panel, maxed, front, entryFront, step, was
vars == <<view, sidebar, list, panel, maxed, front, entryFront, step, was>>

Views == {"tasks", "places", "shared"}

\* The steps that change only the window's columns, or only ask.
ColumnSteps ==
  {"sidebarToggle", "listByAgent", "panelByAgent", "panelKey", "listKey", "ask"}

TypeOK ==
  /\ view \in Views /\ was \in Views
  /\ sidebar \in BOOLEAN /\ list \in BOOLEAN
  /\ panel \in BOOLEAN /\ maxed \in BOOLEAN
  /\ front \in 0..MaxFront /\ entryFront \in 0..MaxFront
  /\ step \in ColumnSteps \cup {"init", "flip", "pick", "shared", "front", "workKey",
                                 "panelButton", "maxButton", "listButton"}

\* What the window draws from the state.
OnPage == view # "tasks"
\* The titlebar's right panel, maximize and session list buttons.
ColumnControls == ~OnPage
\* The maximized panel makes the sidebar and the pages inert only on Tasks.
SidebarInert == maxed /\ ~OnPage
\* The right panel is drawn only on Tasks.
PanelDrawn == panel /\ ~OnPage

Init ==
  /\ view = "tasks" /\ was = "tasks"
  /\ sidebar = TRUE /\ list = TRUE /\ panel = FALSE /\ maxed = FALSE
  /\ front = 0 /\ entryFront = 0
  /\ step = "init"

Go(s, v, e) == step' = s /\ was' = view /\ view' = v /\ entryFront' = e

\* nessa's mark: Tasks or a shared page to Places, Places to Tasks.
Flip ==
  /\ Go("flip", IF view = "places" THEN "tasks" ELSE "places", front)
  /\ UNCHANGED <<sidebar, list, panel, maxed, front>>

\* A row in Places, or a place opened by an agent.
Pick ==
  /\ Go("pick", "places", front)
  /\ UNCHANGED <<sidebar, list, panel, maxed, front>>

\* Shared with you's row.
ShowShared ==
  /\ Go("shared", "shared", front)
  /\ UNCHANGED <<sidebar, list, panel, maxed, front>>

\* Something else brought in front by a notice, an agent, the switcher's
\* pick, the overview or a new channel.
BringInFront ==
  /\ front < MaxFront
  /\ front' = front + 1
  /\ Go("front", "tasks", entryFront)
  /\ UNCHANGED <<sidebar, list, panel, maxed>>

\* A window key that acts on the chats: a new chat, a pane closed or
\* focused, a split. It may bring nothing new (the chat in front asked for
\* again); it still turns back to Tasks, where it acted.
WorkKey ==
  /\ front' \in {front, IF front < MaxFront THEN front + 1 ELSE front}
  /\ Go("workKey", "tasks", entryFront)
  /\ UNCHANGED <<sidebar, list, panel, maxed>>

\* The sidebar shown or hidden by its button or key, dragged narrow until
\* it folds, or folded by the window's width.
SidebarToggle ==
  /\ sidebar' = ~sidebar
  /\ Go("sidebarToggle", view, entryFront)
  /\ UNCHANGED <<list, panel, maxed, front>>

\* An agent or the window's width changes the session list or the panel.
ListByAgent ==
  /\ list' = ~list
  /\ Go("listByAgent", view, entryFront)
  /\ UNCHANGED <<sidebar, panel, maxed, front>>

PanelByAgent ==
  /\ panel' = ~panel
  /\ maxed' = (maxed /\ panel')
  /\ Go("panelByAgent", view, entryFront)
  /\ UNCHANGED <<sidebar, list, front>>

\* The titlebar's buttons, only where they are drawn.
PanelButton ==
  /\ ColumnControls
  /\ panel' = ~panel
  /\ maxed' = (maxed /\ panel')
  /\ Go("panelButton", view, entryFront)
  /\ UNCHANGED <<sidebar, list, front>>

MaxButton ==
  /\ ColumnControls /\ panel
  /\ maxed' = ~maxed
  /\ Go("maxButton", view, entryFront)
  /\ UNCHANGED <<sidebar, list, panel, front>>

ListButton ==
  /\ ColumnControls
  /\ list' = ~list
  /\ Go("listButton", view, entryFront)
  /\ UNCHANGED <<sidebar, panel, maxed, front>>

\* The panel and list keys act on Tasks and are declined on a page.
PanelKey ==
  /\ IF OnPage THEN UNCHANGED <<panel, maxed>>
     ELSE /\ panel' = ~panel /\ maxed' = (maxed /\ panel')
  /\ Go("panelKey", view, entryFront)
  /\ UNCHANGED <<sidebar, list, front>>

ListKey ==
  /\ IF OnPage THEN UNCHANGED list ELSE list' = ~list
  /\ Go("listKey", view, entryFront)
  /\ UNCHANGED <<sidebar, panel, maxed, front>>

\* The switcher's key only asks; its pick is BringInFront.
Ask ==
  /\ Go("ask", view, entryFront)
  /\ UNCHANGED <<sidebar, list, panel, maxed, front>>

Next ==
  \/ Flip \/ Pick \/ ShowShared \/ BringInFront \/ WorkKey
  \/ SidebarToggle \/ ListByAgent \/ PanelByAgent
  \/ PanelButton \/ MaxButton \/ ListButton \/ PanelKey \/ ListKey \/ Ask

Spec == Init /\ [][Next]_vars

\* Nothing is brought in front out of sight under a page.
NothingHiddenUnderPage == OnPage => front = entryFront
\* A change to the window's columns, or a key that only asks, never changes
\* the screen.
ColumnsKeepScreen == step \in ColumnSteps => view = was
\* A page offers no right panel or session list controls.
NoColumnControlsOnPage == OnPage => ~ColumnControls
\* On a page the sidebar can be reached and the right panel is not drawn,
\* even when it was left maximized.
PageOwnsTheWindow == OnPage => ~SidebarInert /\ ~PanelDrawn
====
