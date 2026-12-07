---- MODULE AntigravityLimit ----
(***************************************************************************)
(* Antigravity turns that fail, and the one read of agy's usage that       *)
(* decides when a usage limit can continue.                                *)
(*                                                                         *)
(* agy reports a limit only as the text of a session/prompt error, with   *)
(* no window and no reset. The pure reader decides from agy's own limit    *)
(* texts whether a failure is a limit; only then does the worker read      *)
(* `agy usage` once, shared by every turn of the account waiting on it.   *)
(* The Gemini windows at zero name what stopped the turn; the latest of    *)
(* their resets is when it can continue. A reset Google does not report,  *)
(* no window at zero, or a reset not after the gateway clock leaves the    *)
(* limit Unknown. Google may refresh a window late.                        *)
(*                                                                         *)
(* Each flag below is one rule; the probes turn each off.                  *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS Turns, MaxTime

LatestResetWins == TRUE
UnknownStaysUnknown == TRUE
ReadOnlyOnLimitText == TRUE
GeminiGroupOnly == TRUE
FutureOnly == TRUE

\* h5 and week are the Gemini group's windows. p3 stands for the other
\* group's, which Nessa never binds a model in; the model holds it at its
\* worst: at zero, with no reported reset.
Gemini == {"h5", "week"}
Buckets == Gemini \cup {"p3"}
Never == MaxTime + 1
States == {"idle", "reading", "limited", "failed", "cancelled", "due", "done"}

VARIABLES now, left, resetAt, reported,
          turn, cause, rec, at, zero, seenReset, readAt, reads, limitFailures

vars == <<now, left, resetAt, reported,
          turn, cause, rec, at, zero, seenReset, readAt, reads, limitFailures>>

\* The probes narrow the search through these two.
Witness == TRUE
ControlScope == TRUE

Max(S) == CHOOSE m \in S : \A x \in S : x <= m
Min(S) == CHOOSE m \in S : \A x \in S : m <= x

TypeOK ==
  /\ now \in 0..MaxTime
  /\ left \in [Gemini -> {0, 1}]
  /\ resetAt \in [Gemini -> 1..Never]
  /\ reported \in [Gemini -> BOOLEAN]
  /\ turn \in [Turns -> States]
  /\ cause \in [Turns -> {"none", "limit", "other"}]
  /\ rec \in [Turns -> {"none", "timed", "unknown"}]
  /\ at \in [Turns -> 0..Never]
  /\ zero \in [Turns -> SUBSET Buckets]
  /\ seenReset \in [Turns -> [Gemini -> 0..Never]]
  /\ readAt \in [Turns -> 0..MaxTime]
  /\ reads \in 0..2
  /\ limitFailures \in 0..2

Init ==
  /\ now = 0
  /\ left \in [Gemini -> {0, 1}]
  /\ resetAt \in [Gemini -> 1..MaxTime]
  /\ reported \in [Gemini -> BOOLEAN]
  \* One window always reports its reset; the other may not, which is all
  \* Unknown-stays-Unknown needs.
  /\ reported["h5"]
  /\ turn = [t \in Turns |-> "idle"]
  /\ cause = [t \in Turns |-> "none"]
  /\ rec = [t \in Turns |-> "none"]
  /\ at = [t \in Turns |-> 0]
  /\ zero = [t \in Turns |-> {}]
  /\ seenReset = [t \in Turns |-> [b \in Gemini |-> 0]]
  /\ readAt = [t \in Turns |-> 0]
  /\ reads = 0
  /\ limitFailures = 0

\* Work elsewhere on the same account uses the five-hour window up.
Spend(b) ==
  /\ left[b] = 1
  /\ left' = [left EXCEPT ![b] = 0]
  /\ UNCHANGED <<now, resetAt, reported, turn, cause, rec, at, zero, seenReset, readAt, reads, limitFailures>>

\* The clock moves. Google refreshes the windows whose reset arrived; the
\* weekly one it may refresh late, on a later tick. (One late window and one
\* spendable window keep the search inside the checker's bound; the two-turn
\* configuration in the page runs both windows both ways.)
Tick ==
  /\ now < MaxTime
  /\ now' = now + 1
  /\ \E late \in SUBSET ({"week"} \cap {b \in Gemini : resetAt[b] <= now + 1}) :
       LET fresh == {b \in Gemini : resetAt[b] <= now + 1} \ late IN
       /\ left' = [b \in Gemini |-> IF b \in fresh THEN 1 ELSE left[b]]
       /\ resetAt' = [b \in Gemini |-> IF b \in fresh THEN Never ELSE resetAt[b]]
  /\ UNCHANGED <<reported, turn, cause, rec, at, zero, seenReset, readAt, reads, limitFailures>>

\* A turn runs, or a due continuation is delivered. A Gemini window at zero
\* fails it with agy's limit text; anything else may still fail it.
Run(t) ==
  /\ turn[t] \in {"idle", "due"}
  /\ limitFailures < 2
  /\ \/ /\ \E b \in Gemini : left[b] = 0
        /\ turn' = [turn EXCEPT ![t] = "reading"]
        /\ cause' = [cause EXCEPT ![t] = "limit"]
        /\ limitFailures' = limitFailures + 1
     \/ /\ \A b \in Gemini : left[b] = 1
        /\ turn' = [turn EXCEPT ![t] = "done"]
        /\ cause' = [cause EXCEPT ![t] = "none"]
        /\ UNCHANGED limitFailures
     \/ /\ turn' = [turn EXCEPT ![t] = IF ReadOnlyOnLimitText THEN "failed" ELSE "reading"]
        /\ cause' = [cause EXCEPT ![t] = "other"]
        /\ UNCHANGED limitFailures
  /\ rec' = [rec EXCEPT ![t] = "none"]
  /\ UNCHANGED <<now, left, resetAt, reported, at, zero, seenReset, readAt, reads>>

Group == IF GeminiGroupOnly THEN Gemini ELSE Buckets
Waiting == {t \in Turns : turn[t] = "reading"}

\* One read answers with Google's windows as they are now, for every turn
\* of the account waiting on it.
Answer ==
  /\ Waiting # {}
  /\ reads < 2
  /\ reads' = reads + 1
  /\ LET z == {b \in Gemini : left[b] = 0} \cup (Group \ Gemini)
         known(b) == b \in Gemini /\ reported[b]
         \* A reset Google does not report reads as 1970: before every instant.
         r(b) == IF known(b) THEN resetAt[b] ELSE 0
         instant == IF z = {} THEN 0
                    ELSE IF LatestResetWins THEN Max({r(b) : b \in z}) ELSE Min({r(b) : b \in z})
         unknown == \/ z = {}
                    \/ UnknownStaysUnknown /\ \E b \in z : ~known(b)
                    \/ FutureOnly /\ instant <= now
     IN /\ zero' = [t \in Turns |-> IF t \in Waiting THEN z ELSE zero[t]]
        /\ seenReset' = [t \in Turns |-> IF t \in Waiting THEN [b \in Gemini |-> r(b)] ELSE seenReset[t]]
        /\ readAt' = [t \in Turns |-> IF t \in Waiting THEN now ELSE readAt[t]]
        /\ rec' = [t \in Turns |-> IF t \in Waiting THEN (IF unknown THEN "unknown" ELSE "timed") ELSE rec[t]]
        /\ at' = [t \in Turns |-> IF t \in Waiting THEN (IF unknown THEN 0 ELSE instant) ELSE at[t]]
  /\ turn' = [t \in Turns |-> IF t \in Waiting THEN "limited" ELSE turn[t]]
  /\ UNCHANGED <<now, left, resetAt, reported, cause, limitFailures>>

\* The read fails or times out: every turn waiting on it is an Unknown limit.
ReadFails ==
  /\ Waiting # {}
  /\ turn' = [t \in Turns |-> IF t \in Waiting THEN "limited" ELSE turn[t]]
  /\ rec' = [t \in Turns |-> IF t \in Waiting THEN "unknown" ELSE rec[t]]
  /\ zero' = [t \in Turns |-> IF t \in Waiting THEN {} ELSE zero[t]]
  /\ UNCHANGED <<now, left, resetAt, reported, cause, at, seenReset, readAt, reads, limitFailures>>

\* The person stops the turn while it waits on the read: no limit is recorded.
Cancel(t) ==
  /\ turn[t] = "reading"
  /\ turn' = [turn EXCEPT ![t] = "cancelled"]
  /\ UNCHANGED <<now, left, resetAt, reported, cause, rec, at, zero, seenReset, readAt, reads, limitFailures>>

\* The scheduled continuation is delivered once its instant passed.
Deliver(t) ==
  /\ turn[t] = "limited"
  /\ rec[t] = "timed"
  /\ now >= at[t]
  /\ turn' = [turn EXCEPT ![t] = "due"]
  /\ UNCHANGED <<now, left, resetAt, reported, cause, rec, at, zero, seenReset, readAt, reads, limitFailures>>

Next ==
  \/ Tick
  \/ Answer
  \/ ReadFails
  \/ Spend("h5")
  \/ \E t \in Turns : Run(t) \/ Cancel(t) \/ Deliver(t)

Spec == Init /\ [][Next]_vars /\ WF_vars(Tick) /\ \A t \in Turns : WF_vars(Deliver(t))

\* A failure agy did not call a limit is never one.
OtherNeverLimited == \A t \in Turns : cause[t] = "other" => turn[t] # "limited"

\* A continuation comes only after every window its read found at zero
\* reached the reset Google reported for it.
ContinueAfterEveryReset ==
  \A t \in Turns : turn[t] = "due" /\ rec[t] = "timed" =>
    \A b \in zero[t] \cap Gemini : now >= seenReset[t][b]

\* A timed limit has no window at zero without a reported reset.
UnknownStaysUnknownRule ==
  \A t \in Turns : rec[t] = "timed" => \A b \in zero[t] : b \in Gemini /\ reported[b]

\* A timed limit's instant is after the gateway clock at the read.
NoPastInstant == \A t \in Turns : rec[t] = "timed" => at[t] > readAt[t]

\* When the Gemini windows at zero all report a reset after the read, the
\* limit is timed.
KnownIsTimed ==
  \A t \in Turns :
    (turn[t] = "limited" /\ zero[t] \cap Gemini # {} /\
     \A b \in zero[t] \cap Gemini : reported[b] /\ seenReset[t][b] > readAt[t])
      => rec[t] = "timed"

\* Stopping a turn while it waits records no limit.
CancelRecordsNothing == \A t \in Turns : turn[t] = "cancelled" => rec[t] = "none"

\* Reads happen only after agy reported a limit: never more reads than limits.
ReadsBounded == reads <= limitFailures

\* A timed limit whose reset falls inside the horizon is continued.
ExhaustionEnds ==
  \A t \in Turns : (turn[t] = "limited" /\ rec[t] = "timed" /\ at[t] <= MaxTime) ~> (turn[t] # "limited")

====
