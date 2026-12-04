---- MODULE LeaderRelay ----------------------------------------------------------
\* One org deployment, one DeploymentLease, two gateway replicas, one client
\* socket. Plan rev 4, decision 1: a replica that does not lead relays every
\* socket it accepts to the leader through LeaderRoute, so no client needs a
\* leader hint, and 4010 is sent only when a leader drains.
\*
\* Owners (one per fact):
\*   holder, epoch
\*              the lease store. Its deadline is store-side: Expire frees
\*              the lease while the holder is unaware.
\*   route      the lease store's route row: the replica that published it
\*              and the epoch it published at. Only the lease store
\*              decides whether a publish lands.
\*   role, mine each replica, for itself: whether it believes it leads, and
\*              the epoch it believes it holds. A replica that stops goes
\*              back to waiting at once (its slot restarts).
\*   conn[c]    the replica that accepted socket c: where it relays to and
\*              the epoch it expects there. A closed socket is idle again:
\*              its client reconnects to any replica.
\*   Ghost sets, which the invariants read:
\*   served     <<the server's role, whether it believed the epoch the
\*              request expected, direct or relay>> per answered request.
\*   routes     per publish that landed: whether it did not move the row's
\*              epoch backwards.
\*   closes     <<code, why>> per socket closed by a replica.
\*
\* Every invariant reads served, routes or closes. None reads a guard
\* variable of the action it checks.
EXTENDS Naturals

CONSTANTS MaxEpoch

None == "none"
Procs == {"a", "b"}
Conns == {"c1"}

\* Design choices. Each is a definition, not a constant, so a negative
\* control is one edit of this block (scripts/state-docs/probes).
AcceptCheck == TRUE     \* the target serves a relayed socket only while it leads at the expected epoch
PublishFenced == TRUE   \* a route publish lands only for the lease's current holder and epoch
HintOnLoss == FALSE     \* a replica that loses its leader tells its relayed clients 4010

VARIABLES holder, epoch, route, role, mine, conn, served, routes, closes

vars == <<holder, epoch, route, role, mine, conn, served, routes, closes>>

Idle == [at |-> None, to |-> None, e |-> 0, st |-> "idle"]

Init ==
  /\ holder = None /\ epoch = 0
  /\ route = [r |-> None, e |-> 0]
  /\ role = [p \in Procs |-> "wait"]
  /\ mine = [p \in Procs |-> 0]
  /\ conn = [c \in Conns |-> Idle]
  /\ served = {} /\ routes = {} /\ closes = {}

\* Close every socket that p accepted or relays to, with code k.
CloseAt(p, k, why) ==
  LET hit == {c \in Conns : conn[c].st # "idle"
                            /\ (conn[c].at = p \/ conn[c].to = p)}
  IN /\ conn' = [c \in Conns |-> IF c \in hit THEN Idle ELSE conn[c]]
     /\ closes' = IF hit = {} THEN closes ELSE closes \cup {<<k, why>>}

Expire ==
  /\ holder # None
  /\ holder' = None
  /\ UNCHANGED <<epoch, route, role, mine, conn, served, routes, closes>>

Acquire(p) ==
  /\ role[p] = "wait"
  /\ holder = None
  /\ epoch < MaxEpoch
  /\ holder' = p /\ epoch' = epoch + 1
  /\ role' = [role EXCEPT ![p] = "lead"]
  /\ mine' = [mine EXCEPT ![p] = epoch + 1]
  /\ UNCHANGED <<route, conn, served, routes, closes>>

\* A leader that finds it lost the lease stops and closes its sockets.
Lose(p) ==
  /\ role[p] = "lead"
  /\ holder # p \/ mine[p] # epoch
  /\ role' = [role EXCEPT ![p] = "wait"]
  /\ mine' = [mine EXCEPT ![p] = 0]
  /\ CloseAt(p, IF HintOnLoss THEN "4010" ELSE "gone", "lost")
  /\ UNCHANGED <<holder, epoch, route, served, routes>>

\* A leader shutting down on purpose releases the lease and tells its clients.
Drain(p) ==
  /\ role[p] = "lead" /\ holder = p /\ mine[p] = epoch
  /\ holder' = None
  /\ role' = [role EXCEPT ![p] = "wait"]
  /\ mine' = [mine EXCEPT ![p] = 0]
  /\ CloseAt(p, "4010", "drain")
  /\ UNCHANGED <<epoch, route, served, routes>>

Publish(p) ==
  /\ role[p] = "lead"
  /\ route.r # p \/ route.e # mine[p]
  /\ IF PublishFenced THEN holder = p /\ mine[p] = epoch ELSE TRUE
  /\ route' = [r |-> p, e |-> mine[p]]
  /\ routes' = routes \cup {route.e <= mine[p]}
  /\ UNCHANGED <<holder, epoch, role, mine, conn, served, closes>>

Connect(c, p) ==
  /\ conn[c].st = "idle"
  /\ conn' = [conn EXCEPT ![c] = [at |-> p, to |-> None, e |-> 0, st |-> "open"]]
  /\ UNCHANGED <<holder, epoch, route, role, mine, served, routes, closes>>

\* A replica that does not lead relays the socket to the published leader,
\* expecting the epoch the route was published at. No route: the socket waits.
Relay(c) ==
  LET p == conn[c].at IN
  /\ conn[c].st = "open" /\ role[p] = "wait"
  /\ route.r # None /\ route.r # p
  /\ conn' = [conn EXCEPT ![c] = [@ EXCEPT !.to = route.r, !.e = route.e, !.st = "relayed"]]
  /\ UNCHANGED <<holder, epoch, route, role, mine, served, routes, closes>>

\* A request on a socket the replica accepted itself.
ServeDirect(c) ==
  LET p == conn[c].at IN
  /\ conn[c].st = "open" /\ role[p] = "lead"
  /\ served' = served \cup {<<role[p], TRUE, "direct">>}
  /\ UNCHANGED <<holder, epoch, route, role, mine, conn, routes, closes>>

\* A request relayed to q: q serves it, or refuses and the socket closes.
ServeRelayed(c) ==
  LET q == conn[c].to IN
  /\ conn[c].st = "relayed"
  /\ IF AcceptCheck => (role[q] = "lead" /\ mine[q] = conn[c].e)
       THEN /\ served' = served \cup {<<role[q], mine[q] = conn[c].e, "relay">>}
            /\ UNCHANGED <<conn, closes>>
       ELSE /\ conn' = [conn EXCEPT ![c] = Idle]
            /\ closes' = closes \cup {<<"retry", "refused">>}
            /\ UNCHANGED served
  /\ UNCHANGED <<holder, epoch, route, role, mine, routes>>

Next ==
  \/ Expire
  \/ \E p \in Procs : Acquire(p) \/ Lose(p) \/ Drain(p) \/ Publish(p)
  \/ \E c \in Conns : Relay(c) \/ ServeDirect(c) \/ ServeRelayed(c)
  \/ \E c \in Conns, p \in Procs : Connect(c, p)

Spec == Init /\ [][Next]_vars

\* 1. Only a replica that believes it leads answers a request: a replica that
\*    waits never serves, directly or as a relay target. A deposed leader that
\*    has not noticed yet may still answer, and every store's fence refuses
\*    its writes (DeploymentLeader).
OnlyLeadersServe == \A s \in served : s[1] = "lead"

\* 2. A relayed request is answered at the epoch its route was published at.
RelayedAtRouteEpoch == \A s \in served : s[2]

\* 3. The route row only moves forward: no publish by a deposed leader lands
\*    after its successor's.
RouteMonotone == \A r \in routes : r

\* 4. 4010 is sent only by a leader that drains; a replica that loses the
\*    lease, or a relay whose target went away, closes plainly and the client
\*    reconnects to the same address.
Only4010OnDrain == \A k \in closes : k[1] = "4010" => k[2] = "drain"

\* Witness claims (each VIOLATED where reachable):
\* W1: a relayed request was answered by the other replica.
NoRelayedServe == ~\E s \in served : s[3] = "relay"
\* W2: a relay target refused a socket whose route went stale.
NoRefusal == ~\E k \in closes : k[2] = "refused"
\* W3: a leader drained with a socket open.
NoDrain == ~\E k \in closes : k[2] = "drain"

\* Witness slot. It holds in the design. A witness probe replaces it with
\* a claim the model must be able to break, so a reachable state is shown
\* to be reached and the invariants above are not vacuous.
Witness == TRUE

\* Control scope. The design page leaves it TRUE. A negative control may
\* narrow it to the behaviour its counterexample needs.
ControlScope == TRUE
=============================================================================
