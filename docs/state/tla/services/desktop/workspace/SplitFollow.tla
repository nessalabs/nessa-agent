---- MODULE SplitFollow ----
\* A project page in the tabs view beside a split. The page's front tab draws
\* one conversation; the workspace may show a second pane beside it and move
\* focus between the two. The tabs follow the workspace only when the drawn
\* conversation is no longer in any pane: opening a chat beside, or focusing
\* the pane beside, leaves the tab strip and the sidebar where they are.
\*
\* Project p has two chats with tabs, d and e; x is a chat of another
\* project q. f is the focused pane's chat, b the chat in the pane beside it,
\* or "none" when there is one pane.
EXTENDS Naturals

Convs == {"d", "e", "x"}
Proj(c) == IF c = "x" THEN "q" ELSE "p"

VARIABLES shown, front, f, b, ev, stillOk
vars == <<shown, front, f, b, ev, stillOk>>

Drawn(sh, fr) == IF sh = "p" THEN fr ELSE "x"
Visible(ff, bb) == {ff, bb} \ {"none"}

TypeOK ==
  /\ shown \in {"p", "q"}
  /\ front \in {"d", "e"}
  /\ f \in Convs
  /\ b \in Convs \cup {"none"}
  /\ b # f
  /\ ev \in {"tab", "ws"}
  /\ stillOk \in BOOLEAN

Init ==
  /\ shown = "p" /\ front = "d" /\ f = "d" /\ b = "none"
  /\ ev = "tab" /\ stillOk = TRUE

\* The workspace opens c: a pane that already shows it takes the focus,
\* otherwise the focused pane shows it.
OpenF(c) == c
OpenB(c) == IF b = c THEN f ELSE b

\* After the workspace moved by itself, the tabs keep still while the drawn
\* chat is still in a pane; otherwise they follow the focused chat.
Sync(ff, bb) ==
  IF Drawn(shown, front) \in Visible(ff, bb)
    THEN UNCHANGED <<shown, front>>
    ELSE /\ shown' = Proj(ff)
         /\ front' = IF Proj(ff) = "p" THEN ff ELSE front

WsStep(ff, bb) ==
  /\ f' = ff /\ b' = bb /\ ev' = "ws"
  /\ Sync(ff, bb)

\* A tab of p chosen, or p clicked in the sidebar: its chat is opened.
Select(c) ==
  /\ c \in {"d", "e"}
  /\ shown' = "p" /\ front' = c
  /\ f' = OpenF(c) /\ b' = OpenB(c) /\ ev' = "tab"

\* The other project clicked in the sidebar.
ShowQ ==
  /\ shown' = "q" /\ UNCHANGED front
  /\ f' = OpenF("x") /\ b' = OpenB("x") /\ ev' = "tab"

\* Something outside the tabs opens c in the focused pane (the switcher, a card).
Opened(c) == WsStep(OpenF(c), OpenB(c))

\* c opened in a new pane beside the focused one, which takes the focus.
Beside(c) == c \notin Visible(f, b) /\ WsStep(c, f)

\* The pane beside is focused.
FocusOther == b # "none" /\ WsStep(b, f)

\* The focused pane closes; the one beside takes the focus.
CloseFocused == b # "none" /\ WsStep(b, "none")

\* The pane beside closes.
CloseOther == b # "none" /\ WsStep(f, "none")

Move ==
  \/ \E c \in {"d", "e"} : Select(c)
  \/ ShowQ \/ FocusOther \/ CloseFocused \/ CloseOther
  \/ \E c \in Convs : Opened(c) \/ Beside(c)

StepRules ==
  stillOk' =
    ((ev' = "ws" /\ Drawn(shown, front) \in Visible(f', b'))
       => shown' = shown /\ front' = front)

Next == Move /\ StepRules
Spec == Init /\ [][Next]_vars

\* What the front tab draws is always in one of the panes.
DrawnVisible == Drawn(shown, front) \in Visible(f, b)
\* Choosing a tab puts its chat in the focused pane.
TabFocuses == ev = "tab" => f = Drawn(shown, front)
\* A workspace move that keeps the drawn chat in a pane moves no tab.
StillBeside == stillOk
====
