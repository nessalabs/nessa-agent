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
\* write.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Runners, None, C

\* Design choices, one definition each, so a negative control is one edit.
InsertGuardsCharge == TRUE   \* FALSE: the charge is decided from a read made before the write transaction
ChargeInWritePeriod == TRUE  \* FALSE: the charge lands on the period read before the write transaction
WaitForOpenPermits == TRUE   \* FALSE: a day is written while a request admitted in it is still in flight
LedgerReadInWrite == TRUE    \* FALSE: the ledger's cost for the day is read before the write transaction

Periods == {1, 2}

VARIABLES
  period,   \* the store clock's current period (owner: the egress store)
  extra,    \* cost the provider billed that no ledger row explains (ghost)
  req,      \* the day's one request: "inflight" or "settled" (owner: the egress proxy)
  row,      \* the provider_days row of the day, or None (owner: the reconciler)
  charged,  \* [Periods -> Nat]: unattributed cost added to the org account (owner: the reconciler)
  pend,     \* [Runners -> record | None]: what a runner read before its write
  ran       \* runners that already ran (bound)

vars == <<period, extra, req, row, charged, pend, ran>>

Provider == C + extra
Ledger == IF req = "settled" THEN C ELSE 0
Over(p, l) == IF p > l THEN p - l ELSE 0

Init ==
  /\ period = 1
  /\ extra \in {0, 1}
  /\ req = "inflight"
  /\ row = None
  /\ charged = [p \in Periods |-> 0]
  /\ pend = [r \in Runners |-> None]
  /\ ran = {}

\* A runner reads, outside any transaction, whether the day has a row, the
\* period and the ledger's cost for the day, and fetches the provider's
\* report.
Read(r) ==
  /\ r \notin ran /\ pend[r] = None
  /\ pend' = [pend EXCEPT ![r] = [absent |-> row = None, per |-> period, led |-> Ledger]]
  /\ ran' = ran \cup {r}
  /\ UNCHANGED <<period, extra, req, row, charged>>

\* The write transaction. It skips a day that still has an open permit,
\* inserts the row unless one exists, and charges only when its own insert
\* landed, on the period the store clock gives inside the transaction.
Write(r) ==
  LET led == IF LedgerReadInWrite THEN Ledger ELSE pend[r].led
      un == Over(Provider, led)
      lands == row = None
      charge == IF InsertGuardsCharge THEN lands ELSE pend[r].absent
      bp == IF ChargeInWritePeriod THEN period ELSE pend[r].per
  IN
  /\ pend[r] # None
  /\ pend' = [pend EXCEPT ![r] = None]
  /\ IF WaitForOpenPermits /\ req = "inflight"
     THEN UNCHANGED <<row, charged>>
     ELSE /\ row' = IF lands THEN [unattr |-> un, per |-> period] ELSE row
          /\ charged' = IF charge THEN [charged EXCEPT ![bp] = @ + un] ELSE charged
  /\ UNCHANGED <<period, extra, req, ran>>

\* The request's usage arrives: its ledger row is written.
Settle ==
  /\ req = "inflight" /\ req' = "settled"
  /\ UNCHANGED <<period, extra, row, charged, pend, ran>>

\* The store's clock rolls the period.
Tick ==
  /\ period = 1 /\ period' = 2
  /\ UNCHANGED <<extra, req, row, charged, pend, ran>>

Next ==
  \/ \E r \in Runners : Read(r)
  \/ \E r \in Runners : Write(r)
  \/ Settle
  \/ Tick

Spec == Init /\ [][Next]_vars

Sym == Permutations(Runners)

\* The org account's unattributed term is an exact index of the rows: each
\* period holds the unattributed cost of the rows written in it, once.
ChargedOncePerDay ==
  \A p \in Periods :
    charged[p] = IF row # None /\ row.per = p THEN row.unattr ELSE 0

\* No cost is counted twice: what the day's row calls unattributed plus what
\* the ledger holds for the day never passes what the provider billed.
NoCostCountedTwice ==
  row # None => row.unattr + Ledger <= Provider

TypeOK ==
  /\ period \in Periods
  /\ req \in {"inflight", "settled"}

\* Witnesses (each must be breakable).
NoSecondRunnerOnAWrittenDay == \A r \in Runners : pend[r] # None => row = None
NoUnattributedCost == row # None => row.unattr = 0
NoWriteAfterRoll == row # None => row.per = 1

Witness == TRUE
ControlScope == TRUE
=============================================================================
