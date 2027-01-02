--------------------------- MODULE TurnSnapshots ---------------------------
EXTENDS Naturals

Turns == 1..2
None == [is |-> "none", files |-> {}]
Kept(files) == [is |-> "kept", files |-> files]

VARIABLES turn, phase, files, wrote, looking, start, end, resumes
vars == <<turn, phase, files, wrote, looking, start, end, resumes>>

NoLook == [is |-> "no"]
Look(of, at) == [is |-> "looks", of |-> of, at |-> at, saw |-> "not yet"]
Saw(look) == [is |-> "saw", of |-> look.of, at |-> look.at, saw |-> files]

Init ==
  /\ turn = 0 /\ phase = "idle"
  /\ files = {} /\ wrote = [t \in Turns |-> {}]
  /\ looking = NoLook
  /\ start = [t \in Turns |-> None] /\ end = [t \in Turns |-> None]
  /\ resumes = 0

Send ==
  /\ phase = "idle" /\ turn < 2 /\ looking = NoLook
  /\ turn' = turn + 1 /\ phase' = "starting"
  /\ looking' = Look(turn + 1, "start")
  /\ UNCHANGED <<files, wrote, start, end, resumes>>

Reads ==
  /\ looking.is = "looks"
  /\ looking' = Saw(looking)
  /\ UNCHANGED <<turn, phase, files, wrote, start, end, resumes>>

InTime == phase = "starting" /\ looking.of = turn
KeepStart ==
  /\ looking.is = "saw" /\ looking.at = "start"
  /\ looking' = NoLook
  /\ start' = IF InTime THEN [start EXCEPT ![looking.of] = Kept(looking.saw)] ELSE start
  /\ phase' = IF InTime THEN "running" ELSE phase
  /\ UNCHANGED <<turn, files, wrote, end, resumes>>
WaitedLongEnough ==
  /\ phase = "starting"
  /\ phase' = "running"
  /\ UNCHANGED <<turn, files, wrote, looking, start, end, resumes>>

AgentWrites(piece) ==
  /\ phase = "running"
  /\ <<turn, piece>> \notin files
  /\ files' = files \cup {<<turn, piece>>}
  /\ wrote' = [wrote EXCEPT ![turn] = @ \cup {<<turn, piece>>}]
  /\ UNCHANGED <<turn, phase, looking, start, end, resumes>>
PersonWrites ==
  /\ <<0, "one">> \notin files /\ turn = 1
  /\ files' = files \cup {<<0, "one">>}
  /\ UNCHANGED <<turn, phase, wrote, looking, start, end, resumes>>

Ends ==
  /\ phase = "running" /\ looking = NoLook
  /\ phase' = "ending"
  /\ looking' = Look(turn, "end")
  /\ UNCHANGED <<turn, files, wrote, start, end, resumes>>
EndsWhileStartIsRead ==
  /\ phase = "running" /\ looking # NoLook /\ looking.at = "start"
  /\ phase' = "ending"
  /\ UNCHANGED <<turn, files, wrote, looking, start, end, resumes>>
ThenReadsTheEnd ==
  /\ phase = "ending" /\ looking = NoLook
  /\ looking' = Look(turn, "end")
  /\ UNCHANGED <<turn, phase, files, wrote, start, end, resumes>>
KeepEnd ==
  /\ looking.is = "saw" /\ looking.at = "end"
  /\ looking' = NoLook
  /\ end' = IF start[looking.of] = None THEN end
                                        ELSE [end EXCEPT ![looking.of] = Kept(looking.saw)]
  /\ phase' = "idle"
  /\ UNCHANGED <<turn, files, wrote, start, resumes>>
CannotRead ==
  /\ looking # NoLook
  /\ looking' = NoLook
  /\ phase' = IF looking.at = "end" THEN "idle"
              ELSE IF InTime THEN "running" ELSE phase
  /\ UNCHANGED <<turn, files, wrote, start, end, resumes>>

NessaStops ==
  /\ phase \in {"starting", "running", "ending"} /\ turn = 1 /\ resumes = 0
  /\ looking' = NoLook
  /\ resumes' = 1
  /\ \/ phase' = "idle"
     \/ phase \in {"starting", "running"} /\ phase' = "running"
  /\ UNCHANGED <<turn, files, wrote, start, end>>

ResumesAfterItsEnd ==
  /\ phase = "idle" /\ turn = 1 /\ resumes = 0 /\ looking = NoLook
  /\ phase' = "running"
  /\ resumes' = 1
  /\ end' = [end EXCEPT ![turn] = None]
  /\ UNCHANGED <<turn, files, wrote, looking, start>>

Next ==
  \/ Send \/ Reads \/ KeepStart \/ WaitedLongEnough
  \/ AgentWrites("one")
  \/ PersonWrites
  \/ Ends \/ EndsWhileStartIsRead \/ ThenReadsTheEnd \/ KeepEnd
  \/ CannotRead \/ NessaStops \/ ResumesAfterItsEnd
Spec == Init /\ [][Next]_vars

IsShown(t) == start[t] # None /\ end[t] # None
Shown(t) == end[t].files \ start[t].files

TypeOK ==
  /\ turn \in 0..2 /\ phase \in {"idle", "starting", "running", "ending"}
  /\ looking.is \in {"no", "looks", "saw"}
StartHasNothingOfTheTurn ==
  \A t \in Turns : start[t] # None => start[t].files \cap wrote[t] = {}
EndHasAllOfTheTurn ==
  \A t \in Turns : end[t] # None => wrote[t] \subseteq end[t].files
EndHasNothingLater ==
  \A t \in Turns : end[t] # None => \A later \in Turns : later > t => end[t].files \cap wrote[later] = {}
MissingIsNotEmpty ==
  \A t \in Turns : (IsShown(t) /\ Shown(t) = {}) => wrote[t] = {}
OneTurnAtATime ==
  \A t \in Turns : t > turn => wrote[t] = {} /\ start[t] = None /\ end[t] = None
=============================================================================
