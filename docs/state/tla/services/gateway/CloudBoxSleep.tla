-------------------------- MODULE CloudBoxSleep --------------------------
EXTENDS TLC
VARIABLES phase, gw, work, lost, vm, req, receipt, woke, start
vars == <<phase, gw, work, lost, vm, req, receipt, woke, start>>

\* One box, one sleep, then wakes until one works. The box service holds the
\* box's lock for each operation, so phase is one operation at a time.
\* gw is the box gateway's admission: Open, Drained (refuses new work) or
\* Down (its process ended, or the VM stopped under it). Drained lives in
\* the gateway's memory: only the box's helper starts a gateway, and only
\* when the box service asks it to, under the box's lock.
\* req is the one stop request: Live may still take effect; Dead is past
\* its deadline or refused and never will (the provider assumption).
\* start is the one start request of a wake, with the same assumption.
Init == /\ phase = "Idle" /\ gw = "Open" /\ work \in BOOLEAN
        /\ lost = FALSE /\ vm = "Running" /\ req = "None"
        /\ receipt = "Running" /\ woke = FALSE /\ start = "None"

StartWork == /\ gw = "Open" /\ vm = "Running" /\ ~work /\ work' = TRUE
             /\ UNCHANGED <<phase, gw, lost, vm, req, receipt, woke, start>>
EndWork == /\ work /\ work' = FALSE
           /\ UNCHANGED <<phase, gw, lost, vm, req, receipt, woke, start>>

\* gateway.drain: one step under the gateway's admission lock. Busy refuses
\* and changes nothing; idle closes admission.
Drain == /\ phase = "Idle" /\ vm = "Running" /\ gw = "Open"
         /\ IF work
              THEN /\ phase' = "Ended" /\ UNCHANGED gw
              ELSE /\ gw' = "Drained" /\ phase' = "Drained"
         /\ UNCHANGED <<work, lost, vm, req, receipt, woke, start>>
\* The drain took effect but its answer was lost: the service reopens.
DrainLost == /\ phase = "Idle" /\ vm = "Running" /\ gw = "Open" /\ ~work
             /\ gw' = "Drained" /\ phase' = "Reopening"
             /\ UNCHANGED <<work, lost, vm, req, receipt, woke, start>>

Record == /\ phase = "Drained" /\ receipt' = "Stopping" /\ phase' = "Recorded"
          /\ UNCHANGED <<gw, work, lost, vm, req, woke, start>>
RecordFails == /\ phase = "Drained" /\ phase' = "Reopening"
               /\ UNCHANGED <<gw, work, lost, vm, req, receipt, woke, start>>

Request == /\ phase = "Recorded" /\ req = "None"
           /\ req' = "Live" /\ phase' = "Settling"
           /\ UNCHANGED <<gw, work, lost, vm, receipt, woke, start>>

\* The provider: a live request takes effect once, or dies.
Apply == /\ req = "Live" /\ req' = "Applied"
         /\ vm' = "Stopped" /\ gw' = "Down" /\ lost' = (lost \/ work) /\ work' = FALSE
         /\ UNCHANGED <<phase, receipt, woke, start>>
Die == /\ req = "Live" /\ req' = "Dead"
       /\ UNCHANGED <<phase, gw, work, lost, vm, receipt, woke, start>>

\* The box gateway's process ends while its VM runs. Nothing starts it
\* again until the next wake asks the helper to.
Exit == /\ vm = "Running" /\ gw # "Down"
        /\ gw' = "Down" /\ work' = FALSE
           /\ UNCHANGED <<phase, lost, vm, req, receipt, woke, start>>

\* Settle once the VM reads stopped or the request is past its deadline.
Settle == /\ phase = "Settling" /\ req # "Live"
          /\ IF vm = "Stopped"
               THEN /\ receipt' = "Sleeping" /\ phase' = "Ended"
               ELSE /\ receipt' = "Running" /\ phase' = "Reopening"
          /\ UNCHANGED <<gw, work, lost, vm, req, woke, start>>

\* gateway.reopen; a lost reopen leaves the gateway drained (liveness only:
\* the next wake reopens it).
Reopen == /\ phase = "Reopening" /\ phase' = "Ended"
          /\ gw' = (IF gw = "Down" THEN "Down" ELSE "Open")
          /\ UNCHANGED <<work, lost, vm, req, receipt, woke, start>>
ReopenLost == /\ phase = "Reopening" /\ phase' = "Ended"
              /\ UNCHANGED <<gw, work, lost, vm, req, receipt, woke, start>>

\* The box service restarts mid-operation: what it was doing is lost, the
\* receipt is not. The next sleep or wake of a Stopping box settles first.
Crash == /\ phase \in {"Drained", "Recorded", "Settling", "Reopening"}
         /\ phase' = "Ended"
         /\ UNCHANGED <<gw, work, lost, vm, req, receipt, woke, start>>
Resume == /\ phase = "Ended" /\ receipt = "Stopping" /\ phase' = "Settling"
          /\ UNCHANGED <<gw, work, lost, vm, req, receipt, woke, start>>

\* Wake never starts while a stop is unsettled. It saves that the VM may run
\* before it asks for that, so a wake that fails halfway never leaves a
\* running VM recorded as asleep. The helper's status starts a gateway that
\* is not running, and reopens one that is.
Wake == /\ phase = "Ended" /\ ~woke /\ receipt # "Stopping"
        /\ woke' = TRUE /\ phase' = "Waking" /\ receipt' = "Running"
        /\ UNCHANGED <<gw, work, lost, vm, req, start>>
AskStart == /\ phase = "Waking" /\ start # "Live" /\ vm = "Stopped"
            /\ start' = "Live"
            /\ UNCHANGED <<phase, gw, work, lost, vm, req, receipt, woke>>
\* A live start takes effect once, also after its wake failed, or dies past
\* its deadline.
Start == /\ start = "Live" /\ start' = "Applied" /\ vm' = "Running"
         /\ UNCHANGED <<phase, gw, work, lost, req, receipt, woke>>
StartDies == /\ start = "Live" /\ start' = "Dead"
             /\ UNCHANGED <<phase, gw, work, lost, vm, req, receipt, woke>>
Woken == /\ phase = "Waking" /\ vm = "Running" /\ gw' = "Open" /\ phase' = "Woke"
         /\ UNCHANGED <<work, lost, vm, req, receipt, woke, start>>
WakeFails == /\ phase = "Waking" /\ phase' = "Halted"
             /\ UNCHANGED <<gw, work, lost, vm, req, receipt, woke, start>>
WakeAgain == /\ phase = "Halted" /\ phase' = "Waking" /\ receipt' = "Running"
             /\ UNCHANGED <<gw, work, lost, vm, req, woke, start>>
\* The sweep, once the record is older than the deadline of a start.
FoundAtRest == /\ phase = "Halted" /\ receipt = "Running" /\ vm = "Stopped"
               /\ start # "Live" /\ receipt' = "Sleeping"
               /\ UNCHANGED <<phase, gw, work, lost, vm, req, woke, start>>

Next == StartWork \/ EndWork \/ Drain \/ DrainLost \/ Record \/ RecordFails
        \/ Request \/ Apply \/ Die \/ Exit \/ Settle \/ Reopen \/ ReopenLost
        \/ Crash \/ Resume \/ Wake \/ Start \/ Woken \/ WakeFails
        \/ AskStart \/ StartDies \/ FoundAtRest \/ WakeAgain
Spec == Init /\ [][Next]_vars

TypeOK == /\ gw \in {"Open", "Drained", "Down"} /\ vm \in {"Running", "Stopped"}
          /\ req \in {"None", "Live", "Dead", "Applied"}
          /\ receipt \in {"Running", "Stopping", "Sleeping"}
          /\ start \in {"None", "Live", "Dead", "Applied"}
NoWorkAtStop == ~lost
StopOnlyWhileDrained == req = "Live" => gw \in {"Drained", "Down"}
PhysicalStopBeforeReceipt == receipt = "Sleeping" => vm = "Stopped"
NoEarlierStopAfterWake == phase = "Woke" => vm = "Running"
=============================================================================
