---- MODULE StandardSignInProbe ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxLaunches, MaxWorld, MaxAsks

VARIABLES launch, signedIn, worldAt, run, owed, kept, askedAtMs, seenIn, routeStarts, asks, readsAt

vars == <<launch, signedIn, worldAt, run, owed, kept, askedAtMs, seenIn, routeStarts, asks, readsAt>>

Answers == {"in", "out", "unknown"}

NoRun == [on |-> FALSE, read |-> FALSE, launch |-> 0, saw |-> FALSE, at |-> 0]

TypeOK ==
    /\ launch \in 0..MaxLaunches
    /\ signedIn \in BOOLEAN
    /\ worldAt \in 0..MaxWorld
    /\ run \in [on : BOOLEAN, read : BOOLEAN, launch : 0..MaxLaunches, saw : BOOLEAN, at : 0..MaxWorld]
    /\ owed \in BOOLEAN
    /\ kept \in [has : BOOLEAN, launch : 0..MaxLaunches, answer : Answers, at : 0..MaxWorld]
    /\ askedAtMs \in 0..MaxWorld
    /\ seenIn \subseteq 0..MaxLaunches
    /\ routeStarts \in Nat
    /\ asks \in 0..MaxAsks
    /\ readsAt \in 0..MaxAsks

Init ==
    /\ launch = 0
    /\ signedIn \in BOOLEAN
    /\ worldAt = 0
    /\ run = NoRun
    /\ owed = FALSE
    /\ kept = [has |-> FALSE, launch |-> 0, answer |-> "unknown", at |-> 0]
    /\ askedAtMs = 0
    /\ seenIn = {}
    /\ routeStarts = 0
    /\ asks = 0
    /\ readsAt = 0

Ready == kept.has /\ kept.launch = launch /\ kept.answer = "in"

Settled == ~run.on /\ ~owed

Starting == [on |-> TRUE, read |-> FALSE, launch |-> launch, saw |-> FALSE, at |-> 0]

StartOrOwe ==
    IF run.on
      THEN /\ owed' = TRUE
           /\ UNCHANGED run
      ELSE /\ run' = Starting
           /\ UNCHANGED owed

Recheck ==
    /\ asks < MaxAsks
    /\ asks' = asks + 1
    /\ askedAtMs' = worldAt
    /\ StartOrOwe
    /\ UNCHANGED <<launch, signedIn, worldAt, kept, seenIn, routeStarts, readsAt>>

AnsweredForLaunch == kept.has /\ kept.launch = launch

StatusRead ==
    /\ asks < MaxAsks
    /\ ~run.on
    /\ ~AnsweredForLaunch
    /\ asks' = asks + 1
    /\ readsAt' = readsAt + 1
    /\ askedAtMs' = worldAt
    /\ run' = Starting
    /\ UNCHANGED <<launch, signedIn, worldAt, owed, kept, seenIn, routeStarts>>

Observe ==
    /\ run.on /\ ~run.read
    /\ run' = [run EXCEPT !.read = TRUE, !.saw = signedIn, !.at = worldAt]
    /\ seenIn' = IF signedIn THEN seenIn \cup {run.launch} ELSE seenIn
    /\ UNCHANGED <<launch, signedIn, worldAt, owed, kept, askedAtMs, routeStarts, asks, readsAt>>

Restart ==
    IF owed
      THEN /\ run' = Starting
           /\ owed' = FALSE
      ELSE /\ run' = NoRun
           /\ UNCHANGED owed

Land ==
    /\ run.on /\ run.read
    /\ kept' = [has |-> TRUE, launch |-> run.launch,
                answer |-> IF run.saw THEN "in" ELSE "out", at |-> run.at]
    /\ Restart
    /\ UNCHANGED <<launch, signedIn, worldAt, askedAtMs, seenIn, routeStarts, asks, readsAt>>

LandUndetermined ==
    /\ run.on
    /\ kept' = [has |-> TRUE, launch |-> run.launch, answer |-> "unknown", at |-> worldAt]
    /\ Restart
    /\ UNCHANGED <<launch, signedIn, worldAt, askedAtMs, seenIn, routeStarts, asks, readsAt>>

LaunchChange ==
    /\ launch < MaxLaunches
    /\ launch' = launch + 1
    /\ readsAt' = 0
    /\ UNCHANGED <<signedIn, worldAt, run, owed, kept, askedAtMs, seenIn, routeStarts, asks>>

WorldChange ==
    /\ worldAt < MaxWorld
    /\ worldAt' = worldAt + 1
    /\ signedIn' = ~signedIn
    /\ UNCHANGED <<launch, run, owed, kept, askedAtMs, seenIn, routeStarts, asks, readsAt>>

RouteRead ==
    /\ UNCHANGED vars

Next ==
    \/ Recheck
    \/ StatusRead
    \/ Observe
    \/ Land
    \/ LandUndetermined
    \/ LaunchChange
    \/ WorldChange
    \/ RouteRead

Spec == Init /\ [][Next]_vars

ReadyMeansProbedSignedIn == Ready => launch \in seenIn

RecheckSettlesFresh == (Settled /\ kept.has) => kept.at >= askedAtMs

AtMostOneProbe == owed => run.on

RouteNeverProbes == routeStarts = 0

ReadsAskOncePerLaunch == readsAt <= 1

====
