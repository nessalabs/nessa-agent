---- MODULE AgentReadinessCache ----
EXTENDS Naturals

CONSTANTS MaxChanges, MaxRefreshes, MaxRoutes

NoProbe == [on |-> FALSE, read |-> FALSE, saw |-> 0]

VARIABLES machine, cached, probe, owed, refreshAt, ownerAt, route, routeStarts, refreshes, routes

vars == <<machine, cached, probe, owed, refreshAt, ownerAt, route, routeStarts, refreshes, routes>>

Probe == [on : BOOLEAN, read : BOOLEAN, saw : 0..MaxChanges]
Cached == [has : BOOLEAN, saw : 0..MaxChanges]
Route == [state : {"idle", "waiting", "answered", "declined"},
          want : 0..MaxChanges, ans : 0..MaxChanges]

TypeOK ==
    /\ machine \in 0..MaxChanges
    /\ cached \in Cached
    /\ probe \in Probe
    /\ owed \in BOOLEAN
    /\ refreshAt \in 0..MaxChanges
    /\ ownerAt \in 0..MaxChanges
    /\ route \in Route
    /\ routeStarts \in Nat
    /\ refreshes \in 0..MaxRefreshes
    /\ routes \in 0..MaxRoutes

Started == [on |-> TRUE, read |-> FALSE, saw |-> 0]

Init ==
    /\ machine = 0
    /\ cached = [has |-> FALSE, saw |-> 0]
    /\ probe = Started
    /\ owed = FALSE
    /\ refreshAt = 0
    /\ ownerAt = 0
    /\ route = [state |-> "idle", want |-> 0, ans |-> 0]
    /\ routeStarts = 0
    /\ refreshes = 0
    /\ routes = 0

Change ==
    /\ machine < MaxChanges
    /\ machine' = machine + 1
    /\ UNCHANGED <<cached, probe, owed, refreshAt, ownerAt, route, routeStarts, refreshes, routes>>

StartOrOwe ==
    IF probe.on
      THEN /\ owed' = TRUE
           /\ UNCHANGED probe
      ELSE /\ probe' = Started
           /\ UNCHANGED owed

OwnerChange ==
    /\ machine < MaxChanges
    /\ machine' = machine + 1
    /\ ownerAt' = machine + 1
    /\ StartOrOwe
    /\ UNCHANGED <<cached, refreshAt, route, routeStarts, refreshes, routes>>

Refresh ==
    /\ refreshes < MaxRefreshes
    /\ refreshes' = refreshes + 1
    /\ refreshAt' = machine
    /\ IF probe.on
         THEN /\ owed' = TRUE
              /\ UNCHANGED probe
         ELSE /\ probe' = Started
              /\ UNCHANGED owed
    /\ UNCHANGED <<machine, cached, ownerAt, route, routeStarts, routes>>

Read ==
    /\ probe.on /\ ~probe.read
    /\ probe' = [on |-> TRUE, read |-> TRUE, saw |-> machine]
    /\ UNCHANGED <<machine, cached, owed, refreshAt, ownerAt, route, routeStarts, refreshes, routes>>

Finish ==
    /\ probe.on /\ probe.read
    /\ cached' = [has |-> TRUE, saw |-> probe.saw]
    /\ IF owed
         THEN /\ probe' = Started
              /\ owed' = FALSE
         ELSE /\ probe' = NoProbe
              /\ UNCHANGED owed
    /\ UNCHANGED <<machine, refreshAt, ownerAt, route, routeStarts, refreshes, routes>>

FinishLost ==
    /\ probe.on
    /\ cached' = [has |-> FALSE, saw |-> 0]
    /\ IF owed
         THEN /\ probe' = Started
              /\ owed' = FALSE
         ELSE /\ probe' = NoProbe
              /\ UNCHANGED owed
    /\ UNCHANGED <<machine, refreshAt, ownerAt, route, routeStarts, refreshes, routes>>

RouteAsk ==
    /\ route.state = "idle"
    /\ routes < MaxRoutes
    /\ routes' = routes + 1
    /\ route' = [state |-> "waiting", want |-> refreshAt, ans |-> 0]
    /\ UNCHANGED <<machine, cached, probe, owed, refreshAt, ownerAt, routeStarts, refreshes>>

Settled == ~probe.on /\ ~owed

RouteAnswer ==
    /\ route.state = "waiting"
    /\ Settled
    /\ route' = IF cached.has
                  THEN [route EXCEPT !.state = "answered", !.ans = cached.saw]
                  ELSE [route EXCEPT !.state = "declined"]
    /\ UNCHANGED <<machine, cached, probe, owed, refreshAt, ownerAt, routeStarts, refreshes, routes>>

RouteDeadline ==
    /\ route.state = "waiting"
    /\ route' = [route EXCEPT !.state = "declined"]
    /\ UNCHANGED <<machine, cached, probe, owed, refreshAt, ownerAt, routeStarts, refreshes, routes>>

RouteDone ==
    /\ route.state \in {"answered", "declined"}
    /\ route' = [route EXCEPT !.state = "idle"]
    /\ UNCHANGED <<machine, cached, probe, owed, refreshAt, ownerAt, routeStarts, refreshes, routes>>

Next ==
    \/ Change
    \/ OwnerChange
    \/ Refresh
    \/ Read
    \/ Finish
    \/ FinishLost
    \/ RouteAsk
    \/ RouteAnswer
    \/ RouteDeadline
    \/ RouteDone

Spec == Init /\ [][Next]_vars

RouteNeverProbes == routeStarts = 0

RouteAnswersFresh == route.state = "answered" => route.ans >= route.want

RefreshSettlesFresh == (Settled /\ cached.has) => cached.saw >= refreshAt

OwnerChangesFollowed == (Settled /\ cached.has) => cached.saw >= ownerAt

AtMostOneProbe == owed => probe.on

====
