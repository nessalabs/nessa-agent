------------------------- MODULE SandboxLostLease -------------------------
EXTENDS Naturals

\* One turn's lease in a team chat's sandbox, when the runner is lost under
\* it. The conversation keeps the lease's slot until the environment says
\* the run holds nothing; this model checks that the slot is let go only on
\* that word, and that the word always comes.

\* Defences (TRUE = on). Each has a negative control that turns it off.
AnswerOnlyAccounted == TRUE
RetryWhenAccounted == TRUE
SweepLostRunner == TRUE

ControlScope == TRUE

VARIABLES
  runner,   \* "up": adopted connection; "down": alive, not connected; "dead"
  proc,     \* the run's processes exist in the instance
  listed,   \* the adopted hello listed the run
  inst,     \* "running" | "gone": the generation's instance
  record,   \* "awake" | "stopping" | "asleep"
  run,      \* "live" | "exited" | "lost": the leader's run table entry
  owed,     \* the table owes the runner a stop for the run
  slot,     \* "live" | "stopping" | "retained" | "released"
  next,     \* a later lease of the conversation has opened
  drops     \* connection drops so far

MaxDrops == 2

vars == <<runner, proc, listed, inst, record, run, owed, slot, next, drops>>

TypeOK ==
  /\ runner \in {"up", "down", "dead"}
  /\ proc \in BOOLEAN
  /\ listed \in BOOLEAN
  /\ inst \in {"running", "gone"}
  /\ record \in {"awake", "stopping", "asleep"}
  /\ run \in {"live", "exited", "lost"}
  /\ owed \in BOOLEAN
  /\ slot \in {"live", "stopping", "retained", "released"}
  /\ next \in BOOLEAN
  /\ drops \in 0..MaxDrops

Init ==
  /\ runner = "up"
  /\ proc = TRUE
  /\ listed = TRUE
  /\ inst = "running"
  /\ record = "awake"
  /\ run = "live"
  /\ owed = FALSE
  /\ slot = "live"
  /\ next = FALSE
  /\ drops = 0

\* What the leader knows of the run's cleanup: the runner's own exit, or a
\* run it gave up on that the sandbox record no longer serves, or that the
\* adopted runner no longer lists and the table no longer owes a stop.
Accounted ==
  \/ run = "exited"
  \/ /\ run = "lost"
     /\ \/ record = "asleep"
        \/ /\ record = "awake"
           /\ ~owed
           /\ runner = "up"
           /\ ~listed

Crash ==
  /\ runner # "dead"
  /\ inst = "running"
  /\ runner' = "dead"
  /\ UNCHANGED <<proc, listed, inst, record, run, owed, slot, next, drops>>

Drop ==
  /\ runner = "up"
  /\ drops < MaxDrops
  /\ runner' = "down"
  /\ drops' = drops + 1
  /\ UNCHANGED <<proc, listed, inst, record, run, owed, slot, next>>

Redial ==
  /\ runner = "down"
  /\ inst = "running"
  /\ record = "awake"
  /\ runner' = "up"
  /\ listed' = proc
  /\ owed' = (owed /\ proc)
  /\ UNCHANGED <<proc, inst, record, run, slot, next, drops>>

OwedStop ==
  /\ runner = "up"
  /\ owed
  /\ listed
  /\ proc
  /\ proc' = FALSE
  /\ UNCHANGED <<runner, listed, inst, record, run, owed, slot, next, drops>>

Exit ==
  /\ runner = "up"
  /\ run = "live"
  /\ proc
  /\ proc' = FALSE
  /\ run' = "exited"
  /\ UNCHANGED <<runner, listed, inst, record, owed, slot, next, drops>>

LostBudget ==
  /\ runner # "up"
  /\ run = "live"
  /\ run' = "lost"
  /\ owed' = TRUE
  /\ UNCHANGED <<runner, proc, listed, inst, record, slot, next, drops>>

\* The lease ends: its run ended, or a person stops the chat.
Stop ==
  /\ slot = "live"
  /\ slot' = "stopping"
  /\ UNCHANGED <<runner, proc, listed, inst, record, run, owed, next, drops>>

\* The hold's End answers. A run still live with no runner to stop it is
\* given up on and its stop owed.
End ==
  /\ slot = "stopping"
  /\ run # "live" \/ runner # "up"
  /\ run' = IF run = "live" THEN "lost" ELSE run
  /\ owed' = IF run = "live" THEN TRUE ELSE owed
  /\ slot' = IF (run # "live" /\ Accounted) \/ ~AnswerOnlyAccounted
             THEN "released" ELSE "retained"
  /\ UNCHANGED <<runner, proc, listed, inst, record, next, drops>>

Retry ==
  /\ RetryWhenAccounted
  /\ slot = "retained"
  /\ Accounted
  /\ slot' = "released"
  /\ UNCHANGED <<runner, proc, listed, inst, record, run, owed, next, drops>>

\* The controller's sweep: a runner gone past its budget has its instance
\* snapshotted and stopped, and the record sleeps.
SweepAsk ==
  /\ SweepLostRunner
  /\ record = "awake"
  /\ runner # "up"
  /\ run # "live"
  /\ record' = "stopping"
  /\ UNCHANGED <<runner, proc, listed, inst, run, owed, slot, next, drops>>

SweepSettle ==
  /\ record = "stopping"
  /\ inst' = "gone"
  /\ proc' = FALSE
  /\ runner' = "dead"
  /\ record' = "asleep"
  /\ owed' = FALSE
  /\ UNCHANGED <<listed, run, slot, next, drops>>

\* Idle: an awake sandbox with no open run sleeps on its own.
IdleSleep ==
  /\ record = "awake"
  /\ runner = "up"
  /\ run # "live"
  /\ record' = "stopping"
  /\ UNCHANGED <<runner, proc, listed, inst, run, owed, slot, next, drops>>

Open ==
  /\ slot = "released"
  /\ ~next
  /\ next' = TRUE
  /\ UNCHANGED <<runner, proc, listed, inst, record, run, owed, slot, drops>>

Next ==
  \/ Crash \/ Drop \/ Redial \/ OwedStop \/ Exit \/ LostBudget
  \/ Stop \/ End \/ Retry \/ SweepAsk \/ SweepSettle \/ IdleSleep \/ Open

Spec ==
  /\ Init
  /\ [][Next]_vars
  /\ WF_vars(LostBudget)
  /\ WF_vars(Stop)
  /\ WF_vars(End)
  /\ WF_vars(Retry)
  /\ WF_vars(SweepAsk)
  /\ WF_vars(SweepSettle)
  /\ WF_vars(IdleSleep)
  /\ WF_vars(Exit)

Witness == TRUE

\* A later lease never opens beside the processes of the one before it.
NoOpeningBesideTheRun == next => ~proc

\* A kept slot whose run is accounted for can always be let go.
KeptStopIsAskedAgain == (slot = "retained" /\ Accounted) => ENABLED Retry

\* A sandbox left awake under a dead runner can always be put to sleep.
LostRunnerIsSwept ==
  (runner = "dead" /\ record = "awake" /\ run # "live") => ENABLED SweepAsk

\* Every lease's slot is let go in the end, whatever was lost under it.
SlotLetGo == <>(slot = "released")

=============================================================================
