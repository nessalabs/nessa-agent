---- MODULE AccountKeyUpkeep ----
\* Whom the gateway works for on the account key, and when. The vault holds who
\* is signed in, and can be locked and opened at any time. The gateway keeps a
\* copy of who that is beside the vault, because every call asks for it and a
\* vault read takes time. A vault that is opened can be another one, with
\* someone else signed in.
\* Work is what the person's own change here left to do, such as locking keys
\* again. What another device left is found by looking now and then, so no rule
\* speaks of it. A run can fail, and the service can ask for a pause. A signal,
\* such as the person's own change, cuts short every pause but that one.
\* Each run of the model looks at one part: whom it works for, or when.
EXTENDS Naturals

CONSTANTS People, MaxOpened

DropLateReads == TRUE
ForgetOnChange == TRUE
CheckWhichOpening == TRUE
TakeTheSignalFirst == TRUE
PauseAfterFailure == TRUE
KeepTheServicesPause == TRUE
IgnoreAnothersRun == TRUE

VARIABLES
  signedIn,  \* who the vault says is signed in, 0 for nobody
  open,      \* the vault is open
  opened,    \* the number of this opening of the vault
  held,      \* whom the gateway holds beside the vault, and from which opening
  reading,   \* a vault read under way, and whether the sign-in changed since
  work,      \* this gateway knows of something left to do for them
  signal,    \* the loop was told to look
  run,       \* whom the run under way is for, 0 for none
  sawAll,    \* the run under way started after the last work appeared
  pause,     \* why the loop waits, "none" when its time is up
  pausedFor, \* whose run caused the pause
  owes,      \* the pause that has to pass before the next run
  rushed,    \* a run started before that pause had passed
  part       \* what this run looks at, "who" or "when"
vars == <<signedIn, open, opened, held, reading, work, signal, run,
          sawAll, pause, pausedFor, owes, rushed, part>>

Nobody == [who |-> 0, opened |-> 0]
NoRead == [who |-> 0, opened |-> 0, isCurrent |-> FALSE]
Pauses == {"none", "rest", "failed", "asked"}

TypeOK ==
  /\ signedIn \in 0..People
  /\ open \in BOOLEAN
  /\ opened \in 1..MaxOpened
  /\ held \in [who : 0..People, opened : 0..MaxOpened]
  /\ reading \in [who : 0..People, opened : 0..MaxOpened, isCurrent : BOOLEAN]
  /\ work \in BOOLEAN
  /\ signal \in BOOLEAN
  /\ run \in 0..People
  /\ sawAll \in BOOLEAN
  /\ pause \in Pauses
  /\ pausedFor \in 0..People
  /\ owes \in {"none", "failed", "asked"}
  /\ rushed \in BOOLEAN
  /\ part \in {"who", "when"}

Init ==
  /\ signedIn = 0
  /\ open = TRUE
  /\ opened = 1
  /\ held = Nobody
  /\ reading = NoRead
  /\ work = FALSE
  /\ signal = FALSE
  /\ run = 0
  /\ sawAll = FALSE
  /\ pause = "none"
  /\ pausedFor = 0
  /\ owes = "none"
  /\ rushed = FALSE
  /\ part \in {"who", "when"}

keep_when == <<work, signal, run, sawAll, pause, pausedFor, owes, rushed>>
keep_who == <<open, opened, held, reading>>

\* Whom a call is made for, asked again after every answer.
Present ==
  IF open /\ (CheckWhichOpening => held.opened = opened) THEN held.who ELSE 0

SignsInOrOut(person) ==
  /\ open
  /\ person # signedIn
  /\ signedIn' = person
  /\ held' = IF ForgetOnChange THEN Nobody ELSE held
  /\ reading' = [reading EXCEPT !.isCurrent = FALSE]
  /\ UNCHANGED <<open, opened, keep_when>>

Locks ==
  /\ open
  /\ open' = FALSE
  /\ UNCHANGED <<signedIn, opened, held, reading, keep_when>>

Opens(person) ==
  /\ ~open
  /\ opened < MaxOpened
  /\ open' = TRUE
  /\ opened' = opened + 1
  /\ signedIn' = person
  /\ UNCHANGED <<held, reading, keep_when>>

StartsReading ==
  /\ open
  /\ reading = NoRead
  /\ signedIn # 0
  /\ reading' = [who |-> signedIn, opened |-> opened, isCurrent |-> TRUE]
  /\ UNCHANGED <<signedIn, open, opened, held, keep_when>>

EndsReading ==
  /\ reading # NoRead
  /\ reading' = NoRead
  /\ held' = IF reading.isCurrent \/ ~DropLateReads
             THEN [who |-> reading.who, opened |-> reading.opened]
             ELSE held
  /\ UNCHANGED <<signedIn, open, opened, keep_when>>

\* Someone else is signed in now, or nobody. What was planned is not theirs.
Changes(person) ==
  /\ person # signedIn
  /\ signedIn' = person
  /\ work' \in {FALSE, person # 0}
  /\ signal' = TRUE
  /\ sawAll' = FALSE
  /\ pause' = "none"
  /\ pausedFor' = 0
  /\ owes' = "none"
  /\ UNCHANGED <<run, rushed, keep_who>>

WorkAppearsHere ==
  /\ signedIn # 0
  /\ work' = TRUE
  /\ signal' = TRUE
  /\ sawAll' = FALSE
  /\ owes' = IF owes = "asked" THEN owes ELSE "none"
  /\ UNCHANGED <<signedIn, run, pause, pausedFor, rushed, keep_who>>

TimeIsUp ==
  /\ pause # "none"
  /\ pause' = "none"
  /\ pausedFor' = 0
  /\ owes' = "none"
  /\ UNCHANGED <<signedIn, work, signal, run, sawAll, rushed, keep_who>>

Starts ==
  /\ run = 0
  /\ signedIn # 0
  /\ \/ pause = "none"
     \/ signal /\ (KeepTheServicesPause => pause # "asked")
  /\ run' = signedIn
  /\ sawAll' = TRUE
  /\ signal' = IF TakeTheSignalFirst THEN FALSE ELSE signal
  /\ rushed' = (rushed \/ owes # "none")
  /\ UNCHANGED <<signedIn, work, pause, pausedFor, owes, keep_who>>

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
  /\ UNCHANGED <<signedIn, work, sawAll, owes, rushed, keep_who>>

Finishes ==
  /\ run # 0
  /\ run = signedIn
  /\ run' = 0
  /\ work' = (work /\ ~sawAll)
  /\ owes' = "none"
  /\ PausesFor("rest")
  /\ UNCHANGED <<signedIn, sawAll, rushed, keep_who>>

Fails(why) ==
  /\ run # 0
  /\ run = signedIn
  /\ run' = 0
  /\ owes' = IF why = "failed" /\ signal THEN "none" ELSE why
  /\ PausesFor(IF PauseAfterFailure THEN why ELSE "none")
  /\ UNCHANGED <<signedIn, work, sawAll, rushed, keep_who>>

WhomItWorksFor ==
  \/ \E person \in 0..People: SignsInOrOut(person) \/ Opens(person)
  \/ Locks
  \/ StartsReading
  \/ EndsReading

WhenItWorks ==
  \/ \E person \in 0..People: Changes(person)
  \/ WorkAppearsHere
  \/ TimeIsUp
  \/ Starts
  \/ EndsForAnother
  \/ Finishes
  \/ Fails("failed")
  \/ Fails("asked")

Next ==
  /\ UNCHANGED part
  /\ IF part = "who" THEN WhomItWorksFor ELSE WhenItWorks

Spec == Init /\ [][Next]_vars

\* Must be reachable: a probe expects each to break.
NeverHeldAgain == ~(Present = 2 /\ opened = MaxOpened)
NeverDoneAfterFailing == ~(pause = "failed" /\ signal /\ work)

\* A call is made only for the person who is signed in now.
WorksOnlyForThePresent == part = "who" => Present \in {0, signedIn}

\* Work this gateway knows of is always under way, or has a time it is tried.
KnownWorkIsPickedUp == work => signal \/ run = signedIn \/ pause # "rest"

\* After a failure the loop waits, or was told to look. A pause the service
\* asked for always passes first.
NeverRushed == ~rushed

\* One person's failures never hold up the next person.
PauseIsForThePresent == part = "when" /\ pause # "none" => pausedFor = signedIn
====
