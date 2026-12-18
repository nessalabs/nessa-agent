---------------------------- MODULE ProjectTabPlaces ----------------------------
EXTENDS FiniteSets, Naturals

Projects == {"p1", "p2"}
Tabs == {"a", "b"}
Sessions == Tabs \cup {"x"}
Extra == {"x"}
Ending == {"a", "x"}
Lead == "lead"
None == "none"
NoKey == <<"none">>

StripKey(p, t) == <<"strip", p, t>>
ParkedKey(t) == <<"parked", t>>
Keys == {StripKey(p, t) : p \in Projects, t \in Tabs \cup {Lead}}
        \cup {ParkedKey(t) : t \in Tabs}
TabOf(k) == IF k[1] = "parked" THEN k[2] ELSE k[3]

VARIABLES strip, front, parked, pfront, shown, alive, live, panes, stash

places == <<strip, front, parked, pfront, shown>>
vars == <<strip, front, parked, pfront, shown, alive, live, panes, stash>>

ParkedIn(pk, p) == {e \in pk : e.p = p}

ShownKeyOf(fr, pk, pf, sh) ==
  IF \E e \in ParkedIn(pk, sh) : e.t = pf
  THEN ParkedKey(pf)
  ELSE StripKey(sh, fr[sh])

ShownKey == ShownKeyOf(front, parked, pfront, shown)

TypeOK ==
  /\ strip \in [Projects -> SUBSET Tabs]
  /\ front \in [Projects -> Tabs \cup {Lead}]
  /\ parked \subseteq [t : Tabs, p : Projects]
  /\ pfront \in Tabs \cup {None}
  /\ shown \in Projects
  /\ alive \subseteq Sessions
  /\ live \in Keys
  /\ panes \subseteq Extra
  /\ stash \in Keys \cup {NoKey}

Init ==
  /\ strip = [p \in Projects |-> IF p = "p1" THEN Tabs ELSE {}]
  /\ front = [p \in Projects |-> Lead]
  /\ parked = {}
  /\ pfront = None
  /\ shown = "p1"
  /\ alive = Sessions
  /\ live = StripKey("p1", Lead)
  /\ panes = {}
  /\ stash = NoKey

\* The root wrapper, after every places change: the layout on screen belongs to
\* the shown key. The same tab under a new key keeps its layout; any other key
\* stashes the old one and restores its own, without chats that ended. The one
\* extra chat is split into one layout at a time, so the stash is the key whose
\* stashed layout holds it.
Restore(k, stillAlive) == IF stash = k THEN Extra \cap stillAlive ELSE {}
Stash(k, held) ==
  IF held # {} THEN live ELSE IF stash = k THEN NoKey ELSE stash

Swap(fr, pk, pf, sh) ==
  LET k == ShownKeyOf(fr, pk, pf, sh) IN
  IF k = live THEN UNCHANGED <<live, panes, stash>>
  ELSE IF TabOf(k) = TabOf(live) /\ TabOf(k) # Lead
  THEN /\ live' = k
       /\ UNCHANGED <<panes, stash>>
  ELSE /\ live' = k
       /\ stash' = Stash(k, panes)
       /\ panes' = Restore(k, alive)

Select(p, t) ==
  /\ t \in strip[p] \cup {Lead}
  /\ shown' = p
  /\ front' = [front EXCEPT ![p] = t]
  /\ pfront' = None
  /\ UNCHANGED <<strip, parked, alive>>
  /\ Swap(front', parked, None, p)

\* A places action that keeps the parked front can still name another project,
\* such as parking a tab of that project.
MoveKeepingFront(p) ==
  /\ shown' = p
  /\ UNCHANGED <<strip, front, parked, pfront, alive>>
  /\ Swap(front, parked, pfront, p)

\* Closing or parking the front tab puts a neighbour, or the lead, in front.
Neighbour(t, next) ==
  /\ strip' = [strip EXCEPT ![shown] = @ \ {t}]
  /\ front' = [front EXCEPT ![shown] = IF @ = t THEN next ELSE @]

Park(t) ==
  /\ t \in strip[shown]
  /\ \E next \in (strip[shown] \ {t}) \cup {Lead} : Neighbour(t, next)
  /\ parked' = parked \cup {[t |-> t, p |-> shown]}
  /\ UNCHANGED <<pfront, shown, alive>>
  /\ Swap(front', parked', pfront, shown)

ShowParked(t) ==
  /\ \E e \in ParkedIn(parked, shown) : e.t = t
  /\ pfront' = t
  /\ UNCHANGED <<strip, front, parked, shown, alive>>
  /\ Swap(front, parked, t, shown)

HideParked ==
  /\ pfront # None
  /\ pfront' = None
  /\ UNCHANGED <<strip, front, parked, shown, alive>>
  /\ Swap(front, parked, None, shown)

\* A chat goes back to its own project.
Unpark(t) ==
  \E e \in parked :
    /\ e.t = t
    /\ strip' = [strip EXCEPT ![e.p] = @ \cup {t}]
    /\ front' = [front EXCEPT ![e.p] = t]
    /\ parked' = parked \ {e}
    /\ pfront' = None
    /\ shown' = e.p
    /\ UNCHANGED alive
    /\ Swap(front', parked', None, e.p)

CloseParked(t) ==
  \E e \in parked :
    /\ e.t = t
    /\ parked' = parked \ {e}
    /\ pfront' = IF pfront = t THEN None ELSE pfront
    /\ UNCHANGED <<strip, front, shown, alive>>
    /\ Swap(front, parked', pfront', shown)

CloseTab(t) ==
  /\ t \in strip[shown]
  /\ \E next \in (strip[shown] \ {t}) \cup {Lead} : Neighbour(t, next)
  /\ UNCHANGED <<parked, pfront, shown, alive>>
  /\ Swap(front', parked, pfront, shown)

Split(s) ==
  /\ s \in (alive \cap Extra) \ panes
  /\ stash = NoKey
  /\ panes' = panes \cup {s}
  /\ UNCHANGED <<strip, front, parked, pfront, shown, alive, live, stash>>

Gone(s) ==
  /\ s \in alive
  /\ alive' = alive \ {s}
  /\ strip' = [p \in Projects |-> strip[p] \ {s}]
  /\ front' = [p \in Projects |-> IF front[p] = s THEN Lead ELSE front[p]]
  /\ parked' = {e \in parked : e.t # s}
  /\ pfront' = IF pfront = s THEN None ELSE pfront
  /\ UNCHANGED shown
  /\ LET k == ShownKeyOf(front', parked', pfront', shown) IN
     IF k = live THEN /\ panes' = panes \ {s}
                      /\ UNCHANGED <<live, stash>>
     ELSE /\ live' = k
          /\ stash' = Stash(k, panes \ {s})
          /\ panes' = Restore(k, alive')

Next ==
  \/ \E p \in Projects, t \in Tabs \cup {Lead} : Select(p, t)
  \/ \E p \in Projects : MoveKeepingFront(p)
  \/ \E t \in Tabs : Park(t) \/ ShowParked(t) \/ Unpark(t) \/ CloseParked(t) \/ CloseTab(t)
  \/ HideParked
  \/ \E s \in Sessions : Split(s)
  \/ \E s \in Ending : Gone(s)

Spec == Init /\ [][Next]_vars

\* A tab is in at most one place: one project's strip, or parked once.
OneHome ==
  \A t \in Tabs :
    Cardinality({p \in Projects : t \in strip[p]})
      + Cardinality({e \in parked : e.t = t}) <= 1

FrontExists == \A p \in Projects : front[p] = Lead \/ front[p] \in strip[p]

\* A parked tab is shown only in the project it was parked from.
ShownScoped ==
  ShownKey[1] = "parked" => \E e \in parked : e.t = ShownKey[2] /\ e.p = shown

LiveIsShown == live = ShownKey

ViewAlive == panes \subseteq alive

ParkingAlive ==
  /\ \A e \in parked : e.t \in alive
  /\ \A p \in Projects : strip[p] \subseteq alive
=============================================================================
