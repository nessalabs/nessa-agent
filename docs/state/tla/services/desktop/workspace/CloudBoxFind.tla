---- MODULE CloudBoxFind ----
\* The cloud half of one Desktop gateway entry for a Cloud Box: finding a
\* box whose gateway stopped answering, and the person's Wake and Sleep.
\* Each lookup, wake and sleep is a job. The cloud answers a job from the
\* box as it is then, and the answer reaches the reducer later, in any
\* order, exactly once. A wake or sleep changes the box when the cloud does
\* it, whatever the answer says. The reducer cannot undo that, so:
\*   - a wake or sleep holds the entry in Waking or Stopping until its
\*     answer arrives, and nothing else starts meanwhile, not even a new
\*     mount (Reconnect);
\*   - starting a wake or sleep makes every lookup still out stale, and a
\*     stale lookup's answer changes nothing.
\* Connection events here are the current mount's; older mounts are fenced
\* by version, which GatewayEntry checks. Refusal is GatewayEntry's too.
\* Assumption: only this entry wakes or sleeps the box; the cloud can end
\* it (refuse or delete it) at any time.
EXTENDS Naturals, FiniteSets
CONSTANTS AutoWakes

Phases == {"Connecting", "Connected", "Lost", "Waking", "Asleep", "Silent",
           "WakeFailed", "Stopping", "Gone"}
\* Phases whose mount keeps trying to connect.
Trying == {"Connecting", "Connected", "Lost", "Silent", "WakeFailed"}
JobAnswers == {"none", "running", "sleeping", "gone", "unknown", "woken",
               "wakeFailed", "slept", "sleepFailed"}

VARIABLES phase, jobs, box, autoWakes, sleptByPerson
vars == <<phase, jobs, box, autoWakes, sleptByPerson>>

Job(k) == [kind |-> k, ans |-> "none", stale |-> FALSE]

\* Start a wake or sleep: every lookup still out goes stale.
Starting(js, k) ==
  {[j EXCEPT !.stale = j.stale \/ j.kind = "lookup"] : j \in js} \cup {Job(k)}

Init == /\ phase = "Connecting" /\ jobs = {} /\ box = "running"
        /\ autoWakes = 0 /\ sleptByPerson = FALSE

----------------------------------------------------------------------------
\* The cloud answers a job. A reply can be lost: a wake that says it
\* failed may still have woken the box. An ended box can be neither woken
\* nor put to sleep. A lookup can also come back unknown (still being
\* made, or the question failed).
Answer(j) ==
  /\ j \in jobs /\ j.ans = "none"
  /\ \E a \in JobAnswers \ {"none"}, b \in {"running", "sleeping", "gone"}:
       /\ CASE j.kind = "lookup" -> (a = box \/ a = "unknown") /\ b = box
            [] j.kind = "wake" -> IF box = "gone" THEN a = "wakeFailed" /\ b = box
                                  ELSE /\ a \in {"woken", "wakeFailed"}
                                       /\ b \in {box, "running"} /\ (a = "woken" => b = "running")
            [] j.kind = "sleep" -> IF box = "gone" THEN a = "sleepFailed" /\ b = box
                                   ELSE /\ a \in {"slept", "sleepFailed"}
                                        /\ b \in {box, "sleeping"} /\ (a = "slept" => b = "sleeping")
       /\ jobs' = (jobs \ {j}) \cup {[j EXCEPT !.ans = a]}
       /\ box' = b
  /\ UNCHANGED <<phase, autoWakes, sleptByPerson>>

\* The cloud ends the box from outside.
BoxEnds == /\ box # "gone" /\ box' = "gone"
           /\ UNCHANGED <<phase, jobs, autoWakes, sleptByPerson>>

----------------------------------------------------------------------------
\* The reducer. js is the job set once the answer being taken is removed.
\* A mount that cannot connect asks where the box is, unless a lookup is
\* already out (one at a time) or the box was woken AutoWakes times in a
\* row without its gateway answering.
Find(js) ==
  IF autoWakes < AutoWakes
  THEN /\ phase' = "Lost"
       /\ jobs' = IF \E j \in js: j.kind = "lookup" THEN js ELSE js \cup {Job("lookup")}
  ELSE /\ phase' = "Silent" /\ jobs' = js

Keep(js) == jobs' = js /\ UNCHANGED <<autoWakes, sleptByPerson>>

Apply(a, js) ==
  CASE a = "connected" /\ phase \in Trying ->
         phase' = "Connected" /\ autoWakes' = 0 /\ jobs' = js /\ UNCHANGED sleptByPerson
    \* The client reconnects by itself after a blip: nothing is asked.
    [] a = "reconnecting" /\ phase = "Connected" -> phase' = "Connecting" /\ Keep(js)
    \* Lost asks again too: after an unknown answer no lookup is out.
    [] a = "lost" /\ phase \in {"Connecting", "Connected", "Lost", "WakeFailed"} ->
         Find(js) /\ UNCHANGED <<autoWakes, sleptByPerson>>
    [] a = "running" /\ phase = "Lost" ->
         \* The count stops one past the cap, which keeps the state space
         \* finite even for a design that ignores the cap.
         /\ phase' = "Waking" /\ jobs' = Starting(js, "wake")
         /\ autoWakes' = IF autoWakes > AutoWakes THEN autoWakes ELSE autoWakes + 1
         /\ UNCHANGED sleptByPerson
    [] a = "sleeping" /\ phase = "Lost" -> phase' = "Asleep" /\ Keep(js)
    [] a = "gone" /\ phase = "Lost" -> phase' = "Gone" /\ Keep(js)
    \* A wake that answered connects at the box's current address: a new
    \* mount.
    [] a = "woken" /\ phase = "Waking" -> phase' = "Connecting" /\ Keep(js)
    [] a = "wakeFailed" /\ phase = "Waking" -> phase' = "WakeFailed" /\ Keep(js)
    [] a = "slept" /\ phase = "Stopping" ->
         phase' = "Asleep" /\ sleptByPerson' = TRUE /\ jobs' = js /\ UNCHANGED autoWakes
    \* A failed sleep keeps a mount that stayed connected, and otherwise
    \* makes a new one; the reducer knows which, this model lets it be either.
    [] a = "sleepFailed" /\ phase = "Stopping" ->
         phase' \in {"Connecting", "Connected"} /\ Keep(js)
    [] OTHER -> UNCHANGED <<phase, autoWakes, sleptByPerson>> /\ jobs' = js

\* A job's answer arrives. A stale lookup's answer changes nothing.
Deliver(j) ==
  /\ j \in jobs /\ j.ans # "none"
  /\ IF ~j.stale THEN Apply(j.ans, jobs \ {j})
     ELSE jobs' = jobs \ {j} /\ UNCHANGED <<phase, autoWakes, sleptByPerson>>
  /\ UNCHANGED box

\* The current mount reports its connection. A mount to a box that is not
\* running can only fail.
Says ==
  /\ \E a \in (IF box = "running" THEN {"connected", "reconnecting", "lost"}
               ELSE {"lost", "reconnecting"}):
       Apply(a, jobs)
  /\ UNCHANGED box

\* The person. Nothing is offered while a wake or sleep is carried out.
\* Wake is offered whenever nothing is carried out, even while connected:
\* a gateway with no Cloud Box wakes its machine the same way.
PressWake ==
  /\ phase \in Phases \ {"Waking", "Stopping"}
  /\ phase' = "Waking" /\ jobs' = Starting(jobs, "wake")
  /\ autoWakes' = 0 /\ sleptByPerson' = FALSE
  /\ UNCHANGED box

PressSleep ==
  /\ phase \in Trying
  /\ phase' = "Stopping" /\ jobs' = Starting(jobs, "sleep")
  /\ UNCHANGED <<box, autoWakes, sleptByPerson>>

\* Reconnect, or a new address saved: a new mount.
PressReconnect ==
  /\ phase \notin {"Waking", "Stopping"}
  /\ phase' = "Connecting"
  /\ UNCHANGED <<jobs, box, autoWakes, sleptByPerson>>

\* Pairing the gateway again, or removing it and adding it back, replaces
\* the entry with a new reducer: every lookup out is orphaned. The registry
\* refuses both while a wake or sleep is carried out.
PressRepair ==
  /\ phase \notin {"Waking", "Stopping"}
  /\ phase' = "Connecting" /\ autoWakes' = 0 /\ sleptByPerson' = FALSE
  /\ jobs' = {[j EXCEPT !.stale = TRUE] : j \in jobs}
  /\ UNCHANGED box

\* At most two jobs out: one lookup and one wake or sleep. The design never
\* has more (TwoAtMost), so this bound only keeps a broken design, such as
\* a negative control, inside the checker's state limit.
Next ==
  /\ Cardinality(jobs) <= 2
  /\ \/ \E j \in jobs: Answer(j) \/ Deliver(j)
     \/ Says \/ BoxEnds
     \/ PressWake \/ PressSleep \/ PressReconnect \/ PressRepair

Spec == Init /\ [][Next]_vars

----------------------------------------------------------------------------
TypeOK == /\ phase \in Phases
          /\ \A j \in jobs: j.kind \in {"lookup", "wake", "sleep"}
                            /\ j.ans \in JobAnswers /\ j.stale \in BOOLEAN
          /\ box \in {"running", "sleeping", "gone"} /\ autoWakes \in Nat

\* The row never says Sleeping for a box that is running.
AsleepMeansAsleep == phase = "Asleep" => box # "running"

\* Once the person's Sleep is answered, nothing this entry does wakes the
\* box until they press Wake.
SleepHolds == sleptByPerson => box # "running"

\* The box is never woken by itself more than AutoWakes times in a row.
AutoWakesBounded == autoWakes <= AutoWakes

\* A wake and a sleep are never carried out together.
OneEffect ==
  ~(\E a, b \in jobs: a.kind = "wake" /\ b.kind = "sleep"
                      /\ a.ans = "none" /\ b.ans = "none")

\* No more than one lookup and one wake or sleep are ever out.
TwoAtMost == /\ Cardinality(jobs) <= 2
             /\ Cardinality({j \in jobs: j.kind = "lookup"}) <= 1
====
