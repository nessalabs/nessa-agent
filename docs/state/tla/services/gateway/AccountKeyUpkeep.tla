---- MODULE AccountKeyUpkeep ----
\* Whom the gateway works for on the account key, and when. The vault holds who
\* is signed in, and can be locked and opened at any time. The gateway keeps a
\* copy of who that is beside the vault, because every call asks for it and a
\* vault read takes time. A vault that is opened can be another one, with
\* someone else signed in.
\* Work is what the person's own change here left to do, such as locking keys
\* again. What another device left is found by looking now and then, so no rule
\* speaks of it. A run can fail, and waits. A signal, such as the person's own
\* change, cuts that wait short. The service can ask for a pause in any answer,
\* also to what the person did here. That pause belongs to their account and
\* ends with its time only.
\* Each run of the model looks at one part: whom it works for, or when.
EXTENDS Naturals

CONSTANTS People, MaxOpened

DropLateReads == TRUE
ForgetOnChange == TRUE
CheckWhichOpening == TRUE
CarryWhoAsked == TRUE
TakeTheSignalFirst == TRUE
PauseAfterFailure == TRUE
KeepTheServicesPause == TRUE
HearEveryAnswer == TRUE
StopWhereAsked == TRUE
KeepThePauseWithTheAccount == TRUE
IgnoreAnothersRun == TRUE

VARIABLES
  signedIn,  \* who the vault says is signed in, 0 for nobody
  open,      \* the vault is open
  opened,    \* the number of this opening of the vault
  held,      \* whom the gateway holds beside the vault, and from which opening
  reading,   \* a vault read under way, and whether the sign-in changed since
  asking,    \* a change that waits for its turn, who asked and in which opening
  misplaced, \* a change was made for someone who did not ask for it
  work,      \* this gateway knows of something left to do for them
  signal,    \* the loop was told to look
  run,       \* whom the run under way is for, 0 for none
  sawAll,    \* the run under way started after the last work appeared
  pause,     \* why the loop waits, "none" when its time is up
  pausedFor, \* whose run caused the pause
  owes,      \* the next run has to wait, because the last one failed
  asked,     \* accounts for which a pause the service named still lasts
  heard,     \* accounts the gateway keeps such a pause for
  rushed,    \* a run started before that pause had passed
  part       \* what this run looks at, "who" or "when"
vars == <<signedIn, open, opened, held, reading, asking, misplaced, work, signal, run,
          sawAll, pause, pausedFor, owes, asked, heard, rushed, part>>

Nobody == [who |-> 0, opened |-> 0]
NoRead == [who |-> 0, opened |-> 0, isCurrent |-> FALSE]
Pauses == {"none", "rest", "failed"}

TypeOK ==
  /\ signedIn \in 0..People
  /\ open \in BOOLEAN
  /\ opened \in 1..MaxOpened
  /\ held \in [who : 0..People, opened : 0..MaxOpened]
  /\ reading \in [who : 0..People, opened : 0..MaxOpened, isCurrent : BOOLEAN]
  /\ asking \in [who : 0..People, opened : 0..MaxOpened]
  /\ misplaced \in BOOLEAN
  /\ work \in BOOLEAN
  /\ signal \in BOOLEAN
  /\ run \in 0..People
  /\ sawAll \in BOOLEAN
  /\ pause \in Pauses
  /\ pausedFor \in 0..People
  /\ owes \in BOOLEAN
  /\ asked \in SUBSET (1..People)
  /\ heard \in SUBSET (1..People)
  /\ rushed \in BOOLEAN
  /\ part \in {"who", "when"}

Init ==
  /\ signedIn = 0
  /\ open = TRUE
  /\ opened = 1
  /\ held = Nobody
  /\ reading = NoRead
  /\ asking = Nobody
  /\ misplaced = FALSE
  /\ work = FALSE
  /\ signal = FALSE
  /\ run = 0
  /\ sawAll = FALSE
  /\ pause = "none"
  /\ pausedFor = 0
  /\ owes = FALSE
  /\ asked = {}
  /\ heard = {}
  /\ rushed = FALSE
  /\ part \in {"who", "when"}

keep_when == <<work, signal, run, sawAll, pause, pausedFor, owes, asked, heard,
               rushed>>
keep_change == <<asking, misplaced>>
keep_who == <<open, opened, held, reading, keep_change>>

\* Whom a call is made for, asked again after every answer.
Present ==
  IF open /\ (CheckWhichOpening => held.opened = opened) THEN held.who ELSE 0

SignsInOrOut(person) ==
  /\ open
  /\ person # signedIn
  /\ signedIn' = person
  /\ held' = IF ForgetOnChange THEN Nobody ELSE held
  /\ reading' = [reading EXCEPT !.isCurrent = FALSE]
  /\ UNCHANGED <<open, opened, keep_change, keep_when>>

Locks ==
  /\ open
  /\ open' = FALSE
  /\ UNCHANGED <<signedIn, opened, held, reading, keep_change, keep_when>>

Opens(person) ==
  /\ ~open
  /\ opened < MaxOpened
  /\ open' = TRUE
  /\ opened' = opened + 1
  /\ signedIn' = person
  /\ UNCHANGED <<held, reading, keep_change, keep_when>>

StartsReading ==
  /\ open
  /\ reading = NoRead
  /\ signedIn # 0
  /\ reading' = [who |-> signedIn, opened |-> opened, isCurrent |-> TRUE]
  /\ UNCHANGED <<signedIn, open, opened, held, keep_change, keep_when>>

EndsReading ==
  /\ reading # NoRead
  /\ reading' = NoRead
  /\ held' = IF reading.isCurrent \/ ~DropLateReads
             THEN [who |-> reading.who, opened |-> reading.opened]
             ELSE held
  /\ UNCHANGED <<signedIn, open, opened, keep_change, keep_when>>

\* The person asks for a change here. It waits while another call has the turn.
Asks ==
  /\ asking = Nobody
  /\ Present # 0
  /\ asking' = [who |-> Present, opened |-> opened]
  /\ UNCHANGED <<signedIn, open, opened, held, reading, misplaced, keep_when>>

GetsItsTurn ==
  /\ asking # Nobody
  /\ asking' = Nobody
  /\ LET isTheirs == Present = asking.who /\ opened = asking.opened
         isMade == Present # 0 /\ (CarryWhoAsked => isTheirs)
     IN misplaced' = (misplaced \/ (isMade /\ ~isTheirs))
  /\ UNCHANGED <<signedIn, open, opened, held, reading, keep_when>>

\* The vault was opened again, or someone signed in or out. What was planned
\* before does not hold for it.
Begins(person) ==
  /\ signedIn' = person
  /\ work' \in {work /\ person = signedIn, person # 0}
  /\ signal' = TRUE
  /\ sawAll' = FALSE
  /\ pause' = "none"
  /\ pausedFor' = 0
  /\ owes' = FALSE
  /\ heard' = IF KeepThePauseWithTheAccount THEN heard ELSE {}
  /\ UNCHANGED <<run, asked, rushed, keep_who>>

WorkAppearsHere ==
  /\ signedIn # 0
  /\ work' = TRUE
  /\ signal' = TRUE
  /\ sawAll' = FALSE
  /\ owes' = FALSE
  /\ UNCHANGED <<signedIn, run, pause, pausedFor, asked, heard, rushed, keep_who>>

\* The answer to what the person did here names a pause.
PersonIsAskedToWait ==
  /\ signedIn # 0
  /\ asked' = asked \cup {signedIn}
  /\ heard' = IF HearEveryAnswer THEN heard \cup {signedIn} ELSE heard
  /\ signal' = TRUE
  /\ owes' = FALSE
  /\ UNCHANGED <<signedIn, work, run, sawAll, pause, pausedFor, rushed, keep_who>>

TimeIsUp ==
  /\ pause # "none"
  /\ pause' = "none"
  /\ pausedFor' = 0
  /\ owes' = FALSE
  /\ UNCHANGED <<signedIn, work, signal, run, sawAll, asked, heard, rushed, keep_who>>

ServicePauseEnds(person) ==
  /\ person \in asked
  /\ asked' = asked \ {person}
  /\ heard' = heard \ {person}
  /\ UNCHANGED <<signedIn, work, signal, run, sawAll, pause, pausedFor, owes, rushed,
                 keep_who>>

Starts ==
  /\ run = 0
  /\ signedIn # 0
  /\ pause = "none" \/ signal
  /\ signedIn \notin heard \/ (signal /\ ~KeepTheServicesPause)
  /\ run' = signedIn
  /\ sawAll' = TRUE
  /\ signal' = IF TakeTheSignalFirst THEN FALSE ELSE signal
  /\ rushed' = (rushed \/ owes \/ signedIn \in asked)
  /\ UNCHANGED <<signedIn, work, pause, pausedFor, owes, asked, heard, keep_who>>

\* How a run ends for the person who is still signed in.
PausesFor(why) ==
  /\ pause' = why
  /\ pausedFor' = run
  /\ signal' = IF TakeTheSignalFirst THEN signal ELSE FALSE

EndsForAnother ==
  /\ run \notin {0, signedIn}
  /\ run' = 0
  /\ IF IgnoreAnothersRun
     THEN UNCHANGED <<signal, pause, pausedFor>>
     ELSE PausesFor("rest")
  /\ UNCHANGED <<signedIn, work, sawAll, owes, asked, heard, rushed, keep_who>>

Finishes ==
  /\ run # 0
  /\ run = signedIn
  /\ run' = 0
  /\ work' = (work /\ ~sawAll)
  /\ owes' = FALSE
  /\ PausesFor("rest")
  /\ UNCHANGED <<signedIn, sawAll, asked, heard, rushed, keep_who>>

Fails ==
  /\ run # 0
  /\ run = signedIn
  /\ run' = 0
  /\ owes' = ~signal
  /\ PausesFor(IF PauseAfterFailure THEN "failed" ELSE "none")
  /\ UNCHANGED <<signedIn, work, sawAll, asked, heard, rushed, keep_who>>

\* A run makes many calls. It looks at the pause again before each piece of work.
RunGoesOn ==
  /\ run # 0
  /\ StopWhereAsked => run \notin heard
  /\ rushed' = (rushed \/ run \in asked)
  /\ UNCHANGED <<signedIn, work, signal, run, sawAll, pause, pausedFor, owes, asked,
                 heard, keep_who>>

\* A call of the run under way is answered with a pause.
RunIsAskedToWait ==
  /\ run # 0
  /\ asked' = asked \cup {run}
  /\ heard' = heard \cup {run}
  /\ UNCHANGED <<signedIn, work, signal, run, sawAll, pause, pausedFor, owes, rushed,
                 keep_who>>

WhomItWorksFor ==
  \/ \E person \in 0..People: SignsInOrOut(person) \/ Opens(person)
  \/ Locks
  \/ StartsReading
  \/ EndsReading
  \/ Asks
  \/ GetsItsTurn

WhenItWorks ==
  \/ \E person \in 0..People: Begins(person) \/ ServicePauseEnds(person)
  \/ WorkAppearsHere
  \/ PersonIsAskedToWait
  \/ TimeIsUp
  \/ Starts
  \/ EndsForAnother
  \/ Finishes
  \/ Fails
  \/ RunIsAskedToWait
  \/ RunGoesOn

\* A run ends where it went wrong, which keeps the broken versions small.
Next ==
  /\ ~rushed /\ ~misplaced
  /\ part = "who" => Present \in {0, signedIn}
  /\ UNCHANGED part
  /\ IF part = "who" THEN WhomItWorksFor ELSE WhenItWorks

Spec == Init /\ [][Next]_vars

\* Must be reachable: a probe expects each to break.
NeverHeldAgain == ~(Present = 2 /\ opened = MaxOpened)
NeverDoneAfterFailing == ~(pause = "failed" /\ signal /\ work)
NeverPausedForTwo == ~(heard = 1..People)

\* A call is made only for the person who is signed in now.
WorksOnlyForThePresent == part = "who" => Present \in {0, signedIn}

\* A change is made for the person who asked, in the vault opening they asked in.
ChangesTheAskersOnly == ~misplaced

\* Work this gateway knows of is always under way, or has a time it is tried.
KnownWorkIsPickedUp == work => signal \/ run = signedIn \/ pause # "rest"

\* After a failure the loop waits, or was told to look. A pause the service
\* named for the account always passes first, also within a run.
NeverRushed == ~rushed

\* One person's failures never hold up the next person.
PauseIsForThePresent == part = "when" /\ pause # "none" => pausedFor = signedIn
====
