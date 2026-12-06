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
WordSettlesGivenUp == TRUE

ControlScope == TRUE

VARIABLES
  runner,   \* "up": adopted connection; "down": alive, not connected; "dead"
  proc,     \* the run's processes exist in the instance
  listed,   \* the adopted hello listed the run
  inst,     \* "running" | "gone": the generation's instance
  record,   \* "awake" | "stopping" | "asleep"
  run,      \* "live" | "exited" | "unsure" | "lost": the leader's run table
            \* entry; "unsure" is an exit whose cleanup the runner could not
            \* confirm
  disowned, \* a reset replaced the instance: the next lease runs in another
  owed,     \* the table owes the runner a stop for the run
  slot,     \* "live" | "stopping" | "retained" | "released"
  next,     \* a later lease of the conversation has opened
  drops     \* connection drops so far

MaxDrops == 2

vars == <<runner, proc, listed, inst, record, run, disowned, owed, slot, next, drops>>

TypeOK ==
  /\ runner \in {"up", "down", "dead"}
  /\ proc \in BOOLEAN
  /\ listed \in BOOLEAN
  /\ inst \in {"running", "gone"}
  /\ record \in {"awake", "stopping", "asleep"}
  /\ run \in {"live", "exited", "unsure", "lost"}
  /\ disowned \in BOOLEAN
  /\ owed \in BOOLEAN
  /\ slot \in {"live", "stopping", "retained", "released"}
  /\ next \in BOOLEAN
  /\ drops \in 0..MaxDrops

Init ==
  /\ runner = "up"
  /\ proc = TRUE
  /\ listed = FALSE
  /\ inst = "running"
  /\ record = "awake"
  /\ run = "live"
  /\ disowned = FALSE
  /\ owed = FALSE
  /\ slot = "live"
  /\ next = FALSE
  /\ drops = 0

\* What the leader knows of the run's cleanup: the runner's own confirmed
\* exit; or a run the sandbox record no longer serves; or a run it gave up
\* on that the adopted runner no longer lists and the table no longer owes a
\* stop. An exit the runner could not confirm is held until the record
\* leaves its instance.
Accounted ==
  \/ run = "exited"
  \/ /\ run \in {"lost", "unsure"}
     /\ record = "asleep"
  \/ /\ run = "lost"
     /\ record = "awake"
     /\ ~owed
     /\ runner = "up"
     /\ ~listed

Crash ==
  /\ runner # "dead"
  /\ inst = "running"
  /\ runner' = "dead"
  /\ UNCHANGED <<proc, listed, inst, record, run, disowned, owed, slot, next, drops>>

Drop ==
  /\ runner = "up"
  /\ drops < MaxDrops
  /\ runner' = "down"
  /\ drops' = drops + 1
  /\ UNCHANGED <<proc, listed, inst, record, run, disowned, owed, slot, next>>

Redial ==
  /\ runner = "down"
  /\ inst = "running"
  /\ record = "awake"
  /\ runner' = "up"
  /\ listed' = proc
  /\ owed' = (owed /\ proc)
  /\ UNCHANGED <<proc, inst, record, run, disowned, slot, next, drops>>

\* The owed stop reaches the runner, which kills the run and says so. Its
\* word settles the debt: confirmed, the run is gone; unconfirmed, the run
\* is held like any exit the runner could not confirm.
OwedStop ==
  /\ runner = "up"
  /\ owed
  /\ listed
  /\ proc
  /\ proc' = FALSE
  /\ owed' = FALSE
  /\ listed' = FALSE
  /\ UNCHANGED <<runner, inst, record, run, disowned, slot, next, drops>>

OwedStopUnsure ==
  /\ runner = "up"
  /\ owed
  /\ listed
  /\ proc
  /\ owed' = FALSE
  /\ listed' = FALSE
  /\ run' = IF WordSettlesGivenUp THEN "unsure" ELSE run
  /\ UNCHANGED <<runner, proc, inst, record, disowned, slot, next, drops>>

Exit ==
  /\ runner = "up"
  /\ run = "live"
  /\ proc
  /\ proc' = FALSE
  /\ run' = "exited"
  /\ UNCHANGED <<runner, listed, inst, record, disowned, owed, slot, next, drops>>

\* The runner reports the exit and cannot confirm its cleanup: what the run
\* started may still be there.
UnsureExit ==
  /\ runner = "up"
  /\ run = "live"
  /\ run' = "unsure"
  /\ UNCHANGED <<runner, proc, listed, inst, record, disowned, owed, slot, next, drops>>

LostBudget ==
  /\ runner # "up"
  /\ run = "live"
  /\ run' = "lost"
  /\ owed' = TRUE
  /\ UNCHANGED <<runner, proc, listed, inst, record, disowned, slot, next, drops>>

\* The lease ends: its run ended, or a person stops the chat.
Stop ==
  /\ slot = "live"
  /\ slot' = "stopping"
  /\ UNCHANGED <<runner, proc, listed, inst, record, run, disowned, owed, next, drops>>

\* The hold's End answers. A run still live with no runner to stop it is
\* given up on and its stop owed.
End ==
  /\ slot = "stopping"
  /\ run # "live" \/ runner # "up"
  /\ run' = IF run = "live" THEN "lost" ELSE run
  /\ owed' = IF run = "live" THEN TRUE ELSE owed
  /\ slot' = IF (run # "live" /\ Accounted) \/ ~AnswerOnlyAccounted
             THEN "released" ELSE "retained"
  /\ UNCHANGED <<runner, proc, listed, inst, record, disowned, next, drops>>

Retry ==
  /\ RetryWhenAccounted
  /\ slot = "retained"
  /\ Accounted
  /\ slot' = "released"
  /\ UNCHANGED <<runner, proc, listed, inst, record, run, disowned, owed, next, drops>>

\* The controller's sweep: a runner gone past its budget has its instance
\* snapshotted and stopped, and the record sleeps.
SweepAsk ==
  /\ SweepLostRunner
  /\ record = "awake"
  /\ runner # "up"
  /\ record' = "stopping"
  /\ UNCHANGED <<runner, proc, listed, inst, run, disowned, owed, slot, next, drops>>

SweepSettle ==
  /\ record = "stopping"
  /\ inst' = "gone"
  /\ proc' = FALSE
  /\ runner' = "dead"
  /\ record' = "asleep"
  /\ owed' = FALSE
  /\ UNCHANGED <<listed, run, disowned, slot, next, drops>>

\* Idle: an awake sandbox with no open run sleeps on its own.
IdleSleep ==
  /\ record = "awake"
  /\ runner = "up"
  /\ run # "live"
  /\ record' = "stopping"
  /\ UNCHANGED <<runner, proc, listed, inst, run, disowned, owed, slot, next, drops>>

\* A person resets the sandbox once no run is open: the record sleeps at
\* once on a new generation, and the old instance is destroyed behind it.
Reset ==
  /\ record = "awake"
  /\ run # "live"
  /\ record' = "asleep"
  /\ disowned' = TRUE
  /\ runner' = "dead"
  /\ owed' = FALSE
  /\ UNCHANGED <<proc, listed, inst, run, slot, next, drops>>

Open ==
  /\ slot = "released"
  /\ ~next
  /\ next' = TRUE
  /\ UNCHANGED <<runner, proc, listed, inst, record, run, disowned, owed, slot, drops>>

Next ==
  \/ Crash \/ Drop \/ Redial \/ OwedStop \/ Exit \/ LostBudget
  \/ Stop \/ End \/ Retry \/ SweepAsk \/ SweepSettle \/ IdleSleep \/ Open
  \/ UnsureExit \/ Reset \/ OwedStopUnsure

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

\* A later lease never opens in the instance that still has the processes
\* of the one before it.
NoOpeningBesideTheRun == next => (~proc \/ disowned)

\* A kept slot whose run is accounted for can always be let go.
KeptStopIsAskedAgain == (slot = "retained" /\ Accounted) => ENABLED Retry

\* A sandbox left awake under a dead runner can always be put to sleep.
LostRunnerIsSwept ==
  (runner = "dead" /\ record = "awake") => ENABLED SweepAsk

\* Every lease's slot is let go in the end, whatever was lost under it.
SlotLetGo == <>(slot = "released")

=============================================================================
