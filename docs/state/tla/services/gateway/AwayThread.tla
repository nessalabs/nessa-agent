---------------------------- MODULE AwayThread ----------------------------
EXTENDS Naturals, FiniteSets

CONSTANTS Threads, Most

VARIABLES turn, work, latest, held, vm, far, done, asked, wrong
vars == <<turn, work, latest, held, vm, far, done, asked, wrong>>

Init ==
  /\ turn = [t \in Threads |-> "idle"]
  /\ work = [t \in Threads |-> "home"]
  /\ latest = [t \in Threads |-> "here"]
  /\ held = [t \in Threads |-> FALSE]
  /\ vm = [t \in Threads |-> "none"]
  /\ far = [t \in Threads |-> "rests"]
  /\ done = [t \in Threads |-> FALSE]
  /\ asked = [t \in Threads |-> FALSE]
  /\ wrong = "nothing"

Holding == {t \in Threads : held[t]}
Room == Cardinality(Holding) < Most
Note(bad, what) == wrong' = IF bad THEN what ELSE wrong

Begin(t) ==
  /\ turn[t] = "idle"
  /\ turn' = [turn EXCEPT ![t] = "running"]
  /\ done' = [done EXCEPT ![t] = FALSE]
  /\ UNCHANGED <<work, latest, held, vm, far, asked, wrong>>
Reserve(t) ==
  /\ turn[t] = "running" /\ ~held[t] /\ Room
  /\ held' = [held EXCEPT ![t] = TRUE]
  /\ asked' = [asked EXCEPT ![t] = FALSE]
  /\ UNCHANGED <<turn, work, latest, vm, far, done, wrong>>
Make(t) ==
  /\ turn[t] = "running" /\ held[t] /\ work[t] = "home" /\ vm[t] = "none"
  /\ vm' = [vm EXCEPT ![t] = "running"]
  /\ UNCHANGED <<turn, work, latest, held, far, done, asked, wrong>>
Wake(t) ==
  /\ vm[t] = "stopped" /\ (turn[t] = "running" \/ work[t] # "home")
  /\ vm' = [vm EXCEPT ![t] = "running"]
  /\ UNCHANGED <<turn, work, latest, held, far, done, asked, wrong>>

SaveGoing(t) ==
  /\ turn[t] = "running" /\ work[t] = "home" /\ vm[t] = "running"
  /\ work' = [work EXCEPT ![t] = "going"]
  /\ UNCHANGED <<turn, latest, held, vm, far, done, asked, wrong>>
Arrive(t) ==
  /\ work[t] = "going" /\ vm[t] = "running"
  /\ latest' = [latest EXCEPT ![t] = "there"]
  /\ UNCHANGED <<turn, work, held, vm, far, done, asked, wrong>>
SaveThere(t) ==
  /\ work[t] = "going" /\ latest[t] = "there"
  /\ work' = [work EXCEPT ![t] = "there"]
  /\ UNCHANGED <<turn, latest, held, vm, far, done, asked, wrong>>
Start(t) ==
  /\ turn[t] = "running" /\ work[t] = "there" /\ vm[t] = "running" /\ far[t] = "rests"
  /\ far' = [far EXCEPT ![t] = "runs"]
  /\ UNCHANGED <<turn, work, latest, held, vm, done, asked, wrong>>
StopFar(t) ==
  /\ work[t] = "there" /\ far[t] # "rests" /\ vm[t] = "running"
  /\ far' = [far EXCEPT ![t] = "rests"]
  /\ UNCHANGED <<turn, work, latest, held, vm, done, asked, wrong>>
SaveReturning(t) ==
  /\ work[t] = "there" /\ far[t] = "rests" /\ vm[t] = "running"
  /\ work' = [work EXCEPT ![t] = "returning"]
  /\ UNCHANGED <<turn, latest, held, vm, far, done, asked, wrong>>
ComeHome(t) ==
  /\ work[t] = "returning" /\ vm[t] = "running"
  /\ latest' = [latest EXCEPT ![t] = "here"]
  /\ UNCHANGED <<turn, work, held, vm, far, done, asked, wrong>>
SaveHome(t) ==
  /\ work[t] = "returning" /\ latest[t] = "here"
  /\ work' = [work EXCEPT ![t] = "home"]
  /\ UNCHANGED <<turn, latest, held, vm, far, done, asked, wrong>>
SendRefused(t) ==
  /\ work[t] = "going" /\ latest[t] = "here"
  /\ work' = [work EXCEPT ![t] = "home"]
  /\ UNCHANGED <<turn, latest, held, vm, far, done, asked, wrong>>
ReturnRefused(t) ==
  /\ work[t] = "returning" /\ latest[t] = "there" /\ vm[t] = "running"
  /\ work' = [work EXCEPT ![t] = "there"]
  /\ UNCHANGED <<turn, latest, held, vm, far, done, asked, wrong>>
EndWell(t) ==
  /\ turn[t] = "running" /\ work[t] = "home"
  /\ turn' = [turn EXCEPT ![t] = "idle"]
  /\ Note(latest[t] # "here", "said home")
  /\ UNCHANGED <<work, latest, held, vm, far, done, asked>>

StopMachine(t) ==
  /\ turn[t] = "idle" /\ held[t] /\ vm[t] = "running"
  /\ vm' = [vm EXCEPT ![t] = "stopped"]
  /\ far' = [far EXCEPT ![t] = IF @ = "runs" THEN "owes" ELSE @]
  /\ Note(turn[t] = "running", "stopped at work")
  /\ UNCHANGED <<turn, work, latest, held, done, asked>>
Delete(t) ==
  /\ turn[t] = "idle" /\ done[t] /\ held[t] /\ vm[t] # "none" /\ work[t] = "home"
  /\ vm' = [vm EXCEPT ![t] = "none"]
  /\ far' = [far EXCEPT ![t] = "rests"]
  /\ Note(latest[t] # "here" \/ turn[t] = "running", "work deleted")
  /\ UNCHANGED <<turn, work, latest, held, done, asked>>
LetGo(t) ==
  /\ turn[t] = "idle" /\ held[t] /\ vm[t] = "none" /\ work[t] = "home" /\ (done[t] \/ asked[t])
  /\ held' = [held EXCEPT ![t] = FALSE]
  /\ UNCHANGED <<turn, work, latest, vm, far, done, asked, wrong>>
GiveUp(t) ==
  /\ held[t] /\ vm[t] = "none" /\ work[t] # "home"
  /\ work' = [work EXCEPT ![t] = "home"]
  /\ latest' = [latest EXCEPT ![t] = "here"]
  /\ Note(~asked[t], "work given up")
  /\ UNCHANGED <<turn, held, vm, far, done, asked>>

FarEnds(t) ==
  /\ far[t] # "rests" /\ vm[t] = "running" /\ far' = [far EXCEPT ![t] = "rests"]
  /\ UNCHANGED <<turn, work, latest, held, vm, done, asked, wrong>>
FarFails(t) ==
  /\ far[t] = "runs" /\ far' = [far EXCEPT ![t] = "owes"]
  /\ UNCHANGED <<turn, work, latest, held, vm, done, asked, wrong>>
FarTriesAgain(t) ==
  /\ far[t] = "owes" /\ vm[t] = "running" /\ far' = [far EXCEPT ![t] = "runs"]
  /\ UNCHANGED <<turn, work, latest, held, vm, done, asked, wrong>>
Cut(t) ==
  /\ turn[t] = "running" /\ turn' = [turn EXCEPT ![t] = "idle"]
  /\ UNCHANGED <<work, latest, held, vm, far, done, asked, wrong>>
Done(t) ==
  /\ turn[t] = "idle" /\ ~done[t] /\ done' = [done EXCEPT ![t] = TRUE]
  /\ UNCHANGED <<turn, work, latest, held, vm, far, asked, wrong>>
PersonRemoves(t) ==
  /\ vm[t] # "none"
  /\ vm' = [vm EXCEPT ![t] = "none"] /\ far' = [far EXCEPT ![t] = "rests"]
  /\ asked' = [asked EXCEPT ![t] = TRUE]
  /\ UNCHANGED <<turn, work, latest, held, done, wrong>>

Nessa(t) ==
  \/ Reserve(t) \/ Make(t) \/ Wake(t) \/ SaveGoing(t) \/ Arrive(t) \/ SaveThere(t)
  \/ Start(t) \/ StopFar(t) \/ SaveReturning(t) \/ ComeHome(t) \/ SaveHome(t)
  \/ SendRefused(t) \/ ReturnRefused(t) \/ EndWell(t) \/ StopMachine(t) \/ Delete(t) \/ LetGo(t) \/ GiveUp(t)
World(t) == Begin(t) \/ FarEnds(t) \/ FarFails(t) \/ FarTriesAgain(t) \/ Cut(t) \/ Done(t) \/ PersonRemoves(t)
Next == \E t \in Threads : Nessa(t) \/ World(t)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ turn \in [Threads -> {"idle", "running"}]
  /\ work \in [Threads -> {"home", "going", "there", "returning"}]
  /\ latest \in [Threads -> {"here", "there"}]
  /\ held \in [Threads -> BOOLEAN]
  /\ vm \in [Threads -> {"none", "running", "stopped"}]
  /\ far \in [Threads -> {"rests", "runs", "owes"}]
  /\ done \in [Threads -> BOOLEAN]
  /\ asked \in [Threads -> BOOLEAN]

NeverMoreThanAllowed == Cardinality({t \in Threads : vm[t] # "none"}) <= Most
NothingRunsUnseen == \A t \in Threads : vm[t] # "none" => held[t]
Scope == wrong = "nothing" /\ NeverMoreThanAllowed /\ NothingRunsUnseen
WorksOnTheLatest == \A t \in Threads : far[t] = "runs" => latest[t] = "there"
WorkIsNeverDeleted == wrong \notin {"work deleted", "work given up"}
NeverStoppedAtWork == wrong # "stopped at work"
HomeIsTrue == wrong # "said home"
DoneMachineGoes ==
  \A t \in Threads :
    (turn[t] = "idle" /\ done[t] /\ held[t]) =>
      ENABLED (Wake(t) \/ StopFar(t) \/ Arrive(t) \/ SaveThere(t) \/ SaveReturning(t) \/ ComeHome(t)
               \/ SaveHome(t) \/ Delete(t) \/ LetGo(t) \/ GiveUp(t))
=============================================================================
