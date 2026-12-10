------------------------- MODULE AgentRuntimeUpdate -------------------------
\* DEFERRED (contract C8): alpha runs no vendor updater. This model is
\* kept as the design for a later phase that would run only the vendor's own
\* self-update on a native user install. Nothing here is built now.
\* agents.updateRuntime for one agent with two conversations and one request
\* id that may be delivered twice. The worker raises the agent's fence, parks
\* idle conversations, refuses while a turn still runs, runs one typed
\* updater, waits for the resolver's re-probe, writes the terminal journal
\* record (the audit), lowers the fence and answers every waiter still there.
\* One setExecutablePath may arrive at any time; the gateway may restart once.
\* The published status and its generations are AgentRuntimeStatus's model.
EXTENDS Naturals, TLC

CONSTANTS C1, C2

Fence == TRUE             \* FALSE: an opening ignores the fence
DedupJournal == TRUE      \* FALSE: a restart leaves "started", and a request whose record says started with no worker runs again
LowerAlways == TRUE       \* FALSE: the fence is lowered only when the updater succeeded
AuditFirst == TRUE        \* FALSE: the waiters are answered before the terminal record is written
StartSweep == TRUE        \* FALSE: the start serves before ending an updater an older run left running
JournalAfterDrain == TRUE \* FALSE: the started record is written at admission, before the drain can refuse
PathSlot == TRUE          \* FALSE: setExecutablePath does not wait for the agent's maintenance slot
AnswerFromJournal == TRUE \* FALSE: a duplicate after the end is answered from what is installed now
ParkIdleOnly == TRUE      \* FALSE: the drain also parks a chat whose turn is still running

Convs == {C1, C2}
Paths == {"A", "B"}
ConvStates == {"Parked", "Idle", "Busy"}
Phases == {"Idle", "Draining", "Updating", "Reprobing", "Settling", "Auditing"}
Active == Phases \ {"Idle"}
UpdaterOutcomes == {"ok", "fail", "timeout"}
Terminal == UpdaterOutcomes \cup {"interrupted"}
Journal == {"none", "started"} \cup Terminal
Replies == UpdaterOutcomes \cup {"in_use", "not_confirmed", "interrupted"}

VARIABLES conv, phase, fenced, updater, outcome, target, path, ver,
          journal, runs, arrivals, waiters, replies,
          crashes, starting, auditFails, pathSets, dirtyRefusal, turnEnded

vars == <<conv, phase, fenced, updater, outcome, target, path, ver,
          journal, runs, arrivals, waiters, replies,
          crashes, starting, auditFails, pathSets, dirtyRefusal, turnEnded>>

TypeOK ==
  /\ conv \in [Convs -> ConvStates]
  /\ phase \in Phases
  /\ fenced \in BOOLEAN
  /\ updater \in {"None", "Running"}
  /\ outcome \in UpdaterOutcomes \cup {"none"}
  /\ target \in Paths
  /\ path \in Paths
  /\ ver \in [Paths -> 0..1]
  /\ journal \in Journal
  /\ runs \in 0..2
  /\ arrivals \in 0..2
  /\ waiters \in 0..2
  /\ replies \subseteq Replies
  /\ crashes \in 0..1
  /\ starting \in BOOLEAN
  /\ auditFails \in 0..1
  /\ pathSets \in 0..1
  /\ dirtyRefusal \in BOOLEAN

Init ==
  /\ conv = [c \in Convs |-> "Parked"]
  /\ phase = "Idle"
  /\ fenced = FALSE
  /\ updater = "None"
  /\ outcome = "none"
  /\ target = "A"
  /\ path = "A"
  /\ ver = [p \in Paths |-> IF p = "A" THEN 0 ELSE 1]
  /\ journal = "none"
  /\ runs = 0
  /\ arrivals = 0
  /\ waiters = 0
  /\ replies = {}
  /\ crashes = 0
  /\ starting = FALSE
  /\ auditFails = 0
  /\ pathSets = 0
  /\ dirtyRefusal = FALSE
  /\ turnEnded = FALSE

\* One restart or one failed audit write, and no path change in a behavior with a restart.
ControlScope == crashes + auditFails <= 1 /\ (crashes = 0 \/ pathSets = 0)

Serving == ~starting
Answer(x) == IF waiters > 0 THEN replies \cup {x} ELSE replies

Open(c) ==
  /\ Serving
  /\ conv[c] = "Parked"
  /\ Fence => ~fenced
  /\ conv' = [conv EXCEPT ![c] = "Idle"]
  /\ UNCHANGED <<phase, fenced, updater, outcome, target, path, ver, journal, runs, arrivals, waiters, replies, crashes, starting, auditFails, pathSets, dirtyRefusal>>

Send(c) ==
  /\ conv[c] = "Idle"
  /\ conv' = [conv EXCEPT ![c] = "Busy"]
  /\ UNCHANGED <<phase, fenced, updater, outcome, target, path, ver, journal, runs, arrivals, waiters, replies, crashes, starting, auditFails, pathSets, dirtyRefusal>>

TurnEnd(c) ==
  /\ conv[c] = "Busy"
  /\ conv' = [conv EXCEPT ![c] = "Idle"]
  /\ UNCHANGED <<phase, fenced, updater, outcome, target, path, ver, journal, runs, arrivals, waiters, replies, crashes, starting, auditFails, pathSets, dirtyRefusal>>

BeginWorker ==
  /\ phase' = "Draining"
  /\ fenced' = TRUE
  /\ waiters' = waiters + 1
  /\ target' = path
  /\ outcome' = "none"
  /\ journal' = IF JournalAfterDrain THEN journal ELSE "started"

Arrive ==
  /\ Serving
  /\ arrivals < 2
  /\ arrivals' = arrivals + 1
  /\ \/ /\ journal \in Terminal
        /\ replies' = replies \cup {IF AnswerFromJournal THEN journal
                                     ELSE IF ver[path] = 1 THEN "ok" ELSE "fail"}
        /\ UNCHANGED <<phase, fenced, waiters, target, outcome, journal>>
     \/ /\ journal \in {"none", "started"}
        /\ phase # "Idle"
        /\ waiters' = waiters + 1
        /\ UNCHANGED <<phase, fenced, target, outcome, journal, replies>>
     \/ /\ journal = "started"
        /\ phase = "Idle"
        /\ IF DedupJournal
             THEN /\ replies' = replies \cup {"not_confirmed"}
                  /\ UNCHANGED <<phase, fenced, waiters, target, outcome, journal>>
             ELSE /\ BeginWorker
                  /\ UNCHANGED replies
     \/ /\ journal = "none"
        /\ phase = "Idle"
        /\ BeginWorker
        /\ UNCHANGED replies
  /\ UNCHANGED <<conv, updater, path, ver, runs, crashes, starting, auditFails, pathSets, dirtyRefusal>>

Leave ==
  /\ waiters > 0
  /\ waiters' = waiters - 1
  /\ UNCHANGED <<conv, phase, fenced, updater, outcome, target, path, ver, journal, runs, arrivals, replies, crashes, starting, auditFails, pathSets, dirtyRefusal>>

ParkForUpdate(c) ==
  /\ phase = "Draining"
  /\ conv[c] \in IF ParkIdleOnly THEN {"Idle"} ELSE {"Idle", "Busy"}
  /\ conv' = [conv EXCEPT ![c] = "Parked"]
  /\ turnEnded' = (turnEnded \/ conv[c] = "Busy")
  /\ UNCHANGED <<phase, fenced, updater, outcome, target, path, ver, journal, runs, arrivals, waiters, replies, crashes, starting, auditFails, pathSets, dirtyRefusal>>

DrainDone ==
  /\ phase = "Draining"
  /\ \A c \in Convs : conv[c] = "Parked"
  /\ updater = "None"
  /\ phase' = "Updating"
  /\ updater' = "Running"
  /\ runs' = runs + 1
  /\ journal' = "started"
  /\ UNCHANGED <<conv, fenced, outcome, target, path, ver, arrivals, waiters, replies, crashes, starting, auditFails, pathSets, dirtyRefusal>>

DrainRefuse ==
  /\ phase = "Draining"
  /\ \E c \in Convs : conv[c] = "Busy"
  /\ phase' = "Idle"
  /\ fenced' = FALSE
  /\ replies' = Answer("in_use")
  /\ waiters' = 0
  /\ dirtyRefusal' = (dirtyRefusal \/ journal # "none")
  /\ UNCHANGED <<conv, updater, outcome, target, path, ver, journal, runs, arrivals, crashes, starting, auditFails, pathSets>>

UpdaterExit(o) ==
  /\ updater = "Running"
  /\ updater' = "None"
  /\ ver' = IF o = "ok" THEN [ver EXCEPT ![target] = 1] ELSE ver
  /\ IF phase = "Updating"
       THEN outcome' = o /\ phase' = "Reprobing"
       ELSE UNCHANGED <<outcome, phase>>
  /\ UNCHANGED <<conv, fenced, target, path, journal, runs, arrivals, waiters, replies, crashes, starting, auditFails, pathSets, dirtyRefusal>>

Reprobed ==
  /\ phase = "Reprobing"
  /\ phase' = "Settling"
  /\ UNCHANGED <<conv, fenced, updater, outcome, target, path, ver, journal, runs, arrivals, waiters, replies, crashes, starting, auditFails, pathSets, dirtyRefusal>>

Settle ==
  /\ phase = "Settling"
  /\ AuditFirst
  /\ journal' = outcome
  /\ fenced' = IF LowerAlways \/ outcome = "ok" THEN FALSE ELSE fenced
  /\ phase' = "Idle"
  /\ replies' = Answer(outcome)
  /\ waiters' = 0
  /\ UNCHANGED <<conv, updater, outcome, target, path, ver, runs, arrivals, crashes, starting, auditFails, pathSets, dirtyRefusal>>

SettleAuditFails ==
  /\ phase = "Settling"
  /\ auditFails < 1
  /\ auditFails' = auditFails + 1
  /\ fenced' = FALSE
  /\ phase' = "Idle"
  /\ replies' = Answer("not_confirmed")
  /\ waiters' = 0
  /\ UNCHANGED <<conv, updater, outcome, target, path, ver, journal, runs, arrivals, crashes, starting, pathSets, dirtyRefusal>>

ReplyEarly ==
  /\ phase = "Settling"
  /\ ~AuditFirst
  /\ phase' = "Auditing"
  /\ replies' = Answer(outcome)
  /\ waiters' = 0
  /\ UNCHANGED <<conv, fenced, updater, outcome, target, path, ver, journal, runs, arrivals, crashes, starting, auditFails, pathSets, dirtyRefusal>>

AuditLate ==
  /\ phase = "Auditing"
  /\ journal' = outcome
  /\ fenced' = FALSE
  /\ phase' = "Idle"
  /\ UNCHANGED <<conv, updater, outcome, target, path, ver, runs, arrivals, waiters, replies, crashes, starting, auditFails, pathSets, dirtyRefusal>>

SetPath ==
  /\ Serving
  /\ pathSets = 0
  /\ PathSlot => phase = "Idle"
  /\ path' = "B"
  /\ pathSets' = 1
  /\ UNCHANGED <<conv, phase, fenced, updater, outcome, target, ver, journal, runs, arrivals, waiters, replies, crashes, starting, auditFails, dirtyRefusal>>

Crash ==
  /\ crashes = 0
  /\ crashes' = 1
  /\ starting' = TRUE
  /\ conv' = [c \in Convs |-> "Parked"]
  /\ phase' = "Idle"
  /\ fenced' = FALSE
  /\ outcome' = "none"
  /\ waiters' = 0
  /\ UNCHANGED <<updater, target, path, ver, journal, runs, arrivals, replies, auditFails, pathSets, dirtyRefusal>>

EndOrphan ==
  /\ starting
  /\ StartSweep
  /\ updater = "Running"
  /\ updater' = "None"
  /\ \E v \in {ver[target], 1} : ver' = [ver EXCEPT ![target] = v]
  /\ UNCHANGED <<conv, phase, fenced, outcome, target, path, journal, runs, arrivals, waiters, replies, crashes, starting, auditFails, pathSets, dirtyRefusal>>

StartDone ==
  /\ starting
  /\ StartSweep => updater = "None"
  /\ starting' = FALSE
  /\ journal' = IF DedupJournal /\ journal = "started" THEN "interrupted" ELSE journal
  /\ UNCHANGED <<conv, phase, fenced, updater, outcome, target, path, ver, runs, arrivals, waiters, replies, crashes, auditFails, pathSets, dirtyRefusal>>

NextOther ==
  \/ \E c \in Convs : Open(c) \/ Send(c) \/ TurnEnd(c)
  \/ Arrive \/ Leave \/ DrainDone \/ DrainRefuse
  \/ \E o \in UpdaterOutcomes : UpdaterExit(o)
  \/ Reprobed \/ Settle \/ SettleAuditFails \/ ReplyEarly \/ AuditLate
  \/ SetPath \/ Crash \/ EndOrphan \/ StartDone

Next ==
  \/ NextOther /\ UNCHANGED turnEnded
  \/ \E c \in Convs : ParkForUpdate(c)

Symmetry == Permutations(Convs)

Spec == Init /\ [][Next]_vars

NoOpenWhileUpdating == updater = "Running" => \A c \in Convs : conv[c] = "Parked"
OneUpdaterPerRequest == runs <= 1
DuplicateGetsFirstOutcome ==
  journal \in Terminal => \A x \in replies \cap UpdaterOutcomes : x = journal
FenceNeverStuck == fenced => phase \in Active
AuditBeforeSuccess == \A x \in replies \cap UpdaterOutcomes : journal \in Terminal
InUseLeavesStateUnchanged == ~dirtyRefusal
UpdatedWhatWasPinned == phase \in Active => target = path
NoTurnEndedByUpdate == ~turnEnded
Witness == TRUE
=============================================================================
