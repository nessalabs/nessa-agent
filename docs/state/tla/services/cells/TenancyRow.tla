---- MODULE TenancyRow ---------------------------------------------------------
\* Piece 3, P3.1: the one row that says whether a cell serves an org's
\* deployment (`c_<cell>.org_tenancy`), written only through
\* `TenancyStore::put`. Two control-plane writers act for placement epochs 1
\* and 2: the first may be a stale control plane, a retried request or a
\* restored backup. Each reads the row's revision, then puts a next row with
\* the revision it read. The store decides, in one transaction, by one rule
\* (`decide` in `nessa-deployment::application::tenancy`): the revision must
\* be the stored one, a Gone row never changes, the placement epoch never
\* goes down and the organization never changes.
EXTENDS Integers, TLC

CONSTANTS Writers, States, Orgs, None, MaxRev

\* Design choices; a negative control is one edit.
CheckRevision == TRUE      \* FALSE: a put replaces a row its writer never read
NeverLowerEpoch == TRUE    \* FALSE: an older control plane overwrites a newer row
GoneTerminal == TRUE       \* FALSE: a retired deployment is put back in service
OrganizationFixed == TRUE  \* FALSE: a deployment's row is handed to another org

VARIABLES
  row,     \* None or [st, ep, rev, org]          owner: the cell's tenancy store
  seen,    \* [Writers -> revision]   owner: each writer (-1 = not read, 0 = saw no row)
  peak,    \* ghost: highest placement epoch ever committed
  retired, \* ghost: a Gone row was committed
  first,   \* ghost: the organization of the first committed row
  lost,    \* ghost: a commit replaced a row its writer had not read
  resumed, \* ghost: a Suspended row was put back to Serving
  refused  \* ghost: reasons the store has refused with

vars == <<row, seen, peak, retired, first, lost, resumed, refused>>

Rev == IF row = None THEN 0 ELSE row.rev

Init ==
  /\ row = None
  /\ seen = [w \in Writers |-> -1]
  /\ peak = 0 /\ retired = FALSE /\ first = None
  /\ lost = FALSE /\ resumed = FALSE /\ refused = {}

Read(w) ==
  /\ seen' = [seen EXCEPT ![w] = Rev]
  /\ UNCHANGED <<row, peak, retired, first, lost, resumed, refused>>

Decide(w, org) ==
  IF CheckRevision /\ seen[w] # Rev THEN "conflict"
  ELSE IF row = None THEN "committed"
  ELSE IF GoneTerminal /\ row.st = "gone" THEN "terminal"
  ELSE IF NeverLowerEpoch /\ w < row.ep THEN "stale"
  ELSE IF OrganizationFixed /\ org # row.org THEN "organization"
  ELSE "committed"

\* A writer's placement epoch is its number.
Put(w, st, org) ==
  /\ seen[w] # -1 /\ Rev < MaxRev
  /\ LET outcome == Decide(w, org) IN
     IF outcome = "committed" THEN
       /\ row' = [st |-> st, ep |-> w, rev |-> Rev + 1, org |-> org]
       /\ seen' = [seen EXCEPT ![w] = Rev + 1]
       /\ peak' = IF w > peak THEN w ELSE peak
       /\ retired' = (retired \/ st = "gone")
       /\ first' = IF row = None THEN org ELSE first
       /\ lost' = (lost \/ seen[w] # Rev)
       /\ resumed' = (resumed \/ (row # None /\ row.st = "suspended" /\ st = "serving"))
       /\ UNCHANGED refused
     ELSE
       /\ refused' = refused \cup {outcome}
       /\ UNCHANGED <<row, seen, peak, retired, first, lost, resumed>>

Next ==
  \/ \E w \in Writers : Read(w)
  \/ \E w \in Writers, st \in States, org \in Orgs : Put(w, st, org)

Spec == Init /\ [][Next]_vars

\* ---- rules ----

\* No put replaces a row its writer did not read.
NoLostUpdate == ~lost

\* The row's placement epoch is the highest ever committed.
EpochNeverLowered == row # None => row.ep = peak

\* Once a Gone row is committed the row stays Gone.
GoneIsTerminal == retired => row.st = "gone"

\* A deployment's row belongs to one organization for good.
OneOrganization == row # None => row.org = first

TypeOK ==
  /\ row = None \/ (row.st \in States /\ row.ep \in Writers /\ row.rev \in 1..MaxRev /\ row.org \in Orgs)
  /\ \A w \in Writers : seen[w] \in -1..MaxRev

\* Witnesses (each must be breakable).
NoRetire == ~retired
NoResume == ~resumed
NoConflict == "conflict" \notin refused
NoStaleRefusal == "stale" \notin refused
NoTerminalRefusal == "terminal" \notin refused
NoOrganizationRefusal == "organization" \notin refused

Witness == TRUE
=============================================================================
