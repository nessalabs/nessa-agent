---------------------------- MODULE ConversationAccount ----------------------------
EXTENDS Naturals, FiniteSets

CONSTANTS Accounts, Start, None, MaxVer

IdleOnly == TRUE                 \* FALSE: a switch is accepted while a turn runs
OnePending == TRUE               \* FALSE: a second switch is written while one is still pending
CheckVersion == TRUE             \* FALSE: an opening's answer settles whatever switch is pending, whatever version it names
AdmitChecksAccount == TRUE       \* FALSE: a turn launches without asking whether its account is there and signed in
Fallback == FALSE                \* TRUE: a turn whose account cannot run is launched on another signed-in account
PersonPicks == TRUE              \* FALSE: on a usage limit Nessa moves the chat to another signed-in account itself
SwitchCancelsScheduled == TRUE   \* FALSE: an applied switch leaves the old account's scheduled continuation in place

Vers == 1..MaxVer
AccountStates == {"ready", "signedOut", "gone"}
SwitchStates == {"none", "pending", "applied", "notApplied"}
ScheduleStates == {"none", "scheduled", "cancelled", "delivered", "refused"}

VARIABLES committed, committedVer, handoffVer, target, status, ver, inflight,
          turn, runOn, acct, sched, schedAcct, delivOn, blocked, resend

vars == <<committed, committedVer, handoffVer, target, status, ver, inflight,
          turn, runOn, acct, sched, schedAcct, delivOn, blocked, resend>>

TypeOK ==
  /\ committed \in Accounts
  /\ committedVer \in 0..MaxVer
  /\ handoffVer \in 0..MaxVer
  /\ target \in [Vers -> Accounts \cup {None}]
  /\ status \in [Vers -> SwitchStates]
  /\ ver \in 0..MaxVer
  /\ inflight \subseteq Vers
  /\ turn \in {"idle", "running"}
  /\ runOn \in Accounts \cup {None}
  /\ acct \in [Accounts -> AccountStates]
  /\ sched \in ScheduleStates
  /\ schedAcct \in Accounts \cup {None}
  /\ delivOn \in Accounts \cup {None}
  /\ blocked \in BOOLEAN
  /\ resend \in BOOLEAN

Init ==
  /\ committed = Start
  /\ committedVer = 0
  /\ handoffVer = 0
  /\ target = [v \in Vers |-> None]
  /\ status = [v \in Vers |-> "none"]
  /\ ver = 0
  /\ inflight = {}
  /\ turn = "idle"
  /\ runOn = None
  /\ acct = [a \in Accounts |-> "ready"]
  /\ sched = "none"
  /\ schedAcct = None
  /\ delivOn = None
  /\ blocked = FALSE
  /\ resend = FALSE

ControlScope == Cardinality({a \in Accounts : acct[a] # "ready"}) <= 1

Pending == {v \in Vers : status[v] = "pending"}
NoPending == Pending = {}
Ready(a) == acct[a] = "ready"
Admits(a) == ~AdmitChecksAccount \/ Ready(a)
Leased(a) == (turn = "running" /\ runOn = a) \/ \E v \in inflight : target[v] = a

LaunchOn ==
  IF Admits(committed) THEN committed
  ELSE IF Fallback /\ \E a \in Accounts : Ready(a)
       THEN CHOOSE a \in Accounts : Ready(a)
       ELSE None

Ask(b) ==
  /\ ver < MaxVer /\ b # committed
  /\ ~IdleOnly \/ turn = "idle"
  /\ ~OnePending \/ NoPending
  /\ ver' = ver + 1
  /\ target' = [target EXCEPT ![ver + 1] = b]
  /\ status' = [status EXCEPT ![ver + 1] = "pending"]

Switch(b) ==
  /\ Ask(b)
  /\ UNCHANGED <<committed, committedVer, handoffVer, inflight, turn, runOn, acct, sched, schedAcct, delivOn, blocked, resend>>

ContinueWith(b) ==
  /\ blocked /\ turn = "idle" /\ Ready(b)
  /\ Ask(b)
  /\ resend' = TRUE
  /\ UNCHANGED <<committed, committedVer, handoffVer, inflight, turn, runOn, acct, sched, schedAcct, delivOn, blocked>>

Open(v) ==
  /\ status[v] = "pending" /\ v \notin inflight /\ turn = "idle" /\ Admits(target[v])
  /\ inflight' = inflight \cup {v}
  /\ UNCHANGED <<committed, committedVer, handoffVer, target, status, ver, turn, runOn, acct, sched, schedAcct, delivOn, blocked, resend>>

OpenRefused(v) ==
  /\ status[v] = "pending" /\ v \notin inflight /\ turn = "idle" /\ ~Admits(target[v])
  /\ status' = [status EXCEPT ![v] = "notApplied"]
  /\ resend' = FALSE
  /\ UNCHANGED <<committed, committedVer, handoffVer, target, ver, inflight, turn, runOn, acct, sched, schedAcct, delivOn, blocked>>

GiveUp(v) ==
  /\ status[v] = "pending" /\ v \in inflight
  /\ status' = [status EXCEPT ![v] = "notApplied"]
  /\ resend' = FALSE
  /\ UNCHANGED <<committed, committedVer, handoffVer, target, ver, inflight, turn, runOn, acct, sched, schedAcct, delivOn, blocked>>

Commit(p) ==
  /\ committed' = target[p]
  /\ committedVer' = p
  /\ status' = [status EXCEPT ![p] = "applied"]
  /\ sched' = IF SwitchCancelsScheduled /\ sched = "scheduled" THEN "cancelled" ELSE sched

Answer(v) ==
  /\ v \in inflight
  /\ inflight' = inflight \ {v}
  /\ IF status[v] = "pending"
       THEN /\ handoffVer' = v
            /\ Commit(v)
       ELSE IF CheckVersion
         THEN UNCHANGED <<handoffVer, committed, committedVer, status, sched>>
         ELSE /\ handoffVer' = v
              /\ IF NoPending
                   THEN UNCHANGED <<committed, committedVer, status, sched>>
                   ELSE Commit(CHOOSE p \in Pending : TRUE)
  /\ UNCHANGED <<target, ver, turn, runOn, acct, schedAcct, delivOn, blocked, resend>>

Send ==
  /\ turn = "idle" /\ NoPending /\ ~resend
  /\ IF LaunchOn # None
       THEN /\ turn' = "running" /\ runOn' = LaunchOn
            /\ blocked' = FALSE
       ELSE UNCHANGED <<turn, runOn, blocked>>
  /\ UNCHANGED <<committed, committedVer, handoffVer, target, status, ver, inflight, acct, sched, schedAcct, delivOn, resend>>

Resend ==
  /\ resend /\ turn = "idle" /\ NoPending
  /\ resend' = FALSE
  /\ IF LaunchOn # None
       THEN /\ turn' = "running" /\ runOn' = LaunchOn
            /\ blocked' = FALSE
       ELSE UNCHANGED <<turn, runOn, blocked>>
  /\ UNCHANGED <<committed, committedVer, handoffVer, target, status, ver, inflight, acct, sched, schedAcct, delivOn>>

Finish ==
  /\ turn = "running"
  /\ turn' = "idle" /\ runOn' = None
  /\ UNCHANGED <<committed, committedVer, handoffVer, target, status, ver, inflight, acct, sched, schedAcct, delivOn, blocked, resend>>

Limit ==
  /\ turn = "running" /\ sched = "none"
  /\ turn' = "idle" /\ runOn' = None
  /\ blocked' = TRUE
  /\ schedAcct' = runOn
  /\ IF ~PersonPicks /\ \E a \in Accounts : a # runOn /\ Ready(a)
       THEN /\ committed' = CHOOSE a \in Accounts : a # runOn /\ Ready(a)
            /\ sched' = IF SwitchCancelsScheduled THEN "cancelled" ELSE "scheduled"
       ELSE /\ UNCHANGED committed
            /\ sched' = "scheduled"
  /\ UNCHANGED <<committedVer, handoffVer, target, status, ver, inflight, acct, delivOn, resend>>

Deliver ==
  /\ sched = "scheduled" /\ turn = "idle" /\ NoPending
  /\ IF LaunchOn # None
       THEN /\ turn' = "running" /\ runOn' = LaunchOn
            /\ sched' = "delivered" /\ delivOn' = LaunchOn
            /\ blocked' = FALSE
       ELSE /\ sched' = "refused"
            /\ UNCHANGED <<turn, runOn, delivOn, blocked>>
  /\ UNCHANGED <<committed, committedVer, handoffVer, target, status, ver, inflight, acct, schedAcct, resend>>

SignOut(a) ==
  /\ acct[a] = "ready"
  /\ acct' = [acct EXCEPT ![a] = "signedOut"]
  /\ IF turn = "running" /\ runOn = a
       THEN turn' = "idle" /\ runOn' = None
       ELSE UNCHANGED <<turn, runOn>>
  /\ UNCHANGED <<committed, committedVer, handoffVer, target, status, ver, inflight, sched, schedAcct, delivOn, blocked, resend>>

SignIn(a) ==
  /\ acct[a] = "signedOut"
  /\ acct' = [acct EXCEPT ![a] = "ready"]
  /\ UNCHANGED <<committed, committedVer, handoffVer, target, status, ver, inflight, turn, runOn, sched, schedAcct, delivOn, blocked, resend>>

Remove(a) ==
  /\ acct[a] \in {"ready", "signedOut"} /\ ~Leased(a)
  /\ acct' = [acct EXCEPT ![a] = "gone"]
  /\ UNCHANGED <<committed, committedVer, handoffVer, target, status, ver, inflight, turn, runOn, sched, schedAcct, delivOn, blocked, resend>>

Next ==
  \/ Send \/ Resend \/ Finish \/ Limit \/ Deliver
  \/ \E b \in Accounts : Switch(b) \/ ContinueWith(b)
  \/ \E v \in Vers : Open(v) \/ OpenRefused(v) \/ GiveUp(v) \/ Answer(v)
  \/ \E a \in Accounts : SignOut(a) \/ SignIn(a) \/ Remove(a)

Spec == Init /\ [][Next]_vars

TurnRunsOnCommittedAccount ==
  turn = "running" => runOn = committed

NeverRunsUnavailable ==
  turn = "running" => Ready(runOn)

SwitchOnlyBetweenTurns ==
  ~NoPending => turn = "idle"

AtMostOnePending ==
  Cardinality(Pending) <= 1

StaleAnswerDropped ==
  handoffVer = committedVer

OnlyPersonChangesAccount ==
  committed = IF committedVer = 0 THEN Start ELSE target[committedVer]

ScheduledFollowsAccount ==
  /\ sched = "scheduled" => committed = schedAcct
  /\ sched = "delivered" => delivOn = schedAcct

Witness == TRUE
=============================================================================
