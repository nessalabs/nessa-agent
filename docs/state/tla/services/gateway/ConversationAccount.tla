---------------------------- MODULE ConversationAccount ----------------------------
EXTENDS Naturals, FiniteSets

CONSTANTS None, MaxVer

IdleOnly == TRUE                 \* FALSE: a switch is accepted while a turn runs
OnePending == TRUE               \* FALSE: a second switch is written while one is still pending
CheckVersion == TRUE             \* FALSE: an opening's answer settles whatever switch is pending, whatever version it names
AdmitChecksAccount == TRUE       \* FALSE: the one admission lets an opening start without asking whether its account is there and signed in
ReadUsesAdmission == TRUE        \* FALSE: a read or a resume opens the chat's agent without going through the admission
EraserUsesAdmission == TRUE      \* FALSE: the eraser opens the deleted chat's account folder without going through the admission
Fallback == FALSE                \* TRUE: a turn whose account cannot run is launched on another signed-in account of the agent
PersonPicks == TRUE              \* FALSE: on a usage limit Nessa moves the chat to another signed-in account itself
SwitchCancelsScheduled == TRUE   \* FALSE: an applied switch leaves the old account's scheduled continuation in place
FollowsAgent == TRUE             \* FALSE: a change of agent keeps the old agent's account
OwnerCheck == TRUE               \* FALSE: a group chat may be switched to, or resolve to, a person's own account
ForkRefusesGone == TRUE          \* FALSE: a fork of a chat whose account is gone is made on the default account instead
KeepWords == TRUE                \* FALSE: a refused or given-up switch opening clears the words a refused send kept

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

VARIABLES owner, agent, committed, committedVer, handoffVer, target, tagent, status,
          ver, inflight, turn, runOn, side, sideOn, chat, acct, sched, schedAcct,
          held, owed, badOpen, forkSrc, forkAcct

vars == <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
          ver, inflight, turn, runOn, side, sideOn, chat, acct, sched, schedAcct,
          held, owed, badOpen, forkSrc, forkAcct>>

DefaultFor(g) == IF owner = "person" THEN Own[g] ELSE Shared[g]

TypeOK ==
  /\ owner \in {"person", "group"}
  /\ agent \in Agents
  /\ committed \in Accounts
  /\ committedVer \in 0..MaxVer
  /\ handoffVer \in 0..MaxVer
  /\ target \in [Vers -> Accounts \cup {None}]
  /\ tagent \in [Vers -> Agents \cup {None}]
  /\ status \in [Vers -> SwitchStates]
  /\ ver \in 0..MaxVer
  /\ inflight \subseteq Vers
  /\ turn \in {"idle", "running"}
  /\ runOn \in Accounts \cup {None}
  /\ side \in {"none", "reading", "erasing"}
  /\ sideOn \in Accounts \cup {None}
  /\ chat \in {"live", "deleting", "erased"}
  /\ acct \in [Accounts -> AccountStates]
  /\ sched \in ScheduleStates
  /\ schedAcct \in Accounts \cup {None}
  /\ held \in BOOLEAN
  /\ owed \in BOOLEAN
  /\ badOpen \in BOOLEAN
  /\ forkSrc \in Accounts \cup {None}
  /\ forkAcct \in Accounts \cup {None}

Init ==
  /\ owner \in {"person", "group"}
  /\ agent = StartAgent
  /\ committed = DefaultFor(StartAgent)
  /\ committedVer = 0
  /\ handoffVer = 0
  /\ target = [v \in Vers |-> None]
  /\ tagent = [v \in Vers |-> None]
  /\ status = [v \in Vers |-> "none"]
  /\ ver = 0
  /\ inflight = {}
  /\ turn = "idle"
  /\ runOn = None
  /\ side = "none"
  /\ sideOn = None
  /\ chat = "live"
  /\ acct = [a \in Accounts |-> "ready"]
  /\ sched = "none"
  /\ schedAcct = None
  /\ held = FALSE
  /\ owed = FALSE
  /\ badOpen = FALSE
  /\ forkSrc = None
  /\ forkAcct = None

SwitchArea == ver > 0
LimitArea == sched # "none"
SideArea == side # "none" \/ chat # "live"
ForkArea == forkSrc # None
WordsArea == held \/ owed
AgentArea == agent # StartAgent \/ \E v \in Vers : tagent[v] \notin {None, StartAgent}

ControlScope ==
  /\ Cardinality({a \in Accounts : acct[a] # "ready"}) <= 1
  /\ owner = "group" => ver <= 1 /\ ~LimitArea /\ ~SideArea /\ ~ForkArea /\ ~WordsArea
  /\ ForkArea => ~SwitchArea /\ ~LimitArea /\ ~SideArea /\ ~WordsArea
  /\ SideArea => ~SwitchArea /\ ~LimitArea /\ ~WordsArea
  /\ WordsArea => ~LimitArea /\ ver <= 1
  /\ AgentArea => ~LimitArea /\ ~WordsArea
  /\ ~OnePending \/ ~CheckVersion =>
       owner = "person" /\ ~LimitArea /\ ~SideArea /\ ~ForkArea /\ ~WordsArea /\ ~AgentArea
  /\ ~AdmitChecksAccount \/ ~ReadUsesAdmission \/ Fallback =>
       owner = "person" /\ ~SwitchArea /\ ~LimitArea /\ ~ForkArea /\ ~WordsArea
  /\ ~PersonPicks =>
       owner = "person" /\ ver <= 1 /\ ~AgentArea /\ ~WordsArea /\ ~SideArea /\ ~ForkArea

Pending == {v \in Vers : status[v] = "pending"}
NoPending == Pending = {}
Ready(a) == acct[a] = "ready"
There(a) == acct[a] \in {"ready", "signedOut"}
Admits(a) == ~AdmitChecksAccount \/ Ready(a)
Quiet == chat = "live" /\ turn = "idle" /\ side = "none" /\ NoPending
Leased(a) ==
  \/ turn = "running" /\ runOn = a
  \/ side # "none" /\ sideOn = a
  \/ \E v \in inflight : target[v] = a

LaunchOn ==
  IF Admits(committed) THEN committed
  ELSE IF Fallback /\ \E a \in Accounts : AgentOf[a] = agent /\ Ready(a)
       THEN CHOOSE a \in Accounts : AgentOf[a] = agent /\ Ready(a)
       ELSE None

Ask(g, b) ==
  /\ chat = "live" /\ ver < MaxVer /\ b # None
  /\ ~IdleOnly \/ (turn = "idle" /\ side = "none")
  /\ ~OnePending \/ NoPending
  /\ ver' = ver + 1
  /\ target' = [target EXCEPT ![ver + 1] = b]
  /\ tagent' = [tagent EXCEPT ![ver + 1] = g]
  /\ status' = [status EXCEPT ![ver + 1] = "pending"]
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, inflight, turn, runOn,
                 side, sideOn, chat, acct, sched, schedAcct, held, owed, badOpen,
                 forkSrc, forkAcct>>

Switch(b) ==
  /\ AgentOf[b] = agent /\ b # committed
  /\ ~OwnerCheck \/ owner = "person" \/ b \notin Personal
  /\ Ask(agent, b)

ChangeAgent(g) ==
  /\ g # agent
  /\ Ask(g, IF ~FollowsAgent THEN committed
               ELSE IF OwnerCheck THEN DefaultFor(g) ELSE Own[g])

Open(v) ==
  /\ status[v] = "pending" /\ v \notin inflight /\ chat = "live"
  /\ turn = "idle" /\ side = "none" /\ Admits(target[v])
  /\ inflight' = inflight \cup {v}
  /\ badOpen' = (badOpen \/ ~Ready(target[v]))
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, turn, runOn, side, sideOn, chat, acct, sched, schedAcct,
                 held, owed, forkSrc, forkAcct>>

NotApplied(v) ==
  /\ status' = [status EXCEPT ![v] = "notApplied"]
  /\ held' = (held /\ KeepWords)
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, ver,
                 inflight, turn, runOn, side, sideOn, chat, acct, sched, schedAcct,
                 owed, badOpen, forkSrc, forkAcct>>

OpenRefused(v) ==
  /\ status[v] = "pending" /\ v \notin inflight /\ chat = "live"
  /\ turn = "idle" /\ side = "none" /\ ~Admits(target[v])
  /\ NotApplied(v)

GiveUp(v) ==
  /\ status[v] = "pending" /\ v \in inflight
  /\ NotApplied(v)

Commit(p) ==
  /\ committed' = target[p]
  /\ agent' = tagent[p]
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
         THEN UNCHANGED <<handoffVer, committed, agent, committedVer, status, sched>>
         ELSE /\ handoffVer' = v
              /\ IF NoPending
                   THEN UNCHANGED <<committed, agent, committedVer, status, sched>>
                   ELSE Commit(CHOOSE p \in Pending : TRUE)
  /\ UNCHANGED <<owner, target, tagent, ver, turn, runOn, side, sideOn, chat, acct,
                 schedAcct, held, owed, badOpen, forkSrc, forkAcct>>

Exit(v) ==
  /\ v \in inflight /\ status[v] # "pending"
  /\ inflight' = inflight \ {v}
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, turn, runOn, side, sideOn, chat, acct, sched, schedAcct,
                 held, owed, badOpen, forkSrc, forkAcct>>

Launch ==
  /\ turn' = "running" /\ runOn' = LaunchOn
  /\ badOpen' = (badOpen \/ ~Ready(LaunchOn))

Send ==
  /\ Quiet /\ ~held
  /\ IF LaunchOn # None
       THEN /\ Launch
            /\ UNCHANGED <<held, owed>>
       ELSE /\ held' = TRUE /\ owed' = TRUE
            /\ UNCHANGED <<turn, runOn, badOpen>>
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, side, sideOn, chat, acct, sched, schedAcct,
                 forkSrc, forkAcct>>

Resend ==
  /\ Quiet /\ held /\ LaunchOn # None
  /\ Launch
  /\ held' = FALSE /\ owed' = FALSE
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, side, sideOn, chat, acct, sched, schedAcct,
                 forkSrc, forkAcct>>

Cancel ==
  /\ held
  /\ held' = FALSE /\ owed' = FALSE
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, turn, runOn, side, sideOn, chat, acct, sched, schedAcct,
                 badOpen, forkSrc, forkAcct>>

Finish ==
  /\ turn = "running"
  /\ turn' = "idle" /\ runOn' = None
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, side, sideOn, chat, acct, sched, schedAcct, held,
                 owed, badOpen, forkSrc, forkAcct>>

SignInRefused ==
  /\ turn = "running" /\ acct[runOn] = "signedOut"
  /\ turn' = "idle" /\ runOn' = None
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, side, sideOn, chat, acct, sched, schedAcct, held,
                 owed, badOpen, forkSrc, forkAcct>>

Limit ==
  /\ turn = "running" /\ sched # "scheduled"
  /\ turn' = "idle" /\ runOn' = None
  /\ schedAcct' = runOn
  /\ IF ~PersonPicks /\ \E a \in Accounts : AgentOf[a] = agent /\ a # runOn /\ Ready(a)
       THEN /\ committed' = CHOOSE a \in Accounts : AgentOf[a] = agent /\ a # runOn /\ Ready(a)
            /\ sched' = IF SwitchCancelsScheduled THEN "cancelled" ELSE "scheduled"
       ELSE /\ UNCHANGED committed
            /\ sched' = "scheduled"
  /\ UNCHANGED <<owner, agent, committedVer, handoffVer, target, tagent, status, ver,
                 inflight, side, sideOn, chat, acct, held, owed, badOpen,
                 forkSrc, forkAcct>>

Deliver ==
  /\ Quiet /\ sched = "scheduled"
  /\ IF LaunchOn # None
       THEN /\ Launch
            /\ sched' = "delivered"
       ELSE /\ sched' = "refused"
            /\ UNCHANGED <<turn, runOn, badOpen>>
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, side, sideOn, chat, acct, schedAcct, held, owed,
                 forkSrc, forkAcct>>

Read ==
  /\ Quiet
  /\ ~ReadUsesAdmission \/ Admits(committed)
  /\ side' = "reading" /\ sideOn' = committed
  /\ badOpen' = (badOpen \/ ~Ready(committed))
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, turn, runOn, chat, acct, sched, schedAcct, held,
                 owed, forkSrc, forkAcct>>

ReadEnds ==
  /\ side = "reading"
  /\ side' = "none" /\ sideOn' = None
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, turn, runOn, chat, acct, sched, schedAcct, held,
                 owed, badOpen, forkSrc, forkAcct>>

Delete ==
  /\ Quiet /\ inflight = {}
  /\ chat' = "deleting"
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, turn, runOn, side, sideOn, acct, sched, schedAcct,
                 held, owed, badOpen, forkSrc, forkAcct>>

Erase ==
  /\ chat = "deleting" /\ side = "none"
  /\ ~EraserUsesAdmission \/ Admits(committed)
  /\ side' = "erasing" /\ sideOn' = committed
  /\ badOpen' = (badOpen \/ ~Ready(committed))
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, turn, runOn, chat, acct, sched, schedAcct, held,
                 owed, forkSrc, forkAcct>>

Erased ==
  /\ side = "erasing"
  /\ side' = "none" /\ sideOn' = None /\ chat' = "erased"
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, turn, runOn, acct, sched, schedAcct, held, owed,
                 badOpen, forkSrc, forkAcct>>

Fork ==
  /\ chat = "live" /\ forkSrc = None
  /\ forkSrc' = committed
  /\ forkAcct' = IF There(committed) THEN committed
                 ELSE IF ForkRefusesGone THEN None ELSE Shared[agent]
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, turn, runOn, side, sideOn, chat, acct, sched, schedAcct,
                 held, owed, badOpen>>

SignOut(a) ==
  /\ acct[a] = "ready"
  /\ acct' = [acct EXCEPT ![a] = "signedOut"]
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, turn, runOn, side, sideOn, chat, sched, schedAcct,
                 held, owed, badOpen, forkSrc, forkAcct>>

SignIn(a) ==
  /\ acct[a] = "signedOut"
  /\ acct' = [acct EXCEPT ![a] = "ready"]
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, turn, runOn, side, sideOn, chat, sched, schedAcct,
                 held, owed, badOpen, forkSrc, forkAcct>>

Remove(a) ==
  /\ a \in Personal /\ There(a)
  /\ acct' = [acct EXCEPT ![a] = "removing"]
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, turn, runOn, side, sideOn, chat, sched, schedAcct,
                 held, owed, badOpen, forkSrc, forkAcct>>

Removed(a) ==
  /\ acct[a] = "removing" /\ ~Leased(a)
  /\ acct' = [acct EXCEPT ![a] = "gone"]
  /\ UNCHANGED <<owner, agent, committed, committedVer, handoffVer, target, tagent, status,
                 ver, inflight, turn, runOn, side, sideOn, chat, sched, schedAcct,
                 held, owed, badOpen, forkSrc, forkAcct>>

Next ==
  \/ Send \/ Resend \/ Cancel \/ Finish \/ SignInRefused \/ Limit \/ Deliver
  \/ Read \/ ReadEnds \/ Delete \/ Erase \/ Erased \/ Fork
  \/ \E b \in Accounts : Switch(b)
  \/ \E g \in Agents : ChangeAgent(g)
  \/ \E v \in Vers : Open(v) \/ OpenRefused(v) \/ GiveUp(v) \/ Answer(v) \/ Exit(v)
  \/ \E a \in Accounts : SignOut(a) \/ SignIn(a) \/ Remove(a) \/ Removed(a)

Spec == Init /\ [][Next]_vars

TurnRunsOnCommittedAccount ==
  turn = "running" => runOn = committed

OpensOnlyOnReadyAccount ==
  ~badOpen

NoLeaseOnGoneAccount ==
  \A a \in Accounts : Leased(a) => acct[a] # "gone"

SwitchOnlyBetweenTurns ==
  ~NoPending => turn = "idle"

AtMostOnePending ==
  Cardinality(Pending) <= 1

StaleAnswerDropped ==
  handoffVer = committedVer

OnlyPersonChangesAccount ==
  committed = IF committedVer = 0 THEN DefaultFor(StartAgent) ELSE target[committedVer]

AccountOfChatAgent ==
  AgentOf[committed] = agent

AccountOwnedByChatOwner ==
  owner = "group" =>
    /\ committed \notin Personal
    /\ \A v \in Pending : target[v] \notin Personal

ScheduledFollowsAccount ==
  sched = "scheduled" => committed = schedAcct

ForkKeepsSourceAccount ==
  forkAcct # None => forkAcct = forkSrc

WordsKeptUntilSentOrCancelled ==
  owed => held

Witness == TRUE
=============================================================================
