---- MODULE ChatDetailsCard ----
\* One desktop window's chat details cards and its focus view. Each pane's
\* header button opens that pane's card; the window's store holds which card
\* is open and which focus view is open, and nothing else keeps either fact.
\* Workspace keys go through the window's handler: `before` runs for every
\* key and `own` commands run even while paused, so a view open needs
\* own = {}, paused and no `before`.
\* The focus view's own keys (sidebar, chat beside it, Escape) are bound on
\* the view's element, not in the workspace handler.
\* A third kind of view, "artifact", shows an artifact. It opens from the
\* artifact's chip in a pane's chat (or in the chat beside a view) rather
\* than from a card row, and it opens with its chat beside it; otherwise it
\* closes and leaves like the others. What it shows is ArtifactView.tla (it only reads); the
\* draft and its commits belong to the ArtifactDrafts owner
\* (ArtifactDraft.tla, ArtifactDraftSave.tla), so closing the view drops
\* nothing: closing is one of the owner's commit triggers.
\* An "image" view opens the same way from an image in a chat, with its chat
\* hidden; whose bytes it shows is ChatImageView.tla.
\* An artifact also opens from the Library, whose list can name a chat the
\* window's own chat list does not hold (LateChat): one it has not brought
\* yet, or one that was archived. The view closes when its chat leaves while
\* it is open, not because the chat is not there.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Panes, NoPane, LateChat
Kinds == {"decisions", "changes"}
Shown == {"opening", "open"}

VARIABLES alive, focus, card, views, sideChat, mode, hidden, chosen, ranInView, late, lost, stale
vars == <<alive, focus, card, views, sideChat, mode, hidden, chosen, ranInView, late, lost, stale>>
lateFlags == <<late, lost, stale>>
viewFlags == <<sideChat, mode, hidden, chosen>>

Sym == Permutations(Panes)

Init ==
  /\ alive = Panes /\ focus \in Panes
  /\ card = [p \in Panes |-> "closed"]
  /\ views = {} /\ sideChat = FALSE
  /\ mode = "overview" /\ hidden = FALSE /\ chosen = "unset"
  /\ ranInView = FALSE
  /\ late = "coming" /\ lost = FALSE /\ stale = FALSE

Paused == views # {}
Own == IF views = {} THEN {"toggleChatDetails"} ELSE {}

CloseOthers(p) ==
  [q \in Panes |-> IF q # p /\ card[q] \in Shown THEN "closing" ELSE card[q]]

OpenedView(kind) ==
  /\ sideChat' = (kind = "artifact") /\ mode' = "overview" /\ hidden' = FALSE /\ chosen' = "unset"

ResetView == OpenedView("none")

\* The header button, by pointer: the card animates in or out, and opening
\* one card sends any other open card out.
Click(p) ==
  /\ views = {} /\ p \in alive
  /\ card' = IF card[p] \in Shown
             THEN [card EXCEPT ![p] = "closing"]
             ELSE [CloseOthers(p) EXCEPT ![p] = "opening"]
  /\ focus' = p
  /\ UNCHANGED <<alive, views, viewFlags, ranInView>>

\* An animation ends.
Settle(p) ==
  /\ card[p] \in {"opening", "closing"}
  /\ card' = [card EXCEPT ![p] = IF card[p] = "opening" THEN "open" ELSE "closed"]
  /\ UNCHANGED <<alive, focus, views, viewFlags, ranInView>>

\* A press outside the card, or Escape while no view is open.
Dismiss(p) ==
  /\ views = {} /\ card[p] \in Shown
  /\ card' = [card EXCEPT ![p] = "closing"]
  /\ UNCHANGED <<alive, focus, views, viewFlags, ranInView>>

\* The card's own key: opens at once with no animation, closes as usual.
ToggleByKey(p) ==
  /\ p \in alive
  /\ card' = IF card[p] \in Shown
             THEN [card EXCEPT ![p] = "closing"]
             ELSE [CloseOthers(p) EXCEPT ![p] = "open"]

\* A shortcut leaves the open pane: the session's view goes with it.
Leave(p) ==
  /\ p \in alive
  /\ alive' = alive \ {p}
  /\ card' = [card EXCEPT ![p] = "closed"]
  /\ views' = {v \in views : v.session # p}
  /\ focus' = IF focus # p THEN focus
              ELSE IF alive' = {} THEN NoPane ELSE CHOOSE q \in alive' : TRUE
  /\ IF views' = {} THEN ResetView ELSE UNCHANGED viewFlags

\* A workspace key. The window's handler runs `before` for every key it
\* matches, then an `own` command whether or not the keys are paused, and
\* any other command only when they are not. It reads the open view from
\* the store when the key comes, not from the last render.
Before == IF views = {} THEN "dockPanel" ELSE "none"
Key(command) ==
  /\ focus # NoPane
  /\ LET own == command \in Own
         shared == command = "closePane" /\ command \notin Own /\ ~Paused
     IN /\ own \/ shared \/ Before # "none"
        /\ IF own
           THEN /\ ToggleByKey(focus)
                /\ UNCHANGED <<alive, focus, views, viewFlags>>
           ELSE IF shared
                THEN Leave(focus)
                ELSE UNCHANGED <<alive, focus, card, views, viewFlags>>
  /\ ranInView' = (ranInView \/ views # {})

FocusPane(p) ==
  /\ views = {} /\ p \in alive /\ focus' = p
  /\ UNCHANGED <<alive, card, views, viewFlags, ranInView>>

\* A row of the open card opens its view; the card closes at once.
OpenView(p, kind) ==
  /\ views = {} /\ card[p] = "open"
  /\ views' = {[kind |-> kind, session |-> p]}
  /\ card' = [q \in Panes |-> "closed"]
  /\ OpenedView(kind)
  /\ UNCHANGED <<alive, focus, ranInView>>

\* An artifact's chip or an image in a pane's chat opens its view; any card
\* closes at once.
OpenFromChat(p, kind) ==
  /\ views = {} /\ p \in alive
  /\ views' = {[kind |-> kind, session |-> p]}
  /\ card' = [q \in Panes |-> "closed"]
  /\ OpenedView(kind)
  /\ UNCHANGED <<alive, focus, ranInView>>

\* A decision, an artifact's chip or an image in the chat beside the view opens
\* that view in its place.
OpenFromSideChat(kind) ==
  /\ views # {} /\ sideChat
  /\ \E v \in views:
       /\ views' = {[kind |-> kind, session |-> v.session]}
  /\ OpenedView(kind)
  /\ UNCHANGED <<alive, focus, card, ranInView>>

\* The view's close button or Escape.
CloseView ==
  /\ views # {} /\ views' = {} /\ ResetView
  /\ UNCHANGED <<alive, focus, card, ranInView>>

\* The view's chat toggle, bound on the view.
ToggleSideChat ==
  /\ views # {} /\ sideChat' = ~sideChat
  /\ UNCHANGED <<alive, focus, card, views, mode, hidden, chosen, ranInView>>

\* Overview, Guide or Diff in the changes view. The sidebar exists only in
\* Diff. The first Diff of a view opens with it hidden; after that it keeps
\* what the person chose while the view stays open.
SetMode(m) ==
  /\ \E v \in views: v.kind = "changes"
  /\ m # mode /\ mode' = m
  /\ hidden' = IF m = "diff"
               THEN IF chosen = "unset" THEN TRUE ELSE chosen = "hidden"
               ELSE hidden
  /\ UNCHANGED <<alive, focus, card, views, sideChat, chosen, ranInView>>

ToggleSidebar ==
  /\ views # {} /\ mode = "diff"
  /\ hidden' = ~hidden
  /\ chosen' = IF hidden THEN "shown" ELSE "hidden"
  /\ UNCHANGED <<alive, focus, card, views, sideChat, mode, ranInView>>

\* The session ends elsewhere (deleted from another device).
SessionGone(p) ==
  /\ Leave(p) /\ UNCHANGED ranInView

\* An artifact opened from the Library, whether or not the window has its chat.
OpenFromLibrary ==
  /\ views = {}
  /\ views' = {[kind |-> "artifact", session |-> LateChat]}
  /\ card' = [q \in Panes |-> "closed"]
  /\ OpenedView("artifact")
  /\ UNCHANGED <<alive, focus, ranInView, lateFlags>>

\* After every step the store lets go of a view whose chat left in that step.
\* A chat that has yet to come has not left, and one that left before its
\* artifact was opened leaves no second time.
Keep(after) ==
  /\ late' = after
  /\ views' = IF after = "gone" /\ late # "gone"
              THEN {v \in views : v.session # LateChat}
              ELSE views
  /\ lost' = (lost \/ ((after # "gone" \/ late = "gone") /\ views' # views))
  /\ stale' = (stale \/ (after = "gone" /\ late # "gone"
                         /\ \E v \in views' : v.session = LateChat))
  /\ IF views' = {} THEN ResetView ELSE UNCHANGED viewFlags
  /\ UNCHANGED <<alive, focus, card, ranInView>>

\* Any other step of the store while the chat is not there.
LateAway == late # "listed" /\ Keep(late)
LateComes == late = "coming" /\ Keep("listed")
\* It can be deleted before the window ever lists it: the window is told of
\* the removal all the same.
LateGoes == late # "gone" /\ Keep("gone")

WindowStep ==
  \/ \E p \in Panes:
       \/ Click(p) \/ Settle(p) \/ Dismiss(p) \/ FocusPane(p) \/ SessionGone(p)
       \/ \E k \in Kinds: OpenView(p, k)
       \/ \E k \in {"artifact", "image"}: OpenFromChat(p, k)
  \/ \E c \in {"toggleChatDetails", "closePane"}: Key(c)
  \/ \E m \in {"overview", "guide", "diff"}: SetMode(m)
  \/ \E k \in {"decisions", "artifact", "image"}: OpenFromSideChat(k)
  \/ CloseView \/ ToggleSideChat \/ ToggleSidebar

Next ==
  \/ WindowStep /\ UNCHANGED lateFlags
  \/ OpenFromLibrary \/ LateAway \/ LateComes \/ LateGoes

\* At most one card is open or opening in the window.
OneCard == Cardinality({p \in Panes : card[p] \in Shown}) <= 1
\* At most one focus view in the window.
OneView == Cardinality(views) <= 1
\* No workspace shortcut runs while a view is open.
NoShortcutInView == ~ranInView
\* Every card is closed while a view is open.
CardClosedInView == views # {} => \A p \in Panes : card[p] = "closed"
\* A view always belongs to a session still in the window, or came from the
\* Library.
ViewHasSession == \A v \in views : v.session \in alive \cup {LateChat}
\* No view closes because the window does not hold its chat.
ViewOpensWithoutChat == ~lost
\* A view opened from the Library closes in the step its chat leaves.
ViewLeavesWithChat == ~stale
\* The first Diff of a view shows the sidebar hidden.
FirstDiffHidden == (views # {} /\ mode = "diff" /\ chosen = "unset") => hidden
\* After the person chooses, Diff keeps that choice while the view is open.
ChoiceKept ==
  (views # {} /\ mode = "diff" /\ chosen # "unset") => hidden = (chosen = "hidden")

Spec == Init /\ [][Next]_vars
====
