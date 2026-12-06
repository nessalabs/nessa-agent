---- MODULE UsageReconcile -----------------------------------------------------
\* Daily reconciliation of the egress ledger with a provider's own cost report
\* (P3-3). For one payer, one provider and one UTC day the reconciler reads
\* the provider's final cost for the day and the ledger's cost for the day,
\* writes one provider_days row and adds the cost the ledger does not explain
\* (the unattributed cost) to the organization account of the current period.
\*
\* Two leaders may run the reconciler at once (one of them stale). A request
\* admitted in the day may still be in flight when the day is read; its cost
\* is in the provider's report and reaches the ledger only when it settles.
\* The store's clock may roll the period between a runner's reads and its
\* write. The provider may bill a request admitted late in a day on the next
\* day, so the model has three days and a request late on each of the first
\* two: what a day's ledger rows hold over the provider's cost, net of what
\* the day itself took from the day before, explains that much of the next
\* day's cost.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Runners, None, C

\* Design choices, one definition each, so a negative control is one edit.
InsertGuardsCharge == TRUE   \* FALSE: the charge is decided from a read made before the write transaction
ChargeInWritePeriod == TRUE  \* FALSE: the charge lands on the period read before the write transaction
WaitForOpenPermits == TRUE   \* FALSE: a day is written while a request admitted in it is still in flight
LedgerReadInWrite == TRUE    \* FALSE: the ledger's cost for the day is read before the write transaction
CarryTheSurplus == TRUE      \* FALSE: a day's cost is compared with that day's ledger rows alone
CarryNetOfUse == TRUE        \* FALSE: a day carries its ledger sum over its provider sum, whatever it took from the day before

Periods == {1, 2}
Days == {1, 2, 3}
Late == {1, 2}

VARIABLES
  period,   \* the store clock's current period (owner: the egress store)
  extra,    \* cost the provider billed on day 1 that no ledger row explains (ghost)
  billed,   \* [Late -> the day the provider bills the request admitted on that day] (owner: the provider)
  req,      \* the request admitted on day 1: "inflight" or "settled"; day 2's is settled (owner: the egress proxy)
  rows,     \* [Days -> the provider_days row of the day, or None] (owner: the reconciler)
  charged,  \* [Periods -> Nat]: unattributed cost added to the org account (owner: the reconciler)
  pend,     \* [Runners -> record | None]: what a runner read before its write
  ran       \* runners that already ran (bound)

vars == <<period, extra, billed, req, rows, charged, pend, ran>>

Provider(d) ==
  (IF billed[1] = d THEN C ELSE 0) + (IF billed[2] = d THEN C ELSE 0) + (IF d = 1 THEN extra ELSE 0)
Ledger(d) == (IF d = 1 /\ req = "settled" THEN C ELSE 0) + (IF d = 2 THEN C ELSE 0)
Min(a, b) == IF a < b THEN a ELSE b
Over(p, l) == IF p > l THEN p - l ELSE 0
Unattributed(d) == IF rows[d] = None THEN 0 ELSE rows[d].unattr
Due == IF rows[1] = None THEN 1 ELSE IF rows[2] = None THEN 2 ELSE 3

Init ==
  /\ period = 1
  /\ extra \in {0, 1}
  /\ billed = [q \in Late |-> q]
  /\ req = "inflight"
  /\ rows = [d \in Days |-> None]
  /\ charged = [p \in Periods |-> 0]
  /\ pend = [r \in Runners |-> None]
  /\ ran = {}

\* A runner takes the first day without a row and reads, outside any
\* transaction, whether it has a row, the period and the ledger's cost for
\* the day, and fetches the provider's report.
Read(r) ==
  /\ r \notin ran /\ pend[r] = None
  /\ pend' = [pend EXCEPT ![r] =
       [day |-> Due, absent |-> rows[Due] = None, per |-> period, led |-> Ledger(Due)]]
  /\ ran' = ran \cup {r}
  /\ UNCHANGED <<period, extra, billed, req, rows, charged>>

\* The write transaction. It skips a day that still has an open permit,
\* takes the surplus of the day before from its row, inserts the row unless
\* one exists, and charges only when its own insert landed, on the period
\* the store clock gives inside the transaction.
Write(r) ==
  LET d == pend[r].day
      led == IF LedgerReadInWrite THEN Ledger(d) ELSE pend[r].led
      before == IF d > 1 /\ CarryTheSurplus THEN rows[d - 1].carry ELSE 0
      un == Over(Provider(d), led + before)
      carry == IF CarryNetOfUse
               THEN Min(led, Over(led + before, Provider(d)))
               ELSE Over(led, Provider(d))
      lands == rows[d] = None
      charge == IF InsertGuardsCharge THEN lands ELSE pend[r].absent
      bp == IF ChargeInWritePeriod THEN period ELSE pend[r].per
  IN
  /\ pend[r] # None
  /\ pend' = [pend EXCEPT ![r] = None]
  /\ IF WaitForOpenPermits /\ d = 1 /\ req = "inflight"
     THEN UNCHANGED <<rows, charged>>
     ELSE /\ rows' = IF lands
                     THEN [rows EXCEPT ![d] =
                            [unattr |-> un, per |-> period, carry |-> carry]]
                     ELSE rows
          /\ charged' = IF charge THEN [charged EXCEPT ![bp] = @ + un] ELSE charged
  /\ UNCHANGED <<period, extra, billed, req, ran>>

\* The request's usage arrives: its ledger row is written.
Settle ==
  /\ req = "inflight" /\ req' = "settled"
  /\ UNCHANGED <<period, extra, billed, rows, charged, pend, ran>>

\* The provider bills a request, admitted late on its day, on the next day.
BillNextDay(q) ==
  /\ billed[q] = q /\ rows[1] = None /\ \A r \in Runners : pend[r] = None
  /\ billed' = [billed EXCEPT ![q] = q + 1]
  /\ UNCHANGED <<period, extra, req, rows, charged, pend, ran>>

\* The store's clock rolls the period (bound: while day 1 has no row).
Tick ==
  /\ period = 1 /\ rows[1] = None /\ period' = 2
  /\ UNCHANGED <<extra, billed, req, rows, charged, pend, ran>>

Next ==
  \/ \E r \in Runners : Read(r)
  \/ \E r \in Runners : Write(r)
  \/ Settle
  \/ \E q \in Late : BillNextDay(q)
  \/ Tick

Spec == Init /\ [][Next]_vars

Sym == Permutations(Runners)

\* The org account's unattributed term is an exact index of the rows: each
\* period holds the unattributed cost of the rows written in it, once.
ChargedIn(p, d) == IF rows[d] # None /\ rows[d].per = p THEN rows[d].unattr ELSE 0
ChargedOncePerDay ==
  \A p \in Periods : charged[p] = ChargedIn(p, 1) + ChargedIn(p, 2) + ChargedIn(p, 3)

\* No cost is counted twice: what the rows call unattributed plus what the
\* ledger holds never passes what the provider billed over the three days.
NoCostCountedTwice ==
  Unattributed(1) + Unattributed(2) + Unattributed(3) + Ledger(1) + Ledger(2) <= C + C + extra

TypeOK ==
  /\ period \in Periods
  /\ \A q \in Late : billed[q] \in Days
  /\ req \in {"inflight", "settled"}

\* Witnesses (each must be breakable).
NoSecondRunnerOnAWrittenDay == \A r \in Runners : pend[r] # None => rows[pend[r].day] = None
NoUnattributedCost == Unattributed(1) + Unattributed(2) + Unattributed(3) = 0
NoWriteAfterRoll == \A d \in Days : rows[d] # None => rows[d].per = 1
NoSurplusCarried == \A d \in Days : rows[d] # None => rows[d].carry = 0
NoSurplusCarriedTwice == rows[2] # None => rows[1].carry = 0 \/ rows[2].carry = 0

Witness == TRUE
ControlScope == TRUE
=============================================================================
