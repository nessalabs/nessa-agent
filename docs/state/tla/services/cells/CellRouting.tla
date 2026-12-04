---- MODULE CellRouting --------------------------------------------------------
\* Piece 3, P3.1 and P3.2: one cell hosts several org deployments; a
\* stateless router keyed by hostname (or native key K) sends each socket to a
\* replica of the cell picked by weight, from a placement cache it learns
\* through a feed that can deliver late, repeat and reorder. The cell decides:
\* each replica admits a socket only for a deployment its own store says is
\* serving, and only when the credential's audience is the host's deployment.
\* Leadership is per deployment (DeploymentLease), taken lazily by the replica
\* that first gets a socket for a deployment with no leader; a replica that
\* does not lead relays to the one that does (LeaderRelay, on main). A drain
\* sets the replica's weight to 0 in placement, then the replica stops taking
\* leadership, releases what it leads with 4010 on its sockets, keeps
\* relaying until its window ends, and stops.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Replicas, Deps, None, MaxSock, Drainable

\* Design choices; a negative control is one edit.
CellChecksTenancy == TRUE   \* FALSE: the cell admits and serves on the router's word
CheckAudience == TRUE       \* FALSE: the host's deployment serves any verified credential
DrainingNeverLeads == TRUE  \* FALSE: a draining replica may take a free lease
NewerOnly == TRUE           \* FALSE: the router applies any feed message

D1 == CHOOSE d \in Deps : TRUE
D2 == CHOOSE d \in Deps : d # D1

VARIABLES
  scenario, \* "tenancy" (an org placed, then retired; cross-tenant attempts) | "drain": chosen at Init
  tenancy,  \* [Deps -> {"none","serving","gone"}]   owner: the cell's store (cell admin API)
  pub,      \* latest placement [ep, deps, w]           owner: the control-plane store
  feed,     \* every published placement, deliverable again in any order
  heard,    \* epochs the router has been delivered (ghost, for convergence)
  rc,       \* the router's cache [ep, deps, w]          owner: the router (cache only)
  draining, \* [Replicas -> BOOLEAN]                      owner: the replica itself
  stopped,  \* [Replicas -> BOOLEAN]
  lease,    \* [Deps -> Replicas \cup {None}]             owner: the deployment's lease store
  socks,    \* sockets: [id, d (host), aud, at, st]
  served    \* effect log: requests answered: [d (runtime), aud (credential), ten (tenancy then)]

vars == <<scenario, tenancy, pub, feed, heard, rc, draining, stopped, lease, socks, served>>

W1 == [r \in Replicas |-> 1]
P0 == [ep |-> 1, deps |-> {D1}, w |-> W1]

Init ==
  /\ scenario \in {"tenancy", "drain"}
  /\ tenancy = [d \in Deps |-> IF d = D1 THEN "serving" ELSE "none"]
  /\ pub = P0 /\ feed = {P0} /\ heard = {1} /\ rc = P0
  /\ draining = [r \in Replicas |-> FALSE]
  /\ stopped = [r \in Replicas |-> FALSE]
  /\ lease = [d \in Deps |-> None]
  /\ socks = {} /\ served = {}

Publish(deps, w) ==
  LET m == [ep |-> pub.ep + 1, deps |-> deps, w |-> w] IN
  /\ pub' = m /\ feed' = feed \cup {m}

\* The control plane places a new org on this cell: the cell commits its own
\* tenancy row first (cell admin API), then placement is published.
CreateD2 ==
  /\ scenario = "tenancy"
  /\ tenancy[D2] = "none"
  /\ tenancy' = [tenancy EXCEPT ![D2] = "serving"]
  /\ UNCHANGED <<pub, feed, heard, rc, draining, stopped, lease, socks, served>>
PlaceD2 ==
  /\ tenancy[D2] = "serving" /\ D2 \notin pub.deps /\ pub.ep = 1
  /\ Publish(pub.deps \cup {D2}, pub.w)
  /\ UNCHANGED <<tenancy, heard, rc, draining, stopped, lease, socks, served>>
\* The org is deleted: placement drops it, then the cell retires its row and
\* its runtime closes the org's sockets.
UnplaceD2 ==
  /\ D2 \in pub.deps
  /\ Publish(pub.deps \ {D2}, pub.w)
  /\ UNCHANGED <<tenancy, heard, rc, draining, stopped, lease, socks, served>>
RetireD2 ==
  /\ tenancy[D2] = "serving" /\ D2 \notin pub.deps
  /\ tenancy' = [tenancy EXCEPT ![D2] = "gone"]
  /\ lease' = [lease EXCEPT ![D2] = None]
  /\ socks' = {IF s.d = D2 /\ s.st = "open" THEN [s EXCEPT !.st = "4004"] ELSE s : s \in socks}
  /\ UNCHANGED <<pub, feed, heard, rc, draining, stopped, served>>

\* Drain, step 1: the control plane sets the replica's weight to 0.
Weight0(r) ==
  /\ scenario = "drain" /\ r = Drainable /\ pub.w[r] = 1
  /\ Publish(pub.deps, [pub.w EXCEPT ![r] = 0])
  /\ UNCHANGED <<tenancy, heard, rc, draining, stopped, lease, socks, served>>
\* Step 2: the replica drains: no more leadership, release what it leads,
\* 4010 on its sockets for those deployments (spread retryAfterMs).
Drain(r) ==
  /\ pub.w[r] = 0 /\ ~draining[r] /\ ~stopped[r]
  /\ draining' = [draining EXCEPT ![r] = TRUE]
  /\ lease' = [d \in Deps |-> IF lease[d] = r THEN None ELSE lease[d]]
  /\ socks' = {IF s.at = r /\ s.st = "open" THEN [s EXCEPT !.st = "4010"] ELSE s : s \in socks}
  /\ UNCHANGED <<tenancy, pub, feed, heard, rc, stopped, served>>
\* Step 3: the drain window ends; the process stops whatever it still holds.
Stop(r) ==
  /\ draining[r] /\ ~stopped[r]
  /\ stopped' = [stopped EXCEPT ![r] = TRUE]
  /\ socks' = {IF s.at = r /\ s.st = "open" THEN [s EXCEPT !.st = "4010"] ELSE s : s \in socks}
  /\ UNCHANGED <<tenancy, pub, feed, heard, rc, draining, lease, served>>

\* The router learns a placement message.
Deliver(m) ==
  /\ m \in feed
  /\ heard' = heard \cup {m.ep}
  /\ rc' = IF ~NewerOnly \/ m.ep > rc.ep THEN m ELSE rc
  /\ UNCHANGED <<tenancy, pub, feed, draining, stopped, lease, socks, served>>

\* A client connects to host d with a credential for deployment aud. The
\* router picks a weighted replica from its cache; an unknown host is 404.
Route(d, aud, r) ==
  /\ Cardinality(socks) < MaxSock
  /\ d \in rc.deps /\ rc.w[r] = 1
  /\ scenario = "drain" => aud = d
  /\ IF stopped[r] THEN UNCHANGED socks
     ELSE IF (CellChecksTenancy /\ tenancy[d] # "serving") THEN
       \* 421 misdirected: the router re-reads placement from its authority
       UNCHANGED socks
     ELSE IF (CheckAudience /\ aud # d) THEN
       socks' = socks \cup {[id |-> Cardinality(socks) + 1, d |-> d, aud |-> aud, at |-> r, st |-> "4001"]}
     ELSE socks' = socks \cup {[id |-> Cardinality(socks) + 1, d |-> d, aud |-> aud, at |-> r, st |-> "open"]}
  /\ rc' = IF ~stopped[r] /\ CellChecksTenancy /\ tenancy[d] # "serving" /\ pub.ep > rc.ep
             THEN pub ELSE rc
  /\ heard' = IF rc' = pub THEN heard \cup {pub.ep} ELSE heard
  /\ UNCHANGED <<tenancy, pub, feed, draining, stopped, lease, served>>

MayLead(r) == ~stopped[r] /\ (~DrainingNeverLeads \/ ~draining[r])

\* A request on an open socket. The deployment's leader answers: the replica
\* itself, after taking a free lease if it may lead, or the leader it relays to.
Serve(s) ==
  /\ s \in socks /\ s.st = "open" /\ ~stopped[s.at]
  /\ CellChecksTenancy => tenancy[s.d] = "serving"
  /\ \/ /\ lease[s.d] = None /\ MayLead(s.at)
        /\ lease' = [lease EXCEPT ![s.d] = s.at]
        /\ served' = served \cup {[d |-> s.d, aud |-> s.aud, ten |-> tenancy[s.d]]}
     \/ /\ lease[s.d] # None /\ ~stopped[lease[s.d]]
        /\ served' = served \cup {[d |-> s.d, aud |-> s.aud, ten |-> tenancy[s.d]]}
        /\ UNCHANGED lease
  /\ UNCHANGED <<tenancy, pub, feed, heard, rc, draining, stopped, socks>>

NextStep ==
  \/ CreateD2 \/ PlaceD2 \/ UnplaceD2 \/ RetireD2
  \/ \E r \in Replicas : Weight0(r) \/ Drain(r) \/ Stop(r)
  \/ \E m \in feed : Deliver(m)
  \/ \E d, a \in Deps, r \in Replicas : Route(d, a, r)
  \/ \E s \in socks : Serve(s)

Next == NextStep /\ UNCHANGED scenario

Spec == Init /\ [][Next]_vars

\* ---- invariants over what was answered and what the router routes by ----

\* Every request was answered by the runtime of the deployment its
\* credential names.
NoCrossTenantServe == \A x \in served : x.d = x.aud

\* No request is answered for a deployment its cell does not serve.
NoServeForRetiredDeployment == \A x \in served : x.ten = "serving"

\* A stopped replica holds no deployment's lease (else that org is down for
\* a lease TTL).
NoLeaseHeldByStopped == \A d \in Deps : lease[d] # None => ~stopped[lease[d]]

\* Once the router has been delivered every published placement, it routes
\* by the latest one.
RouterConverges == (\A m \in feed : m.ep \in heard) => rc = pub

TypeOK == Cardinality(socks) <= MaxSock

\* Witnesses (each must be breakable).
NoServeOnDrainingRelay == \A s \in socks : ~(draining[s.at] /\ s.st = "open")
NoNewOrgServed == \A x \in served : x.d # D2
NoStaleRoute == rc = pub

Witness == TRUE
ControlScope == TRUE
=============================================================================
