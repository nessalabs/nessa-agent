---- MODULE ModelEgress --------------------------------------------------------
\* The model egress proxy of a cell (plan rev 4, "What changed" 3, contracts
\* 12 and 19, and lead decisions of review rounds 2 and 3). The proxy is its own cell
\* component, not part of the leader. It holds the provider keys; a turn's
\* agent reaches the provider only through it, with a token bound to
\* (conversation, turn, epoch, initiator, payer) and to the sandbox's
\* workload identity, fetched through a refreshing helper (Claude
\* apiKeyHelper, Codex auth command), so a process can outlive its turn while
\* its token does not.
\*
\* Who pays comes only from the owning team's model_use: the team's own key,
\* or the org key when the team sets none (Saurav, 2026-12-03 20:23). The
\* leader reads it at turn start and keeps it in the turn record, so the
\* fallback is fixed for the whole turn. The initiator never decides the
\* payer; it is recorded for attribution only. Per forward: a budget permit on the payer's account (the only
\* version-checked write), the forward, then the provider's usage; the proxy
\* writes the ledger row itself, idempotent on its key, and never drops usage
\* that arrives after the turn ended or the epoch moved.
\*
\* The proxy checks the token's epoch against the lease store through a cache
\* that may be one TTL stale. Turn end revokes the token at the proxy before
\* the turn counts as ended. One leader change (epoch 1 -> 2) can happen;
\* processes of interrupted runs keep running until the runner kills them.
\* The new leader never re-mints for the interrupted run: it resumes the turn
\* as a successor turn (a new execution and run, P2-6 resume_owed), and the
\* successor's record inherits the predecessor's turn facts (payer, owning
\* team, initiator, accounts) instead of computing them at admission. Turn
\* index t below names the logical turn: the predecessor and its successor.
\*
\* Costs are in cost units from a price table: input, output, cache read and
\* cache write are folded into one number per forward. A forward's real cost
\* is 1..Cmax; the reservation W is the proxy's worst case (counted input at
\* the cache-write price + max_tokens at the output price); the cache-write
\* part of a cost-2 forward is 1 unit.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
  People, None, Out,
  W, MaxFwd,
  ProfileChanges,     \* scope: the team key may be set or unset at any time
  Turns, Cids,        \* scope of a page (see the state pages)
  Scenarios           \* the scenarios a page checks, each chosen at Init

\* Design choices. Each is a definition, not a constant, so a negative
\* control is one edit of this block (scripts/state-docs/probes).
TokenTurnBound == TRUE        \* FALSE: one token per (conversation, epoch), minted with the first turn's payer
PerUserToken == TRUE          \* FALSE: sandbox-wide outbound injection: every process's request
                              \* carries the token of the turn live now
WorkloadBound == TRUE         \* token accepted only from the sandbox's workload identity
PayerFromToken == TRUE        \* FALSE: the proxy re-reads model_use per request
SuccessorInheritsFacts == TRUE \* FALSE: the successor turn's admission recomputes the payer from model_use
ProxyEpochFence == TRUE       \* the proxy checks the token's epoch (through its cache)
LedgerKey == "forward"        \* "forward" (proxy's id per upstream request) | "client" (agent's
                              \* retry id) | "turn" (no request id)
Admission == "reserve"        \* "reserve" (permit W counted until settled) | "settle_at_forward"
                              \* (permit settled with counted input when the request is sent) |
                              \* "soft" (admit while settled spend < limit; no reservation)
CountCacheWrite == TRUE       \* ledger counts the cache-write part
KeepLateUsage == TRUE         \* FALSE: usage after turn end or epoch change is dropped
LostKeepsPermit == TRUE       \* FALSE: a forward with no usage frees its permit and writes no row

Epochs == {1, 2}
Runs   == Turns \X Epochs
Payers == {"team", "org"}

VARIABLES
  scenario,  \* the configuration this behaviour checks: chosen at Init, never changes
  epoch,     \* lease store epoch
  pcache,    \* the proxy's cached epoch (may lag one TTL)
  st,        \* [Runs -> {"none","live","ended"}]: turn records
  init,      \* [Turns -> People \cup {None}]
  payer0,    \* [Turns -> Payers \cup {None}]: payer fixed in the turn's start record
  tokPayer,  \* [Runs -> Payers \cup {None}]: payer the proxy's token row carries
  sessPayer, \* [Epochs -> Payers \cup {None}]: payer of a per-conversation token
  revoked,   \* runs whose token was revoked at the proxy by turn end
  intr,      \* turns interrupted by the leader change
  profile,   \* "team" | "org": team key set, or unset (org-key fallback)
  alive,     \* runs whose processes are running
  fwds,      \* the provider effect log: one record per upstream request
  rows       \* the ledger

\* Scenarios. Each page checks a set of them; a behaviour stays in the one
\* chosen at Init.
\*   "identity":   tokens and payers; a request costs at most 1.
\*   "ledger":     one request may cost up to W (a true worst case).
\*   "excess":     a request may cost more than its reservation W.
\*   "twopermits": a limit that leaves room for two permits at once,
\*                 with no leader change.
Cmax  == CASE scenario = "identity" -> 1 [] scenario = "ledger" -> 2 [] OTHER -> 3
Limit == IF scenario = "twopermits" THEN 4 ELSE 3
LeaderChanges == scenario # "twopermits"  \* scope: a leader change can happen

vars == <<scenario, epoch, pcache, st, init, payer0, tokPayer, sessPayer, revoked, intr,
          profile, alive, fwds, rows>>

Live == {r \in Runs : st[r] = "live"}
Started == {r \in Runs : st[r] # "none"}
\* The payer never depends on the initiator x (kept as an argument so a
\* re-read is visibly a re-read).
PayerFrom(prof, x) == IF prof = "team" THEN "team" ELSE "org"

TokOf(r) == IF TokenTurnBound THEN r ELSE <<0, r[2]>>

\* Tokens a caller can present. A process gets its own run's token from the
\* helper; with sandbox-wide injection every process gets the live turn's.
\* Outside the sandbox, any token may have leaked.
Holds(p) ==
  IF p = Out THEN {TokOf(r) : r \in Started}
  ELSE IF PerUserToken THEN {TokOf(p)} ELSE {TokOf(r) : r \in Live}

\* The run the proxy attributes a token to.
AttrRuns(tok) ==
  IF tok[1] # 0 THEN {tok}
  ELSE LET at == {r \in Started : r[2] = tok[2]}
           lv == at \cap Live
       IN IF lv # {} THEN lv ELSE {r \in at : \A q \in at : q[1] <= r[1]}

TokValid(p, tok, ar) ==
  /\ WorkloadBound => p # Out
  /\ ProxyEpochFence => tok[2] = pcache
  /\ tok[1] # 0 => ar \notin revoked

TokenPayer(tok, ar) == IF tok[1] # 0 THEN tokPayer[ar] ELSE sessPayer[tok[2]]

Sum(S, f(_)) ==
  LET R[T \in SUBSET S] == IF T = {} THEN 0
                           ELSE LET x == CHOOSE x \in T : TRUE IN f(x) + R[T \ {x}]
  IN R[S]

RowCost(x) == x.cost
FwdCost(f) == f.cost
Settled(a) == Sum({x \in rows : x.payer = a}, RowCost)
Held(a) == Cardinality({f \in fwds : f.payer = a /\ f.permit})
Counted(a) == Settled(a) + W * Held(a)
Spend(a) == Sum({f \in fwds : f.payer = a}, FwdCost)

Admit(a) ==
  IF Admission = "soft" THEN Settled(a) < Limit ELSE Counted(a) + W <= Limit

Key(f) == CASE LedgerKey = "forward" -> <<f.run[1], "fwd", f.id>>
            [] LedgerKey = "client"  -> <<f.run[1], "cid", f.cid>>
            [] LedgerKey = "turn"    -> <<f.run[1]>>

Insert(r) == IF \E x \in rows : x.key = r.key THEN rows ELSE rows \cup {r}

TypeOK ==
  /\ epoch \in Epochs /\ pcache \in Epochs /\ pcache <= epoch
  /\ profile \in {"team", "org"}
  /\ Cardinality(fwds) <= MaxFwd

\* After the last forward only its outcome can still change anything an
\* invariant reads: every invariant reads fwds and rows, plus init and payer0,
\* which are written once. Turn, epoch and profile steps after that point
\* change nothing checked (Settle reads them only in ctl_drop_late_usage, whose
\* violation is found before this point), so they are cut.
Open == Cardinality(fwds) < MaxFwd

Init ==
  /\ scenario \in Scenarios
  /\ epoch = 1 /\ pcache = 1
  /\ st = [r \in Runs |-> "none"]
  /\ init = [t \in Turns |-> None] /\ payer0 = [t \in Turns |-> None]
  /\ tokPayer = [r \in Runs |-> None] /\ sessPayer = [e \in Epochs |-> None]
  /\ revoked = {} /\ intr = {} /\ profile \in {"team", "org"}
  /\ alive = {} /\ fwds = {} /\ rows = {}

\* The leader starts turn t for x and fixes the payer from model_use.
StartTurn(t, x) ==
  LET r == <<t, epoch>>  py == PayerFrom(profile, x) IN
  /\ Open
  /\ Live = {} /\ init[t] = None /\ (t = 1 \/ init[1] # None)
  /\ init' = [init EXCEPT ![t] = x]
  /\ payer0' = [payer0 EXCEPT ![t] = py]
  /\ tokPayer' = [tokPayer EXCEPT ![r] = py]
  /\ sessPayer' = IF sessPayer[epoch] = None THEN [sessPayer EXCEPT ![epoch] = py] ELSE sessPayer
  /\ st' = [st EXCEPT ![r] = "live"]
  /\ alive' = alive \cup {r}
  /\ UNCHANGED <<epoch, pcache, revoked, intr, profile, fwds, rows>>

\* The new leader resumes an interrupted turn as a successor turn: a new run
\* and token, with the facts copied from the predecessor's record.
Successor(t) ==
  LET r == <<t, 2>>
      py == IF SuccessorInheritsFacts THEN payer0[t] ELSE PayerFrom(profile, init[t]) IN
  /\ Open
  /\ epoch = 2 /\ Live = {} /\ t \in intr /\ st[r] = "none"
  /\ tokPayer' = [tokPayer EXCEPT ![r] = py]
  /\ sessPayer' = IF sessPayer[2] = None THEN [sessPayer EXCEPT ![2] = py] ELSE sessPayer
  /\ st' = [st EXCEPT ![r] = "live"]
  /\ alive' = alive \cup {r}
  /\ UNCHANGED <<epoch, pcache, init, payer0, revoked, intr, profile, fwds, rows>>

\* Turn end: the token is revoked at the proxy, then the turn's user is killed.
\* Forwards already in flight keep going and settle later.
EndTurn(t) ==
  LET r == <<t, epoch>> IN
  /\ Open
  /\ r \in Live
  /\ st' = [st EXCEPT ![r] = "ended"]
  /\ revoked' = revoked \cup {r}
  /\ alive' = alive \ {r}
  /\ UNCHANGED <<epoch, pcache, init, payer0, tokPayer, sessPayer, intr, profile, fwds, rows>>

\* A new leader takes the lease. The proxy hears of it only through its cache.
Acquire ==
  /\ Open /\ LeaderChanges
  /\ epoch = 1 /\ epoch' = 2
  /\ intr' = {r[1] : r \in Live}
  /\ st' = [r \in Runs |-> IF st[r] = "live" THEN "ended" ELSE st[r]]
  /\ UNCHANGED <<pcache, init, payer0, tokPayer, sessPayer, revoked, profile, alive, fwds, rows>>

RefreshCache ==
  /\ Open
  /\ pcache # epoch /\ pcache' = epoch
  /\ UNCHANGED <<epoch, st, init, payer0, tokPayer, sessPayer, revoked, intr, profile, alive, fwds, rows>>

Kill(r) ==
  /\ Open
  /\ r \in alive /\ st[r] = "ended"
  /\ alive' = alive \ {r}
  /\ UNCHANGED <<epoch, pcache, st, init, payer0, tokPayer, sessPayer, revoked, intr, profile, fwds, rows>>

ChangeProfile ==
  /\ Open /\ ProfileChanges
  /\ profile' = IF profile = "team" THEN "org" ELSE "team"
  /\ UNCHANGED <<epoch, pcache, st, init, payer0, tokPayer, sessPayer, revoked, intr, alive, fwds, rows>>

\* A caller sends a request (cid: the agent's id; a reused cid is a retry).
\* The proxy validates the token, takes the permit, and forwards upstream.
Forward(p, cid, cost) ==
  /\ Cardinality(fwds) < MaxFwd
  /\ p = Out \/ p \in alive
  /\ \E tok \in Holds(p) : \E ar \in AttrRuns(tok) :
       LET py == IF PayerFromToken THEN TokenPayer(tok, ar)
                 ELSE PayerFrom(profile, init[ar[1]])
           id == Cardinality(fwds) + 1
           f  == [id |-> id, run |-> ar, src |-> p, cid |-> cid, payer |-> py,
                  cost |-> cost, out |-> "inflight",
                  permit |-> Admission = "reserve",
                  tokLive |-> ar \in Live /\ ar[2] = epoch,
                  stale |-> pcache < epoch]
       IN /\ TokValid(p, tok, ar)
          /\ Admit(py)
          /\ fwds' = fwds \cup {f}
          /\ rows' = IF Admission = "settle_at_forward"
                       THEN Insert([key |-> Key(f), fwd |-> id, payer |-> py, cost |-> 1])
                       ELSE rows
  /\ UNCHANGED <<epoch, pcache, st, init, payer0, tokPayer, sessPayer, revoked, intr, profile, alive>>

Upd(f, o) == (fwds \ {f}) \cup {[f EXCEPT !.out = o, !.permit = FALSE]}

\* The provider's usage arrives: the proxy writes the row and frees the permit.
Settle(f) ==
  /\ f \in fwds /\ f.out = "inflight"
  /\ fwds' = Upd(f, "settled")
  /\ rows' = IF KeepLateUsage \/ (f.run \in Live /\ f.run[2] = epoch)
               THEN Insert([key |-> Key(f), fwd |-> f.id, payer |-> f.payer,
                            cost |-> IF CountCacheWrite THEN f.cost
                                     ELSE f.cost - (IF f.cost >= 2 THEN 1 ELSE 0)])
               ELSE rows
  /\ UNCHANGED <<epoch, pcache, st, init, payer0, tokPayer, sessPayer, revoked, intr, profile, alive>>

\* No usage ever arrives (stream cut, proxy crash): the permit is forfeit and
\* the row carries the reservation W, an upper bound.
Lose(f) ==
  /\ f \in fwds /\ f.out = "inflight"
  /\ fwds' = Upd(f, "lost")
  /\ rows' = IF LostKeepsPermit
               THEN Insert([key |-> Key(f), fwd |-> f.id, payer |-> f.payer, cost |-> W])
               ELSE rows
  /\ UNCHANGED <<epoch, pcache, st, init, payer0, tokPayer, sessPayer, revoked, intr, profile, alive>>

NextStep ==
  \/ \E t \in Turns, x \in People : StartTurn(t, x)
  \/ \E t \in Turns : Successor(t) \/ EndTurn(t)
  \/ Acquire \/ RefreshCache \/ ChangeProfile
  \/ \E r \in Runs : Kill(r)
  \/ \E p \in Runs \cup {Out}, c \in Cids, k \in 1..Cmax : Forward(p, c, k)
  \/ \E f \in fwds : Settle(f)
  \/ \E f \in fwds : Lose(f)

Next == NextStep /\ UNCHANGED scenario

Spec == Init /\ [][Next]_vars

Sym == Permutations(People)

\* ---- invariants over the provider effect log and the ledger ----

\* Every forward that has an outcome has exactly one ledger row, carrying its
\* payer and its real cost (or, with no usage, an upper bound).
OneRowPerForward ==
  \A f \in fwds : f.out # "inflight" =>
    \E x \in rows : /\ x.fwd = f.id /\ x.payer = f.payer
                    /\ f.out = "settled" => x.cost = f.cost
                    /\ f.out = "lost" => x.cost >= f.cost

\* The payer of every forward is the one fixed in its turn's start record.
PayerFixedAtTurnStart == \A f \in fwds : f.payer = payer0[f.run[1]]

\* The caller is the process of the run its token belongs to.
NoForeignToken == \A f \in fwds : f.src = f.run

\* No forward rides a token whose run has ended or whose epoch is past.
NoDeadToken == \A f \in fwds : f.tokLive

\* A dead token is used only while the proxy's epoch cache is stale.
DeadTokenOnlyWhileCacheStale == \A f \in fwds : f.tokLive \/ f.stale

\* Spend on every account stays within Limit plus, for each permit that can
\* be open at once (Limit \div W of them), the excess of a forward's real
\* cost over its reservation (Cmax - W; zero when W is a true worst case).
BudgetBound ==
  \A a \in Payers : Spend(a) <= Limit + (Limit \div W) * (Cmax - W)

\* The bound without the excess term: Spend <= Limit.
BudgetWithinLimit == \A a \in Payers : Spend(a) <= Limit

\* Witness that BudgetBound is tight: some account reaches it exactly.
BudgetBoundNotReached ==
  \A a \in Payers : Spend(a) < Limit + (Limit \div W) * (Cmax - W)

\* Sanity witnesses (must be violated): the interesting effects are reachable.
NoForwardAfterEpochChange == \A f \in fwds : f.run[2] = 1
NoLateSettle == \A f \in fwds : f.out = "settled" => f.run \in Live
NoOrgFallbackCharge == \A f \in fwds : f.payer = "team"
NoTeamKeyCharge == \A f \in fwds : f.payer = "org"
NoForwardInSecondTurn == \A f \in fwds : f.run[1] = 1
NoSpendAtLimit == \A a \in Payers : Spend(a) < Limit

\* The ledger keeps one row per forward while a forward costs at most its
\* reservation. Scenario "excess" shows a lost forward's row of W is not
\* an upper bound once a request can cost more.
OneRowPerReservedForward == Cmax <= W => OneRowPerForward

\* Witness slot. It holds in the design. A witness probe replaces it with
\* a claim the model must be able to break, so a reachable state is shown
\* to be reached and the invariants above are not vacuous.
Witness == TRUE

\* Control scope. The design pages leave it TRUE. A negative control may
\* narrow it to the behaviour its counterexample needs, so that the rules
\* it does not break are still checked inside the 2,000-state cap.
ControlScope == TRUE
=============================================================================
