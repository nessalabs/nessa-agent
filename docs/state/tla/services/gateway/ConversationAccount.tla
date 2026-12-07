---------------------------- MODULE ConversationAccount ----------------------------
EXTENDS Naturals, FiniteSets

CONSTANTS None, MaxVer

RuleChecksOwner == TRUE          \* FALSE: account_for keeps a requested personal account for a group owner
RuleChecksAgent == TRUE          \* FALSE: account_for keeps a requested account of another agent
RuleChecksActive == TRUE         \* FALSE: account_for keeps a requested account that is removing or gone
TransferRebinds == TRUE          \* FALSE: an owner transfer changes the owner and leaves the account as it was
RebindRetries == TRUE            \* FALSE: a transfer's rebind is given up or refused like a switch the person asked for
IdleOnly == TRUE                 \* FALSE: a switch is accepted while a turn runs
OnePending == TRUE               \* FALSE: a second switch is written while one is still pending
StopFirst == TRUE                \* FALSE: a switch is given up while its opening may still save the handoff
AdmitChecksAccount == TRUE       \* FALSE: the one admission lets an opening start without asking about its account
ReadUsesAdmission == TRUE        \* FALSE: a read or a resume opens the chat's agent without going through the admission
EraserUsesAdmission == TRUE      \* FALSE: the eraser opens the deleted chat's account folder without going through the admission
EraserNeedsRowOnly == TRUE       \* FALSE: the eraser is admitted only while the account is signed in
GoneSettles == TRUE              \* FALSE: a deleted chat on a removed account waits for an eraser that can never run
OneLock == TRUE                  \* FALSE: a send's admission and its launch are two steps a suspension can come between
NoFallback == TRUE               \* FALSE: a turn whose account cannot run is launched on another signed-in account of the agent
PersonPicks == TRUE              \* FALSE: on a usage limit Nessa moves the chat to another signed-in account itself
SwitchCancelsScheduled == TRUE   \* FALSE: an applied switch leaves the old account's scheduled continuation in place
ForkRefusesGone == TRUE          \* FALSE: a fork whose source account the rule does not keep is made on the rule's answer
KeepWords == TRUE                \* FALSE: a refused or given-up switch opening clears the words a refused send kept
TransferWhenIdle == TRUE         \* FALSE: an owner transfer that keeps the account goes through while a turn runs or is owed

\* BEGIN account view (agent-accounts.md, "One account view, one admission rule").
\* The same lines are in AgentAccounts, ConversationAccount and
\* AgentAccountSignIn; scripts/state-docs/account-view.test.mjs checks they agree.
Presences == {"active", "removing", "gone"}
SignInPurposes == {"turn", "resume", "read", "delivery", "app", "warmup"}
Purposes == SignInPurposes \cup {"erase", "status", "logout"}
Admissible(presence, signedIn, purpose) ==
  \/ presence = "active" /\ purpose # "logout" /\ (purpose \in SignInPurposes => signedIn)
  \/ presence = "removing" /\ purpose = "logout"
\* END account view

Agents == {"g1", "g2"}
Accounts == {"a1", "a2", "b1"}
AgentOf == [a \in Accounts |-> IF a = "b1" THEN "g2" ELSE "g1"]
Personal == {"a2"}
Shared == [g \in Agents |-> IF g = "g1" THEN "a1" ELSE "b1"]
Own == [g \in Agents |-> IF g = "g1" THEN "a2" ELSE "b1"]
StartAgent == "g1"

Vers == 1..MaxVer
AccountStates == {"ready", "signedOut", "removing", "gone"}
SwitchStates == {"none", "pending", "applied", "notApplied"}
ScheduleStates == {"none", "scheduled", "cancelled", "delivered", "refused"}

VARIABLES owner, moves, agent, committed, committedVer, born, hist, target, tagent, status,
          ver, inflight, turn, runOn, warm, admitting, side, sideOn, chat, acct, sched,
          schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove

vars == <<owner, moves, agent, committed, committedVer, born, hist, target, tagent, status,
          ver, inflight, turn, runOn, warm, admitting, side, sideOn, chat, acct, sched,
          schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

Ready(a) == acct[a] = "ready"
Active(a) == acct[a] \in {"ready", "signedOut"}

DefaultOf(o, g) == IF o = "person" /\ Active(Own[g]) THEN Own[g] ELSE Shared[g]

OwnerMay(o, a) == ~RuleChecksOwner \/ o = "person" \/ a \notin Personal

AccountFor(o, g, requested) ==
  IF /\ requested # None
     /\ ~RuleChecksActive \/ Active(requested)
     /\ ~RuleChecksAgent \/ AgentOf[requested] = g
     /\ OwnerMay(o, requested)
  THEN requested
  ELSE DefaultOf(o, g)

TypeOK ==
  /\ owner \in {"person", "group"}
  /\ moves \in 0..2
  /\ agent \in Agents
  /\ committed \in Accounts
  /\ committedVer \in 0..MaxVer
  /\ born \in Accounts
  /\ hist \in 0..MaxVer
  /\ target \in [Vers -> Accounts \cup {None}]
  /\ tagent \in [Vers -> Agents \cup {None}]
  /\ status \in [Vers -> SwitchStates]
  /\ ver \in 0..MaxVer
  /\ inflight \subseteq Vers
  /\ turn \in {"idle", "running"}
  /\ runOn \in Accounts \cup {None}
  /\ warm \in BOOLEAN
  /\ admitting \in BOOLEAN
  /\ side \in {"none", "reading", "erasing"}
  /\ sideOn \in Accounts \cup {None}
  /\ chat \in {"live", "deleting", "erased"}
  /\ acct \in [Accounts -> AccountStates]
  /\ sched \in ScheduleStates
  /\ schedAcct \in Accounts \cup {None}
  /\ held \in BOOLEAN
  /\ owed \in BOOLEAN
  /\ badOpen \in BOOLEAN
  /\ badPick \in BOOLEAN
  /\ forkSrc \in Accounts \cup {None}
  /\ forkAcct \in Accounts \cup {None}
  /\ badMove \in BOOLEAN

Init ==
  /\ acct = [a \in Accounts |-> "ready"]
  /\ owner \in {"person", "group"}
  /\ moves = 0
  /\ agent = StartAgent
  /\ committed = AccountFor(owner, StartAgent, Own[StartAgent])
  /\ committedVer = 0
  /\ born = committed
  /\ hist = 0
  /\ target = [v \in Vers |-> None]
  /\ tagent = [v \in Vers |-> None]
  /\ status = [v \in Vers |-> "none"]
  /\ ver = 0
  /\ inflight = {}
  /\ turn = "idle"
  /\ runOn = None
  /\ warm = FALSE
  /\ admitting = FALSE
  /\ side = "none"
  /\ sideOn = None
  /\ chat = "live"
  /\ sched = "none"
  /\ schedAcct = None
  /\ held = FALSE
  /\ owed = FALSE
  /\ badOpen = FALSE
  /\ badPick = FALSE
  /\ forkSrc = None
  /\ forkAcct = None
  /\ badMove = FALSE

SwitchArea == ver > 0
LimitArea == sched # "none"
SideArea == side # "none" \/ chat # "live"
ForkArea == forkSrc # None
WordsArea == held \/ owed
AgentArea == agent # StartAgent \/ \E v \in Vers : tagent[v] \notin {None, StartAgent}
MoveArea == moves > 0

ControlScope ==
  /\ Cardinality({a \in Accounts : acct[a] # "ready"}) <= 1
  /\ owner = "group" /\ ~MoveArea => ~LimitArea /\ ~SideArea /\ ~ForkArea /\ ~WordsArea
  /\ MoveArea => ~LimitArea /\ ~SideArea /\ ~ForkArea /\ ~WordsArea /\ ~AgentArea
  /\ ForkArea => ~SwitchArea /\ ~LimitArea /\ ~SideArea /\ ~WordsArea
  /\ SideArea => ~SwitchArea /\ ~LimitArea /\ ~WordsArea
  /\ WordsArea => ~LimitArea /\ ver <= 1
  /\ AgentArea /\ LimitArea => ver <= 1
  /\ ~RuleChecksOwner \/ ~TransferRebinds \/ ~RebindRetries =>
       ~LimitArea /\ ~SideArea /\ ~ForkArea /\ ~WordsArea /\ ~AgentArea
  /\ ~RuleChecksAgent =>
       owner = "person" /\ ver <= 1 /\ ~MoveArea /\ ~LimitArea /\ ~SideArea /\ ~ForkArea /\ ~WordsArea
  /\ ~RuleChecksActive =>
       owner = "person" /\ ~MoveArea /\ ~LimitArea /\ ~SideArea /\ ~WordsArea /\ ~AgentArea
  /\ ~IdleOnly \/ ~OnePending \/ ~StopFirst =>
       owner = "person" /\ ~LimitArea /\ ~SideArea /\ ~ForkArea /\ ~WordsArea /\ ~AgentArea
       /\ ~MoveArea
  /\ ~AdmitChecksAccount \/ ~ReadUsesAdmission \/ ~NoFallback \/ ~OneLock =>
       owner = "person" /\ ~SwitchArea /\ ~LimitArea /\ ~ForkArea /\ ~WordsArea /\ ~MoveArea
  /\ ~PersonPicks =>
       owner = "person" /\ ver <= 1 /\ ~AgentArea /\ ~WordsArea /\ ~SideArea /\ ~ForkArea
       /\ ~MoveArea

Pending == {v \in Vers : status[v] = "pending"}
NoPending == Pending = {}
Presence(a) == IF Active(a) THEN "active" ELSE acct[a]
AdmitsFor(a, purpose) == ~AdmitChecksAccount \/ Admissible(Presence(a), Ready(a), purpose)
Admits(a) == AdmitsFor(a, "turn")
EraserAdmits(a) == AdmitsFor(a, IF EraserNeedsRowOnly THEN "erase" ELSE "turn")
Between == turn = "idle" /\ side = "none" /\ ~admitting
Quiet == chat = "live" /\ Between /\ NoPending
Leased(a) ==
  \/ turn = "running" /\ runOn = a
  \/ warm /\ committed = a
  \/ side # "none" /\ sideOn = a
  \/ \E v \in inflight : target[v] = a

LaunchOn ==
  IF Admits(committed) THEN committed
  ELSE IF ~NoFallback /\ \E a \in Accounts : AgentOf[a] = agent /\ Ready(a)
       THEN CHOOSE a \in Accounts : AgentOf[a] = agent /\ Ready(a)
       ELSE None

Ask(g, b) ==
  /\ chat = "live" /\ ver < MaxVer
  /\ ~IdleOnly \/ Between
  /\ ~OnePending \/ NoPending
  /\ ver' = ver + 1
  /\ target' = [target EXCEPT ![ver + 1] = b]
  /\ tagent' = [tagent EXCEPT ![ver + 1] = g]
  /\ status' = [status EXCEPT ![ver + 1] = "pending"]
  /\ warm' = FALSE
  /\ badPick' = (badPick \/ ~Active(b))
  /\ UNCHANGED <<agent, committed, committedVer, born, hist, inflight, turn, runOn,
                 admitting, side, sideOn, chat, acct, sched, schedAcct, held, owed,
                 badOpen, forkSrc, forkAcct>>

Switch(g, b) ==
  /\ <<g, AccountFor(owner, g, b)>> # <<agent, committed>>
  /\ Ask(g, AccountFor(owner, g, b))
  /\ UNCHANGED <<owner, moves, badMove>>

ChangeAgent(g) ==
  /\ g # agent
  /\ Ask(g, AccountFor(owner, g, None))
  /\ UNCHANGED <<owner, moves, badMove>>

TransferIdle == Between /\ ~owed /\ sched # "scheduled"

OwnerTransfer(o) ==
  /\ o # owner /\ chat = "live" /\ moves < 2 /\ NoPending
  /\ TransferWhenIdle => TransferIdle
  /\ owner' = o /\ moves' = moves + 1
  /\ badMove' = (badMove \/ ~TransferIdle)
  /\ IF TransferRebinds /\ AccountFor(o, agent, committed) # committed
       THEN Ask(agent, AccountFor(o, agent, committed))
       ELSE UNCHANGED <<agent, committed, committedVer, born, hist, target, tagent, status,
                        ver, inflight, turn, runOn, warm, admitting, side, sideOn, chat,
                        acct, sched, schedAcct, held, owed, badOpen, badPick,
                        forkSrc, forkAcct>>

Open(v) ==
  /\ status[v] = "pending" /\ v \notin inflight /\ hist # v /\ chat = "live"
  /\ Between /\ Admits(target[v])
  /\ inflight' = inflight \cup {v}
  /\ badOpen' = (badOpen \/ ~Ready(target[v]))
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, turn, runOn, warm, admitting, side, sideOn, chat, acct,
                 sched, schedAcct, held, owed, badPick, forkSrc, forkAcct, badMove>>

Land(v) ==
  /\ v \in inflight
  /\ inflight' = inflight \ {v}
  /\ hist' = v
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, target, tagent, status,
                 ver, turn, runOn, warm, admitting, side, sideOn, chat, acct, sched,
                 schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

Stop(v) ==
  /\ v \in inflight
  /\ inflight' = inflight \ {v}
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, turn, runOn, warm, admitting, side, sideOn, chat, acct,
                 sched, schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

Settle(v) ==
  /\ status[v] = "pending" /\ hist = v /\ v \notin inflight
  /\ committed' = target[v]
  /\ agent' = tagent[v]
  /\ committedVer' = v
  /\ status' = [status EXCEPT ![v] = "applied"]
  /\ sched' = IF SwitchCancelsScheduled /\ sched = "scheduled" THEN "cancelled" ELSE sched
  /\ UNCHANGED <<owner, moves, born, hist, target, tagent, ver, inflight, turn, runOn, warm,
                 admitting, side, sideOn, chat, acct, schedAcct, held, owed, badOpen,
                 badPick, forkSrc, forkAcct, badMove>>

NotApplied(v) ==
  /\ status[v] = "pending" /\ hist # v
  /\ ~RebindRetries \/ OwnerMay(owner, committed)
  /\ status' = [status EXCEPT ![v] = "notApplied"]
  /\ held' = (held /\ KeepWords)
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 ver, inflight, turn, runOn, warm, admitting, side, sideOn, chat, acct,
                 sched, schedAcct, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

OpenRefused(v) ==
  /\ status[v] = "pending" /\ v \notin inflight /\ chat = "live" /\ Between /\ ~Admits(target[v])
  /\ NotApplied(v)

GiveUp(v) ==
  /\ status[v] = "pending"
  /\ ~StopFirst \/ v \notin inflight
  /\ NotApplied(v)

Launch ==
  /\ turn' = "running" /\ runOn' = LaunchOn /\ warm' = FALSE
  /\ badOpen' = (badOpen \/ ~Ready(LaunchOn))

Send ==
  /\ OneLock /\ Quiet /\ ~held
  /\ IF LaunchOn # None
       THEN /\ Launch
            /\ UNCHANGED <<held, owed>>
       ELSE /\ held' = TRUE /\ owed' = TRUE
            /\ UNCHANGED <<turn, runOn, warm, badOpen>>
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, admitting, side, sideOn, chat, acct, sched,
                 schedAcct, badPick, forkSrc, forkAcct, badMove>>

SendAdmitted ==
  /\ ~OneLock /\ Quiet /\ ~held /\ LaunchOn = committed
  /\ admitting' = TRUE
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, warm, side, sideOn, chat, acct, sched,
                 schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

SendLaunched ==
  /\ admitting
  /\ admitting' = FALSE
  /\ turn' = "running" /\ runOn' = committed /\ warm' = FALSE
  /\ badOpen' = (badOpen \/ ~Ready(committed))
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, side, sideOn, chat, acct, sched, schedAcct, held,
                 owed, badPick, forkSrc, forkAcct, badMove>>

Resend ==
  /\ Quiet /\ held /\ LaunchOn # None
  /\ Launch
  /\ held' = FALSE /\ owed' = FALSE
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, admitting, side, sideOn, chat, acct, sched,
                 schedAcct, badPick, forkSrc, forkAcct, badMove>>

Cancel ==
  /\ held
  /\ held' = FALSE /\ owed' = FALSE
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, warm, admitting, side, sideOn, chat,
                 acct, sched, schedAcct, badOpen, badPick, forkSrc, forkAcct, badMove>>

Finish ==
  /\ turn = "running"
  /\ turn' = "idle" /\ runOn' = None /\ warm' = (committed \in Personal)
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, admitting, side, sideOn, chat, acct, sched,
                 schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

SignInRefused ==
  /\ turn = "running" /\ acct[runOn] = "signedOut"
  /\ turn' = "idle" /\ runOn' = None
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, warm, admitting, side, sideOn, chat, acct, sched,
                 schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

Limit ==
  /\ turn = "running" /\ sched # "scheduled"
  /\ turn' = "idle" /\ runOn' = None
  /\ schedAcct' = runOn
  /\ IF ~PersonPicks /\ \E a \in Accounts : AgentOf[a] = agent /\ a # runOn /\ Ready(a)
       THEN /\ committed' = CHOOSE a \in Accounts : AgentOf[a] = agent /\ a # runOn /\ Ready(a)
            /\ sched' = IF SwitchCancelsScheduled THEN "cancelled" ELSE "scheduled"
       ELSE /\ UNCHANGED committed
            /\ sched' = "scheduled"
  /\ UNCHANGED <<owner, moves, agent, committedVer, born, hist, target, tagent, status, ver,
                 inflight, warm, admitting, side, sideOn, chat, acct, held, owed, badOpen,
                 badPick, forkSrc, forkAcct, badMove>>

Deliver ==
  /\ Quiet /\ sched = "scheduled"
  /\ IF LaunchOn # None
       THEN /\ Launch
            /\ sched' = "delivered"
       ELSE /\ sched' = "refused"
            /\ UNCHANGED <<turn, runOn, warm, badOpen>>
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, admitting, side, sideOn, chat, acct, schedAcct,
                 held, owed, badPick, forkSrc, forkAcct, badMove>>

Read ==
  /\ Quiet
  /\ ~ReadUsesAdmission \/ AdmitsFor(committed, "read")
  /\ side' = "reading" /\ sideOn' = committed
  /\ badOpen' = (badOpen \/ ~Ready(committed))
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, warm, admitting, chat, acct, sched,
                 schedAcct, held, owed, badPick, forkSrc, forkAcct, badMove>>

ReadEnds ==
  /\ side = "reading"
  /\ side' = "none" /\ sideOn' = None
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, warm, admitting, chat, acct, sched,
                 schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

Delete ==
  /\ Quiet /\ inflight = {}
  /\ chat' = "deleting" /\ warm' = FALSE
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, admitting, side, sideOn, acct, sched,
                 schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

Erase ==
  /\ chat = "deleting" /\ side = "none"
  /\ ~EraserUsesAdmission \/ EraserAdmits(committed)
  /\ side' = "erasing" /\ sideOn' = committed
  /\ badOpen' = (badOpen \/ ~Active(committed))
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, warm, admitting, chat, acct, sched,
                 schedAcct, held, owed, badPick, forkSrc, forkAcct, badMove>>

Erased ==
  /\ side = "erasing"
  /\ side' = "none" /\ sideOn' = None /\ chat' = "erased"
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, warm, admitting, acct, sched,
                 schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

ErasedWithAccount ==
  /\ GoneSettles
  /\ chat = "deleting" /\ side = "none" /\ acct[committed] = "gone"
  /\ chat' = "erased"
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, warm, admitting, side, sideOn, acct,
                 sched, schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

Fork ==
  /\ chat = "live" /\ forkSrc = None
  /\ forkSrc' = committed
  /\ forkAcct' = IF AccountFor(owner, agent, committed) = committed THEN committed
                 ELSE IF ForkRefusesGone THEN None ELSE AccountFor(owner, agent, committed)
  /\ badPick' = (badPick \/ (forkAcct' # None /\ ~Active(forkAcct')))
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, warm, admitting, side, sideOn, chat,
                 acct, sched, schedAcct, held, owed, badOpen, badMove>>

SignOut(a) ==
  /\ acct[a] = "ready"
  /\ acct' = [acct EXCEPT ![a] = "signedOut"]
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, warm, admitting, side, sideOn, chat,
                 sched, schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

SignIn(a) ==
  /\ acct[a] = "signedOut"
  /\ acct' = [acct EXCEPT ![a] = "ready"]
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, warm, admitting, side, sideOn, chat,
                 sched, schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

Remove(a) ==
  /\ a \in Personal /\ Active(a)
  /\ acct' = [acct EXCEPT ![a] = "removing"]
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, warm, admitting, side, sideOn, chat,
                 sched, schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

Suspend(a) ==
  /\ acct[a] = "removing" /\ warm /\ committed = a /\ turn = "idle"
  /\ warm' = FALSE
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, admitting, side, sideOn, chat, acct,
                 sched, schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

Removed(a) ==
  /\ acct[a] = "removing" /\ ~Leased(a)
  /\ acct' = [acct EXCEPT ![a] = "gone"]
  /\ UNCHANGED <<owner, moves, agent, committed, committedVer, born, hist, target, tagent,
                 status, ver, inflight, turn, runOn, warm, admitting, side, sideOn, chat,
                 sched, schedAcct, held, owed, badOpen, badPick, forkSrc, forkAcct, badMove>>

Next ==
  \/ Send \/ SendAdmitted \/ SendLaunched \/ Resend \/ Cancel \/ Finish \/ SignInRefused
  \/ Limit \/ Deliver \/ Read \/ ReadEnds \/ Delete \/ Erase \/ Erased \/ ErasedWithAccount
  \/ Fork
  \/ \E g \in Agents, b \in Accounts : Switch(g, b)
  \/ \E g \in Agents : ChangeAgent(g)
  \/ \E o \in {"person", "group"} : OwnerTransfer(o)
  \/ \E v \in Vers : Open(v) \/ Land(v) \/ Stop(v) \/ Settle(v) \/ OpenRefused(v) \/ GiveUp(v)
  \/ \E a \in Accounts : SignOut(a) \/ SignIn(a) \/ Remove(a) \/ Suspend(a) \/ Removed(a)

Spec == Init /\ [][Next]_vars

TurnRunsOnCommittedAccount ==
  turn = "running" => runOn = committed

OpensOnlyWhenAdmitted ==
  ~badOpen

NoLeaseOnGoneAccount ==
  \A a \in Accounts : Leased(a) => acct[a] # "gone"

SwitchOnlyBetweenTurns ==
  ~NoPending => turn = "idle"

AtMostOnePending ==
  Cardinality(Pending) <= 1

AccountAgreesWithHistory ==
  NoPending /\ inflight = {} =>
    IF hist = 0 THEN committed = born /\ agent = StartAgent
    ELSE committed = target[hist] /\ agent = tagent[hist]

OnlyJournalChangesAccount ==
  committed = IF committedVer = 0 THEN born ELSE target[committedVer]

AccountOfChatAgent ==
  AgentOf[committed] = agent

AccountOwnedByChatOwner ==
  owner = "group" =>
    /\ \A v \in Pending : target[v] \notin Personal
    /\ committed \in Personal => ~NoPending

RulePicksActiveAccount ==
  ~badPick

ScheduledFollowsAccount ==
  sched = "scheduled" => committed = schedAcct

TransferOnlyWhenIdle ==
  ~badMove

ForkKeepsSourceAccount ==
  forkAcct # None => forkAcct = forkSrc

WordsKeptUntilSentOrCancelled ==
  owed => held

\* A safety stand-in for "a deleted chat is always erased in the end": while
\* no eraser runs, the eraser can be admitted, the removed account's erasure
\* can settle, or a removal that holds no lease can complete. None of these
\* waits for a sign-in.
DeletionNeverStuck ==
  chat = "deleting" /\ side = "none" =>
    ENABLED (Erase \/ ErasedWithAccount \/ Removed(committed))

Witness == TRUE
=============================================================================
