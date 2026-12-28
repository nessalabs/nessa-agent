---- MODULE CostLimits ---------------------------------------------------------
\* Admin cost limits per org, team and person (P2-5 egress ledger, P3-3 wire
\* and view), enforced as hard budgets at the model egress proxy. Extends
\* ModelEgressBudget (one payer account per forward) to the set of accounts a
\* request draws on: the org (all of the org's spend), the owning team and the
\* initiating person, each with its own limit, per period.
\*
\* The store's admission is lock-then-check, as the Postgres adapter runs it:
\* one transaction reads the store clock, locks every applicable account row
\* of the current period in a fixed order (SELECT ... FOR UPDATE), reads each
\* account's limit and its settled and reserved counters under those locks,
\* refuses or writes a permit of W and adds W to `reserved` on every account,
\* then commits. Before the transaction a proxy may compute a snapshot of the
\* same values (cache, pre-check); a design control decides which values the
\* decision takes from the snapshot instead of the locked rows. Two proxies
\* run at once; an admin may lower the team's limit at any time; the store's
\* clock may roll the period between a request's admission and its usage.
\*
\* Counters move on every applicable account, limited or not, so a limit set
\* in the middle of a period sees the spend already booked in it.
\*
\* Costs are cost units (micro-dollars in the code). W is the reservation,
\* a true worst case here (Cmax = W); the excess case is ModelEgressBudget's
\* "excess" scenario and is not repeated.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Proxies, None, W, MaxFwd

\* Design choices, one definition each, so a negative control is one edit.
CheckAllAccounts == TRUE        \* FALSE: only the payer (team) account's limit is checked
LockAllAccounts == TRUE         \* FALSE: only the team row is locked; other counters come from the snapshot
LimitReadInLock == TRUE         \* FALSE: the limit comes from the snapshot (a limits cache read outside admit)
SettleInAdmissionPeriod == TRUE \* FALSE: late usage is added to the counters of the period it arrives in
BookAllAccounts == TRUE         \* FALSE: counters move only on accounts that have a limit at admission

Turns == {1, 2}
Accts == {"org", "team", "px", "py"}
Periods == {1, 2}
TurnAccts(t) == IF t = 1 THEN {"org", "team", "px"} ELSE {"org", "team", "py"}
Unl == 99
Lim0 == [a \in Accts |-> CASE a = "org" -> 4 [] a = "team" -> 4 [] a = "px" -> Unl [] OTHER -> 4]
Keys == Accts \X Periods

VARIABLES
  period,   \* the store clock's current period (owner: the egress store)
  limit,    \* [Accts -> Nat] (owner: the egress store, written by budgets.set)
  settled,  \* [Keys -> Nat] counter: cost of settled rows (owner: the egress store)
  reserved, \* [Keys -> Nat] counter: W per open permit (owner: the egress store)
  lowered,  \* the admin's one limit change happened
  pend,     \* [Proxies -> record | None]: a proxy's pre-transaction snapshot
  fwds,     \* provider effect log: one record per upstream request (ghost cost)
  rows      \* the ledger rows, each with its admission period (owner: the egress proxy)

vars == <<period, limit, settled, reserved, lowered, pend, fwds, rows>>

Sum(S, f(_)) ==
  LET R[T \in SUBSET S] == IF T = {} THEN 0
                           ELSE LET x == CHOOSE x \in T : TRUE IN f(x) + R[T \ {x}]
  IN R[S]

RowCost(x) == x.cost
FwdCost(f) == f.cost
Counted(a, p) == settled[<<a, p>>] + reserved[<<a, p>>]

Init ==
  /\ period = 1
  /\ limit = Lim0
  /\ settled = [k \in Keys |-> 0]
  /\ reserved = [k \in Keys |-> 0]
  /\ lowered = FALSE
  /\ pend = [x \in Proxies |-> None]
  /\ fwds = {}
  /\ rows = {}

\* Before its transaction a proxy reads a snapshot of each applicable
\* account's counted spend and limit (no lock).
Read(x, t) ==
  /\ pend[x] = None
  /\ Cardinality(fwds) + Cardinality({y \in Proxies : pend[y] # None}) < MaxFwd
  /\ pend' = [pend EXCEPT ![x] =
       [turn |-> t, per |-> period,
        cnt |-> [a \in TurnAccts(t) |-> Counted(a, period)],
        lim |-> [a \in TurnAccts(t) |-> limit[a]]]]
  /\ UNCHANGED <<period, limit, settled, reserved, lowered, fwds, rows>>

Checked(t) == IF CheckAllAccounts THEN TurnAccts(t) ELSE {"team"}
Locked(t) == IF LockAllAccounts THEN TurnAccts(t) ELSE {"team"}
CntAt(r, a) == IF a \in Locked(r.turn) THEN Counted(a, period) ELSE r.cnt[a]
LimAt(r, a) == IF LimitReadInLock THEN limit[a] ELSE r.lim[a]
Room(r) == \A a \in Checked(r.turn) : CntAt(r, a) + W <= LimAt(r, a)
Booked(t) == IF BookAllAccounts THEN TurnAccts(t) ELSE {a \in TurnAccts(t) : limit[a] < Unl}

\* The admission transaction, atomic under its row locks: the store clock is
\* read inside it; a permit of W lands on every applicable account of that
\* period. `lim` records the limits in force at this commit (ghost).
Admit(x, cost) ==
  LET r == [pend[x] EXCEPT !.per = period] IN
  /\ pend[x] # None
  /\ Room(r)
  /\ fwds' = fwds \cup {[id |-> Cardinality(fwds) + 1, turn |-> r.turn,
                         accts |-> TurnAccts(r.turn), booked |-> Booked(r.turn), per |-> period,
                         cost |-> cost, out |-> "inflight", lim |-> limit]}
  /\ reserved' = [k \in Keys |->
                    IF k[2] = period /\ k[1] \in Booked(r.turn) THEN reserved[k] + W ELSE reserved[k]]
  /\ pend' = [pend EXCEPT ![x] = None]
  /\ UNCHANGED <<period, limit, settled, lowered, rows>>

\* Refused: the store writes a refusal row (the leader ends the turn); no
\* permit, no counter change.
Refuse(x) ==
  /\ pend[x] # None
  /\ ~Room([pend[x] EXCEPT !.per = period])
  /\ pend' = [pend EXCEPT ![x] = None]
  /\ UNCHANGED <<period, limit, settled, reserved, lowered, fwds, rows>>

\* An admin sets a first limit on person px, who had none, in the middle of
\* a period (budgets.set, CAS on the limits' revision). Lowering an existing
\* limit is the same write: a smaller number in force from this commit.
SetLimit(a) ==
  /\ ~lowered
  /\ lowered' = TRUE
  /\ limit' = [limit EXCEPT ![a] = 2]
  /\ UNCHANGED <<period, settled, reserved, pend, fwds, rows>>

\* The store's clock rolls the period.
Tick ==
  /\ period = 1 /\ period' = 2
  /\ UNCHANGED <<limit, settled, reserved, lowered, pend, fwds, rows>>

Done(f, o) == (fwds \ {f}) \cup {[f EXCEPT !.out = o]}

\* Usage arrives, possibly after the period rolled: one transaction writes the
\* row (keyed by the request, carrying its admission period), frees the permit
\* on its period and adds the cost to a period's settled counter.
Settle(f) ==
  LET bp == IF SettleInAdmissionPeriod THEN f.per ELSE period IN
  /\ f \in fwds /\ f.out = "inflight"
  /\ fwds' = Done(f, "settled")
  /\ rows' = rows \cup {[id |-> f.id, accts |-> f.accts, cost |-> f.cost, per |-> f.per]}
  /\ reserved' = [k \in Keys |->
                    IF k[2] = f.per /\ k[1] \in f.booked THEN reserved[k] - W ELSE reserved[k]]
  /\ settled' = [k \in Keys |->
                   IF k[2] = bp /\ k[1] \in f.booked THEN settled[k] + f.cost ELSE settled[k]]
  /\ UNCHANGED <<period, limit, lowered, pend>>

Next ==
  \/ \E x \in Proxies, t \in Turns : Read(x, t)
  \/ \E x \in Proxies, c \in 1..W : Admit(x, c)
  \/ \E x \in Proxies : Refuse(x)
  \/ SetLimit("px")
  \/ Tick
  \/ \E f \in fwds : Settle(f)

Spec == Init /\ [][Next]_vars

Sym == Permutations(Proxies)

\* ---- invariants over the provider effect log and the ledger ----

\* The hard cap: for every request the provider served, and every account it
\* drew on, the real spend of that account in that period up to and including
\* this request is within the limit in force when this request was admitted.
SpendUpTo(a, p, i) ==
  Sum({g \in fwds : a \in g.accts /\ g.per = p /\ g.id <= i}, FwdCost)
HardCapAtEveryAdmission ==
  \A f \in fwds : \A a \in f.accts : SpendUpTo(a, f.per, f.id) <= f.lim[a]

\* The counters admission reads are an exact index of the ledger: for every
\* account and period, settled + reserved = the cost of that period's rows
\* + W per request of that period still in flight.
OpenIn(a, p) == Cardinality({f \in fwds : a \in f.accts /\ f.per = p /\ f.out = "inflight"})
CountersMatchLedger ==
  \A a \in Accts, p \in Periods :
    settled[<<a, p>>] + reserved[<<a, p>>] =
      Sum({x \in rows : a \in x.accts /\ x.per = p}, RowCost) + W * OpenIn(a, p)

TypeOK ==
  /\ period \in Periods
  /\ Cardinality(fwds) <= MaxFwd

\* Witnesses (each must be breakable).
NoLateSettle == \A x \in rows : x.per = period
NoTwoInFlight == Cardinality({f \in fwds : f.out = "inflight"}) < 2
NoAdmitUnderNewPersonLimit == \A f \in fwds : f.lim["px"] = Unl
NoRefusalWithTeamRoom ==
  \A x \in Proxies : pend[x] # None =>
    LET r == [pend[x] EXCEPT !.per = period] IN
      (Counted("team", period) + W <= limit["team"]) =>
        \A a \in TurnAccts(r.turn) : Counted(a, period) + W <= limit[a]

Witness == TRUE
ControlScope == TRUE
=============================================================================
