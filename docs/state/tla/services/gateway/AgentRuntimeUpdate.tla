------------------------- MODULE AgentRuntimeUpdate -------------------------
\* agents.updateRuntimes for two agents. A press takes each agent's one place,
\* records the request and queues its updater. Updaters run one at a time. When
\* one ends, HostRuntimes looks at the program again, the outcome is recorded
\* and only then is the running mark taken off. An updater can fail or leave
\* the program unusable, a record can fail to be written, the task can die at
\* any step, and the gateway may stop once: it stops its updaters and records
\* them first. While an update waits for its turn, a pin, a published catalog or
\* a replaced file can make it one nobody wants any more. A gateway that is
\* killed is outside the model: the next start looks at every program anyway.
\* The status itself and its generations are AgentRuntimeStatus's model.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS A1, A2

OneAtATime == TRUE   \* FALSE: every agent's updater starts at once
OnePlace == TRUE     \* FALSE: a press while the agent's update runs starts another
RecordFirst == TRUE  \* FALSE: an updater is queued though its request was not recorded
LookAgain == TRUE    \* FALSE: an updater that says it worked is believed
RecordLast == TRUE   \* FALSE: the outcome is shown though its record was not written
AskAgain == TRUE     \* FALSE: an update runs as it was asked for, though that changed while it waited
StopFirst == TRUE    \* FALSE: a gateway that restarts itself leaves its updaters running
AlwaysEnds == TRUE   \* FALSE: a task that dies leaves its agent marked as running

Agents == {A1, A2}
Stages == {"Free", "Queued", "Updating", "Looking", "Recording"}
Marks == {"none", "running", "trouble"}
Records == {"none", "requested", "ended"}

VARIABLES stage, mark, record, updaters, worked, usable, updated, wanted,
          presses, restarts, failures

vars == <<stage, mark, record, updaters, worked, usable, updated, wanted,
          presses, restarts, failures>>

TypeOK ==
  /\ stage \in [Agents -> Stages]
  /\ mark \in [Agents -> Marks]
  /\ record \in [Agents -> Records]
  /\ updaters \in [Agents -> 0..2]
  /\ worked \in [Agents -> BOOLEAN]
  /\ usable \in [Agents -> BOOLEAN]
  /\ updated \in [Agents -> BOOLEAN]
  /\ wanted \in [Agents -> BOOLEAN]
  /\ presses \in 0..2
  /\ restarts \in 0..1
  /\ failures \in 0..1

Init ==
  /\ stage = [a \in Agents |-> "Free"]
  /\ mark = [a \in Agents |-> "none"]
  /\ record = [a \in Agents |-> "none"]
  /\ updaters = [a \in Agents |-> 0]
  /\ worked = [a \in Agents |-> FALSE]
  /\ usable = [a \in Agents |-> FALSE]
  /\ updated = [a \in Agents |-> FALSE]
  /\ wanted = [a \in Agents |-> TRUE]
  /\ presses = 0
  /\ restarts = 0
  /\ failures = 0

Set(f, a, x) == [f EXCEPT ![a] = x]

Press(a) ==
  /\ presses < 2
  /\ presses' = presses + 1
  /\ OnePlace => stage[a] = "Free"
  /\ updated' = Set(updated, a, FALSE)
  /\ worked' = Set(worked, a, FALSE)
  /\ wanted' = Set(wanted, a, TRUE)
  /\ \/ /\ record' = Set(record, a, "requested")
        /\ stage' = Set(stage, a, "Queued")
        /\ mark' = Set(mark, a, "running")
        /\ UNCHANGED failures
     \/ /\ failures = 0
        /\ failures' = 1
        /\ record' = Set(record, a, "none")
        /\ stage' = Set(stage, a, IF RecordFirst THEN "Free" ELSE "Queued")
        /\ mark' = Set(mark, a, IF RecordFirst THEN "trouble" ELSE "running")
  /\ UNCHANGED <<updaters, usable, restarts>>

NoLongerWanted(a) ==
  /\ stage[a] = "Queued"
  /\ wanted[a]
  /\ wanted' = Set(wanted, a, FALSE)
  /\ UNCHANGED <<stage, mark, record, updaters, worked, usable, updated, presses, restarts, failures>>

Skip(a) ==
  /\ AskAgain
  /\ stage[a] = "Queued"
  /\ ~wanted[a]
  /\ \A b \in Agents : stage[b] # "Updating"
  /\ stage' = Set(stage, a, "Looking")
  /\ UNCHANGED <<mark, record, updaters, worked, usable, updated, wanted, presses, restarts, failures>>

StartUpdater(a) ==
  /\ stage[a] = "Queued"
  /\ OneAtATime => \A b \in Agents : stage[b] # "Updating"
  /\ AskAgain => wanted[a]
  /\ stage' = Set(stage, a, "Updating")
  /\ updaters' = Set(updaters, a, updaters[a] + 1)
  /\ UNCHANGED <<mark, record, worked, usable, updated, wanted, presses, restarts, failures>>

UpdaterEnds(a) ==
  /\ stage[a] = "Updating"
  /\ stage' = Set(stage, a, IF LookAgain THEN "Looking" ELSE "Recording")
  /\ updaters' = Set(updaters, a, updaters[a] - 1)
  /\ \E w \in BOOLEAN : worked' = Set(worked, a, w)
  /\ \E u \in BOOLEAN : usable' = Set(usable, a, u)
  /\ UNCHANGED <<mark, record, updated, wanted, presses, restarts, failures>>

Look(a) ==
  /\ stage[a] = "Looking"
  /\ stage' = Set(stage, a, "Recording")
  /\ worked' = Set(worked, a, worked[a] /\ usable[a])
  /\ UNCHANGED <<mark, record, updaters, usable, updated, wanted, presses, restarts, failures>>

RecordOutcome(a) ==
  /\ stage[a] = "Recording"
  /\ stage' = Set(stage, a, "Free")
  /\ \/ /\ record' = Set(record, a, "ended")
        /\ updated' = Set(updated, a, worked[a])
        /\ mark' = Set(mark, a, IF worked[a] THEN "none" ELSE "trouble")
        /\ UNCHANGED failures
     \/ /\ failures = 0
        /\ failures' = 1
        /\ UNCHANGED record
        /\ updated' = Set(updated, a, worked[a] /\ ~RecordLast)
        /\ mark' = Set(mark, a, IF worked[a] /\ ~RecordLast THEN "none" ELSE "trouble")
  /\ UNCHANGED <<updaters, worked, usable, wanted, presses, restarts>>

Die(a) ==
  /\ failures = 0
  /\ stage[a] # "Free"
  /\ failures' = 1
  /\ stage' = Set(stage, a, "Free")
  /\ updaters' = Set(updaters, a, 0)
  /\ mark' = Set(mark, a, IF AlwaysEnds THEN "trouble" ELSE mark[a])
  /\ UNCHANGED <<record, worked, usable, updated, wanted, presses, restarts>>

Restart ==
  /\ restarts = 0
  /\ restarts' = 1
  /\ stage' = [a \in Agents |-> "Free"]
  /\ mark' = [a \in Agents |-> "none"]
  /\ updaters' = IF StopFirst THEN [a \in Agents |-> 0] ELSE updaters
  /\ record' = [a \in Agents |->
                  IF StopFirst /\ stage[a] # "Free" THEN "ended" ELSE record[a]]
  /\ updated' = [a \in Agents |-> FALSE]
  /\ UNCHANGED <<worked, usable, wanted, presses, failures>>

Next ==
  \/ \E a \in Agents :
       \/ Press(a) \/ NoLongerWanted(a) \/ Skip(a) \/ StartUpdater(a) \/ UpdaterEnds(a)
       \/ Look(a) \/ RecordOutcome(a) \/ Die(a)
  \/ Restart

Symmetry == Permutations(Agents)

Spec == Init /\ [][Next]_vars

OneUpdaterAtATime == updaters[A1] + updaters[A2] <= 1
RecordedBeforeItRuns == \A a \in Agents : updaters[a] > 0 => record[a] = "requested"
RunsOnlyWhatIsWanted == \A a \in Agents : updaters[a] > 0 => wanted[a]
NoUpdaterWithoutOwner == \A a \in Agents : updaters[a] > 0 => stage[a] = "Updating"
RunningOnlyWhileItRuns == \A a \in Agents : mark[a] = "running" <=> stage[a] # "Free"
UpdatedMeansFoundReady == \A a \in Agents : updated[a] => usable[a]
UpdatedMeansRecorded == \A a \in Agents : updated[a] => record[a] = "ended"
Witness == TRUE
=============================================================================
