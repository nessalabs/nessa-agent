---- MODULE GatewayCall ----
\* The life of each request that reaches one area's handler through the
\* gateway's one way in.
\*
\* Owners, one fact each:
\*  - the lanes own how much work runs at once (`free`);
\*  - the session store and Cedar own whether the person may ask (`signedIn`);
\*    the way in asks them and keeps no answer for the next request;
\*  - the handler's own task owns the work (`work`, `happened`); it outlives
\*    the person who asked, except in a lane that ends with its caller;
\*  - the way in owns the one answer (`answer`) and its one record (`record`,
\*    `told`). Work that ends unheard is recorded by its own task.
EXTENDS Naturals, FiniteSets

CONSTANT Places

VARIABLES kind, stage, work, happened, answer, record, told, holds, allowed,
          connected, signedIn
said == <<answer, record, told>>
vars == <<kind, stage, work, happened, said, holds, allowed, connected, signedIn>>

\* Implementation switches. Each negative control turns one off.
AsksBeforeEntering == TRUE    \* a handler starts on a yes given to this request in its place
WorkKeepsItsPlace == TRUE     \* an answer does not give back the place of work that goes on
WorkGivesItsPlaceBack == TRUE \* work that breaks gives its place back too
LostWorkIsUnknown == TRUE     \* panic and deadline say `unknown` for a changing method
RefusalsAreTrue == TRUE       \* a handler that says "nothing happened" is right
FirstAnswerStands == TRUE     \* work that ends after its answer says nothing more
ReadsSayNothingHappened == TRUE \* a method that changes nothing never says `unknown`
AppWorkEndsWithCaller == TRUE \* the app-call lane stops its work when the socket goes
AppWorkEndsWithAnswer == TRUE \* the app-call lane stops its work at the deadline
ClaimsBeforeClosing == TRUE   \* whoever stops listening first says that it writes the record
EndIsRecordedOnce == TRUE     \* the way in records an end nobody waits for

Calls == {1, 2}
\* A change, a read, and an app's call, which also makes a change and ends
\* with its caller. The change shares the lane with each of the others.
Kinds == {<<"save", "read">>, <<"save", "app">>}
Changing == {c \in Calls : kind[c] # "read"}
Leaving == {c \in Calls : kind[c] = "app"}

Stages == {"waiting", "admitted", "allowed", "entered", "closing", "ended"}
Answers == {"none", "done", "no", "unknown"}

Free == Places - Cardinality({c \in Calls : holds[c]})
Lost(c) == IF LostWorkIsUnknown /\ (c \in Changing \/ ~ReadsSayNothingHappened)
           THEN "unknown" ELSE "no"

Init ==
    /\ kind \in Kinds
    /\ stage = [c \in Calls |-> "waiting"]
    /\ work = [c \in Calls |-> "none"]
    /\ happened = [c \in Calls |-> FALSE]
    /\ answer = [c \in Calls |-> "none"]
    /\ record = [c \in Calls |-> "none"]
    /\ told = [c \in Calls |-> 0]
    /\ holds = [c \in Calls |-> FALSE]
    /\ allowed = [c \in Calls |-> FALSE]
    /\ connected = TRUE
    /\ signedIn = TRUE

Records(c, a) ==
    /\ record' = [record EXCEPT ![c] = IF @ = "none" THEN a ELSE @]
    /\ told' = [told EXCEPT ![c] = @ + 1]

End(c, a) ==
    /\ stage' = [stage EXCEPT ![c] = "ended"]
    /\ answer' = [answer EXCEPT ![c] = a]
    /\ Records(c, a)

\* The socket reads a frame and it takes a place in its lane, or is refused.
\* A gateway that shuts down stops reading: Admit is then never taken.
Admit(c) ==
    /\ stage[c] = "waiting" /\ connected
    /\ IF Free > 0
       THEN /\ stage' = [stage EXCEPT ![c] = "admitted"]
            /\ holds' = [holds EXCEPT ![c] = TRUE]
            /\ UNCHANGED said
       ELSE /\ End(c, "no")
            /\ UNCHANGED holds
    /\ UNCHANGED <<work, happened, allowed, connected, signedIn>>

\* The gate reads the session as it stands and asks Cedar, for this request.
Allow(c) ==
    /\ stage[c] = "admitted"
    /\ signedIn \/ (~AsksBeforeEntering /\ c = 1)
    /\ stage' = [stage EXCEPT ![c] = "allowed"]
    /\ allowed' = [allowed EXCEPT ![c] = signedIn]
    /\ UNCHANGED <<work, happened, said, holds, connected, signedIn>>

\* Signed out, denied by policy, params that can't be read, a method not set
\* up, or a gate that breaks.
RefuseBeforeEntering(c) ==
    /\ stage[c] \in {"admitted", "allowed"}
    /\ End(c, "no")
    /\ holds' = [holds EXCEPT ![c] = FALSE]
    /\ UNCHANGED <<work, happened, allowed, connected, signedIn>>

\* The handler starts. A sign-in that ended since the yes doesn't take it back.
Enter(c) ==
    /\ stage[c] = "allowed"
    /\ stage' = [stage EXCEPT ![c] = "entered"]
    /\ work' = [work EXCEPT ![c] = "running"]
    /\ UNCHANGED <<happened, said, holds, allowed, connected, signedIn>>

\* The change itself, at any moment while a changing handler runs.
Change(c) ==
    /\ c \in Changing /\ work[c] = "running" /\ ~happened[c]
    /\ happened' = [happened EXCEPT ![c] = TRUE]
    /\ UNCHANGED <<stage, work, said, holds, allowed, connected, signedIn>>

\* The work ends with `a`. Its caller hears it, or nobody listens any more.
\* Unheard, it is a late end when the way in said that it writes the record.
WorkEnds(c, a) ==
    /\ work[c] = "running"
    /\ work' = [work EXCEPT ![c] = "over"]
    /\ IF stage[c] = "entered" \/ (stage[c] = "ended" /\ ~FirstAnswerStands)
       THEN End(c, a)
       ELSE /\ IF stage[c] = "closing" /\ ~ClaimsBeforeClosing
               THEN Records(c, a) ELSE UNCHANGED <<record, told>>
            /\ UNCHANGED <<stage, answer>>
    /\ UNCHANGED <<happened, allowed, connected, signedIn>>

Returns(c, a) == WorkEnds(c, a) /\ holds' = [holds EXCEPT ![c] = FALSE]
Succeeds(c) == (c \in Changing => happened[c]) /\ Returns(c, "done")
SaysNo(c) == (RefusalsAreTrue => ~happened[c]) /\ Returns(c, "no")
SaysUnknown(c) == c \in Changing /\ Returns(c, "unknown")
Panics(c) ==
    /\ WorkEnds(c, Lost(c))
    /\ holds' = IF WorkGivesItsPlaceBack THEN [holds EXCEPT ![c] = FALSE] ELSE holds

\* The answer's deadline: the way in stops listening. Work in the lane that
\* ends with its caller is stopped, other work goes on and keeps its place.
Deadline(c) ==
    /\ stage[c] = "entered"
    /\ stage' = [stage EXCEPT ![c] = "closing"]
    /\ LET stopped == c \in Leaving /\ AppWorkEndsWithAnswer
       IN /\ work' = IF stopped THEN [work EXCEPT ![c] = "over"] ELSE work
          /\ holds' = IF stopped \/ ~WorkKeepsItsPlace
                      THEN [holds EXCEPT ![c] = FALSE] ELSE holds
    /\ UNCHANGED <<happened, said, allowed, connected, signedIn>>

\* It answers and records. The work may have ended since it stopped listening.
AnswerLost(c) ==
    /\ stage[c] = "closing"
    /\ IF told[c] = 0
       THEN End(c, Lost(c))
       ELSE /\ stage' = [stage EXCEPT ![c] = "ended"]
            /\ answer' = [answer EXCEPT ![c] = Lost(c)]
            /\ UNCHANGED <<record, told>>
    /\ UNCHANGED <<work, happened, holds, allowed, connected, signedIn>>

\* The person's connection goes. Requests it had not finished run on, except
\* in the lane that ends with its caller: that work stops where it is.
Stops(c) == c \in Leaving /\ stage[c] \in {"admitted", "allowed", "entered", "closing"}
Disconnect ==
    /\ connected
    /\ connected' = FALSE
    /\ LET stopped == IF AppWorkEndsWithCaller THEN {c \in Calls : Stops(c)} ELSE {}
           lost(c) == IF work[c] = "none" THEN "no" ELSE Lost(c)
       IN /\ stage' = [c \in Calls |-> IF c \in stopped THEN "ended" ELSE stage[c]]
          /\ work' = [c \in Calls |->
                 IF work[c] = "running" /\ c \in stopped THEN "over" ELSE work[c]]
          /\ holds' = [c \in Calls |-> IF c \in stopped THEN FALSE ELSE holds[c]]
          /\ answer' = [c \in Calls |-> IF c \in stopped THEN lost(c) ELSE answer[c]]
          /\ record' = [c \in Calls |->
                 IF c \in stopped /\ EndIsRecordedOnce THEN lost(c) ELSE record[c]]
          /\ told' = [c \in Calls |->
                 IF c \in stopped /\ EndIsRecordedOnce THEN told[c] + 1 ELSE told[c]]
    /\ UNCHANGED <<happened, allowed, signedIn>>

SignInEnds ==
    /\ signedIn
    /\ signedIn' = FALSE
    /\ UNCHANGED <<stage, work, happened, said, holds, allowed, connected>>

Step ==
    \/ Disconnect \/ SignInEnds
    \/ \E c \in Calls :
        \/ Admit(c) \/ Allow(c) \/ Enter(c) \/ RefuseBeforeEntering(c)
        \/ Change(c) \/ Succeeds(c) \/ SaysNo(c) \/ SaysUnknown(c)
        \/ Panics(c) \/ Deadline(c) \/ AnswerLost(c)

Next == Step /\ UNCHANGED kind

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ kind \in Kinds
    /\ stage \in [Calls -> Stages]
    /\ work \in [Calls -> {"none", "running", "over"}]
    /\ happened \in [Calls -> BOOLEAN]
    /\ answer \in [Calls -> Answers]
    /\ record \in [Calls -> Answers]
    /\ told \in [Calls -> 0..3]
    /\ allowed \in [Calls -> BOOLEAN]
    /\ holds \in [Calls -> BOOLEAN]

\* "Nothing happened" is true when it is said, and stays true.
NoMeansNothingHappened ==
    \A c \in Calls : (answer[c] = "no" /\ c \in Changing) =>
        (~happened[c] /\ work[c] # "running")

\* A method that changes nothing never leaves its caller wondering.
ReadsAreNeverUnknown ==
    \A c \in Calls \ Changing : answer[c] # "unknown"

\* A handler starts only on a yes given to this request.
EntersOnlyWhenAllowed == \A c \in Calls : work[c] # "none" => allowed[c]

\* Every request ends once, with one answer and one record.
OneEnd == \A c \in Calls : told[c] = IF stage[c] = "ended" THEN 1 ELSE 0

\* The record says what the caller was told.
RecordIsTheAnswer == \A c \in Calls : stage[c] = "ended" => record[c] = answer[c]

\* A lane bounds the work that runs, not the callers that wait.
RunningWorkHoldsItsPlace ==
    \A c \in Calls : work[c] = "running" => holds[c]
PlacesComeBack ==
    \A c \in Calls : (stage[c] = "ended" /\ work[c] # "running") => ~holds[c]
LaneIsBounded == Cardinality({c \in Calls : work[c] = "running"}) <= Places

\* The lane that ends with its caller leaves no work behind an answer or a
\* caller that went.
AppWorkStops ==
    \A c \in Calls \cap Leaving :
        (~connected \/ stage[c] = "ended") => work[c] # "running"
====
