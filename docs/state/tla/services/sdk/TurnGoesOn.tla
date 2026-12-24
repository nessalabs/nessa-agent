---------------- MODULE TurnGoesOn ----------------
EXTENDS Naturals
\* One message whose turn is cut and goes on in another run. `run` is its newest
\* run and `place` where the message is, read in one look: it waits, runs, settles
\* while its ending is saved, is owed, or is over. `here` is whether a process holds
\* the run; only that one can settle it. `held` is whether a later message keeps an
\* owed one from being resumed. A resume, and a decline, look and act in one step.
\* Two calls stop the message (`step`, `answer`; the first one asks first), or one handle reads it. `marker` is
\* the call that ended this run and `saved` whether that is in the store; ok waits for
\* it. `kept` is the run a stop said ok to, and `cut` the newest run that was ever owed.
\* The process can die at any step. Then the calls and the handle are gone and a new
\* agent judges what was saved. `open` is whether the agent takes work.
\* `who` never changes: people stop the message, with an agent that can or can't stop
\* one running turn, or somebody reads it. TurnStop follows a stop of one run in full.
CONSTANT Last
VARIABLES who, open, here, run, place, held, marker, saved, step, answer, kept, cut,
          at, late, told, read, res
calls == <<step, answer>>
handle == <<at, late, told, read, res>>
vars == <<who, open, here, run, place, held, marker, saved, calls, kept, cut, handle>>
can == who = "Stops"
Callers == {1, 2}
Live == {"Waits", "Runs"}
NoCalls == step = [c \in Callers |-> "Idle"] /\ answer = [c \in Callers |-> "None"]
NoHandle == at = 0 /\ late = FALSE /\ told = FALSE /\ read = FALSE /\ res = "None"
Init ==
  /\ who \in {"Stops", "StopsWaitingOnly", "Reads"} /\ open = TRUE /\ here = TRUE
  /\ run = 1 /\ place = "Waits" /\ held = FALSE /\ marker = 0 /\ saved = FALSE
  /\ kept = 0 /\ cut = 0 /\ NoCalls /\ NoHandle

Dispatch ==
  /\ open /\ place = "Waits" /\ place' = "Runs"
  /\ UNCHANGED <<open, here, run, held, marker, saved, calls, kept, cut, handle>>
EndsOrFails ==
  /\ place \in Live /\ place' = "Settles"
  /\ UNCHANGED <<open, here, run, held, marker, saved, calls, kept, cut, handle>>
CloseForRestart ==
  /\ open /\ open' = FALSE /\ place' = (IF place \in Live THEN "Settles" ELSE place)
  /\ UNCHANGED <<here, run, held, marker, saved, calls, kept, cut, handle>>
SettleOver ==
  /\ place = "Settles" /\ here /\ place' = "Over" /\ here' = FALSE
  /\ UNCHANGED <<open, run, held, marker, saved, calls, kept, cut, handle>>
SettleOwed ==
  /\ place = "Settles" /\ here /\ marker = 0
  /\ place' = "Owed" /\ here' = FALSE /\ cut' = run
  /\ UNCHANGED <<open, run, held, marker, saved, calls, kept, handle>>
\* A save of the ending that fails stops the agent. What is in the store decides.
Judged == \/ place' = "Over" /\ UNCHANGED cut
          \/ ~saved /\ place' = "Owed" /\ cut' = run
SettleLost ==
  /\ place = "Settles" /\ here /\ here' = FALSE /\ open' = FALSE /\ Judged
  /\ UNCHANGED <<run, held, marker, saved, calls, kept, handle>>
Fresh ==
  /\ open' = TRUE /\ held' = FALSE /\ marker' = 0 /\ saved' = FALSE
  /\ step' = [c \in Callers |-> "Idle"] /\ answer' = [c \in Callers |-> "None"]
  /\ at' = 0 /\ late' = FALSE /\ told' = FALSE /\ read' = FALSE /\ res' = "None"
Dies ==
  /\ here' = FALSE /\ Fresh
  /\ IF place \in Live \cup {"Settles"} THEN Judged ELSE UNCHANGED <<place, cut>>
  /\ UNCHANGED <<run, kept>>
\* The session is free once no task of the old agent is left.
AnotherAgent ==
  /\ ~open /\ ~here /\ \A c \in Callers: step[c] \in {"Idle", "Done"}
  /\ Fresh /\ UNCHANGED <<here, run, place, kept, cut>>

LaterMessage ==
  /\ open /\ place = "Owed"
  /\ \/ held' = ~held /\ UNCHANGED place
     \/ held /\ held' = FALSE /\ place' = "Over"
  /\ UNCHANGED <<open, here, run, marker, saved, calls, kept, cut, handle>>
Resume ==
  /\ open /\ place = "Owed" /\ ~held
  /\ IF run = Last THEN place' = "Over" /\ UNCHANGED <<run, here>>
     ELSE run' = run + 1 /\ place' = "Waits" /\ here' = TRUE
  /\ UNCHANGED <<open, held, marker, saved, calls, kept, cut, handle>>
HostDeclines ==
  /\ place = "Owed" /\ place' = "Over" /\ held' = FALSE
  /\ UNCHANGED <<open, here, run, marker, saved, calls, kept, cut, handle>>

Say(c, word) == step' = [step EXCEPT ![c] = "Done"] /\ answer' = [answer EXCEPT ![c] = word]
Ask(c) ==
  /\ who # "Reads" /\ step[c] = "Idle" /\ (c = 2 => step[1] # "Idle")
  /\ step' = [step EXCEPT ![c] = "Asked"]
  /\ UNCHANGED <<open, here, run, place, held, marker, saved, answer, kept, cut, handle>>
Act(c) ==
  /\ step[c] = "Asked"
  /\ CASE place = "Over" ->
            Say(c, "Ended") /\ UNCHANGED <<place, held, marker, saved, kept>>
       [] place \in {"Owed", "Settles"} /\ ~open ->
            Say(c, "Closed") /\ UNCHANGED <<place, held, marker, saved, kept>>
       [] place = "Owed" /\ open ->
            /\ place' = "Over" /\ held' = FALSE /\ kept' = run /\ Say(c, "Ok")
            /\ marker' = c /\ saved' = TRUE
       [] place = "Runs" /\ ~can ->
            Say(c, "Unsupported") /\ UNCHANGED <<place, held, marker, saved, kept>>
       [] place = "Waits" \/ (place = "Runs" /\ can) ->
            /\ step' = [step EXCEPT ![c] = "Saving"]
            /\ marker' = (IF marker = 0 THEN c ELSE marker)
            /\ place' = (IF place = "Waits" THEN "Settles" ELSE place)
            /\ UNCHANGED <<answer, held, saved, kept>>
       [] place = "Settles" /\ open -> FALSE /\ UNCHANGED vars
  /\ UNCHANGED <<open, here, run, cut, handle>>
StopSaved(c) ==
  /\ step[c] = "Saving" /\ saved' = TRUE /\ kept' = run /\ Say(c, "Ok")
  /\ place' = (IF place = "Owed" THEN "Over" ELSE place)
  /\ UNCHANGED <<open, here, run, held, marker, cut, handle>>
StopNotSaved(c) ==
  /\ step[c] = "Saving" /\ Say(c, "Unrecorded")
  /\ UNCHANGED <<open, here, run, place, held, marker, saved, kept, cut, handle>>

FollowTurn ==
  /\ who = "Reads" /\ open /\ at = 0 /\ at' = run /\ late' = (run > 1 \/ place # "Waits")
  /\ UNCHANGED <<open, here, run, place, held, marker, saved, calls, kept, cut, told, read, res>>
Tell ==
  /\ late /\ ~told /\ told' = TRUE
  /\ UNCHANGED <<open, here, run, place, held, marker, saved, calls, kept, cut, at, late, read, res>>
Read ==
  /\ at = run /\ (late => told) /\ ~read /\ place = "Runs" /\ read' = TRUE
  /\ UNCHANGED <<open, here, run, place, held, marker, saved, calls, kept, cut, at, late, told, res>>
EndOfRun ==
  /\ at # 0 /\ res = "None" /\ (late => told) /\ (at # run \/ place \in {"Owed", "Over"})
  /\ res' = (IF at # run \/ place = "Owed" THEN "Owed" ELSE "Over")
  /\ UNCHANGED <<open, here, run, place, held, marker, saved, calls, kept, cut, at, late, told, read>>

StopStep(c) == Ask(c) \/ Act(c) \/ StopSaved(c) \/ StopNotSaved(c)
Next ==
  \/ Dispatch \/ EndsOrFails \/ CloseForRestart \/ SettleOver \/ SettleOwed \/ SettleLost
  \/ Dies \/ AnotherAgent \/ LaterMessage \/ Resume \/ HostDeclines
  \/ (\E c \in Callers: StopStep(c))
  \/ FollowTurn \/ Tell \/ Read \/ EndOfRun
Spec == Init /\ [][Next /\ UNCHANGED who]_vars

TypeOK ==
  /\ who \in {"Stops", "StopsWaitingOnly", "Reads"} /\ open \in BOOLEAN /\ here \in BOOLEAN
  /\ run \in 1..Last /\ kept \in 0..Last /\ cut \in 0..Last /\ at \in 0..Last
  /\ place \in Live \cup {"Settles", "Owed", "Over"} /\ held \in BOOLEAN
  /\ marker \in 0..2 /\ saved \in BOOLEAN
  /\ \A c \in Callers: /\ step[c] \in {"Idle", "Asked", "Saving", "Done"}
                       /\ answer[c] \in {"None", "Ok", "Ended", "Closed", "Unsupported", "Unrecorded"}
  /\ late \in BOOLEAN /\ told \in BOOLEAN /\ read \in BOOLEAN /\ res \in {"None", "Owed", "Over"}
OkMeansNeverAgain == kept # 0 => run = kept /\ place # "Owed"
EndedMeansOver == \A c \in Callers: answer[c] = "Ended" => place = "Over"
NoMeansUntouched ==
  \A c \in Callers: answer[c] \in {"Ended", "Closed", "Unsupported"} => marker # c
LateIsTold == read /\ late => told
OverIsFinal == res = "Over" => place = "Over"
OwedIsTrue == res = "Owed" => cut >= at
StopCanAnswer == \A c \in Callers:
  step[c] \in {"Asked", "Saving"} => ENABLED (Act(c) \/ StopSaved(c) \/ SettleOver)
=============================================================================
