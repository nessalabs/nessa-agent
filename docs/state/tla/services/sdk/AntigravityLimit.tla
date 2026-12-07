---- MODULE AntigravityLimit ----
(***************************************************************************)
(* An Antigravity turn that fails on a usage limit, and the one read of    *)
(* agy's usage that decides when it can continue.                          *)
(*                                                                         *)
(* agy reports a limit only as the text of a session/prompt error, with   *)
(* no bucket and no reset. After a failed turn the SDK reads `agy usage`   *)
(* once. The Gemini buckets at zero in that answer name the windows that   *)
(* stopped the turn; the latest of their resets is when it can continue,   *)
(* and one reset Google does not report (1970) leaves the limit Unknown.   *)
(* The scheduled continuation is delivered only once that instant passed. *)
(*                                                                         *)
(* Each flag below is one rule of the reader; the probes turn each off.    *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS Turns, MaxTime

LatestResetWins == TRUE
UnknownStaysUnknown == TRUE
ReadOnlyAfterFailure == TRUE
GeminiGroupOnly == TRUE

\* h5 and week are the Gemini group's windows; p3 stands for the other
\* group's, which Nessa never binds a model in. The model holds p3 at its
\* worst: at zero, with no reported reset.
Gemini == {"h5", "week"}
Buckets == Gemini \cup {"p3"}
Never == MaxTime + 1
Times == 1..Never

VARIABLES now, left, resetAt, reported, period,
          turn, rec, at, zero, seen, reads, failures

vars == <<now, left, resetAt, reported, period,
          turn, rec, at, zero, seen, reads, failures>>

\* The probes narrow the search through these two.
Witness == TRUE
ControlScope == TRUE

Max(S) == CHOOSE m \in S : \A x \in S : x <= m
Min(S) == CHOOSE m \in S : \A x \in S : m <= x

TypeOK ==
  /\ now \in 0..MaxTime
  /\ left \in [Gemini -> {0, 1}]
  /\ resetAt \in [Gemini -> Times]
  /\ reported \in [Gemini -> BOOLEAN]
  /\ period \in [Gemini -> 0..1]
  /\ turn \in [Turns -> {"idle", "reading", "limited", "due", "done"}]
  /\ rec \in [Turns -> {"none", "timed", "unknown"}]
  /\ at \in [Turns -> 0..Never]
  /\ zero \in [Turns -> SUBSET Buckets]
  /\ seen \in [Turns -> [Gemini -> 0..1]]
  /\ reads \in 0..2
  /\ failures \in 0..2

Init ==
  /\ now = 0
  /\ left \in [Gemini -> {0, 1}]
  /\ resetAt \in [Gemini -> 1..MaxTime]
  /\ reported \in [Gemini -> BOOLEAN]
  /\ period = [b \in Gemini |-> 0]
  /\ turn = [t \in Turns |-> "idle"]
  /\ rec = [t \in Turns |-> "none"]
  /\ at = [t \in Turns |-> 0]
  /\ zero = [t \in Turns |-> {}]
  /\ seen = [t \in Turns |-> [b \in Gemini |-> 0]]
  /\ reads = 0
  /\ failures = 0

\* Work elsewhere on the same account uses a window up.
Spend(b) ==
  /\ left[b] = 1
  /\ left' = [left EXCEPT ![b] = 0]
  /\ UNCHANGED <<now, resetAt, reported, period, turn, rec, at, zero, seen, reads, failures>>

\* The clock moves; Google refreshes every window whose reset arrived.
Tick ==
  /\ now < MaxTime
  /\ now' = now + 1
  /\ LET due == {b \in Gemini : resetAt[b] <= now + 1} IN
       /\ left' = [b \in Gemini |-> IF b \in due THEN 1 ELSE left[b]]
       /\ resetAt' = [b \in Gemini |-> IF b \in due THEN Never ELSE resetAt[b]]
       /\ period' = [b \in Gemini |-> IF b \in due THEN 1 ELSE period[b]]
  /\ UNCHANGED <<reported, turn, rec, at, zero, seen, reads, failures>>

\* A turn runs, or a due continuation is delivered. A Gemini window at zero
\* fails it with agy's limit text, and the SDK starts the one read.
Run(t) ==
  /\ turn[t] \in {"idle", "due"}
  /\ failures < 2
  /\ IF \E b \in Gemini : left[b] = 0
       THEN /\ turn' = [turn EXCEPT ![t] = "reading"]
            /\ failures' = failures + 1
       ELSE /\ turn' = [turn EXCEPT ![t] = "done"]
            /\ UNCHANGED failures
  /\ UNCHANGED <<now, left, resetAt, reported, period, rec, at, zero, seen, reads>>

Group == IF GeminiGroupOnly THEN Gemini ELSE Buckets

\* The read answers with Google's windows as they are now. The answer
\* belongs to this turn's failure alone.
Answer(t) ==
  /\ turn[t] = "reading"
  /\ reads < 2
  /\ reads' = reads + 1
  /\ LET z == {b \in Gemini : left[b] = 0} \cup (Group \ Gemini)
         known(b) == b \in Gemini /\ reported[b]
         \* A reset Google does not report reads as 1970: before every instant.
         r(b) == IF known(b) THEN resetAt[b] ELSE 0
         unknown == z = {} \/ (UnknownStaysUnknown /\ \E b \in z : ~known(b))
         instant == IF LatestResetWins THEN Max({r(b) : b \in z}) ELSE Min({r(b) : b \in z})
     IN /\ zero' = [zero EXCEPT ![t] = z]
        /\ seen' = [seen EXCEPT ![t] = period]
        /\ IF unknown
             THEN /\ rec' = [rec EXCEPT ![t] = "unknown"]
                  /\ at' = [at EXCEPT ![t] = 0]
             ELSE /\ rec' = [rec EXCEPT ![t] = "timed"]
                  /\ at' = [at EXCEPT ![t] = instant]
  /\ turn' = [turn EXCEPT ![t] = "limited"]
  /\ UNCHANGED <<now, left, resetAt, reported, period, failures>>

\* The read fails or times out: the limit stays Unknown.
ReadFails(t) ==
  /\ turn[t] = "reading"
  /\ turn' = [turn EXCEPT ![t] = "limited"]
  /\ rec' = [rec EXCEPT ![t] = "unknown"]
  /\ zero' = [zero EXCEPT ![t] = {}]
  /\ UNCHANGED <<now, left, resetAt, reported, period, at, seen, reads, failures>>

\* A reader on a timer, which the rules forbid: every read refreshes quota at Google.
TimerRead ==
  /\ ~ReadOnlyAfterFailure
  /\ reads < 2
  /\ reads' = reads + 1
  /\ UNCHANGED <<now, left, resetAt, reported, period, turn, rec, at, zero, seen, failures>>

\* The scheduled continuation is delivered once its instant passed.
Deliver(t) ==
  /\ turn[t] = "limited"
  /\ rec[t] = "timed"
  /\ now >= at[t]
  /\ turn' = [turn EXCEPT ![t] = "due"]
  /\ rec' = [rec EXCEPT ![t] = "none"]
  /\ UNCHANGED <<now, left, resetAt, reported, period, at, zero, seen, reads, failures>>

Next ==
  \/ Tick
  \/ TimerRead
  \/ \E b \in Gemini : Spend(b)
  \/ \E t \in Turns : Run(t) \/ Answer(t) \/ ReadFails(t) \/ Deliver(t)

Spec == Init /\ [][Next]_vars /\ WF_vars(Tick) /\ \A t \in Turns : WF_vars(Deliver(t))

\* A continuation is never sent into a window that stopped its turn: every
\* window the read found at zero has been refreshed since.
NoContinueIntoExhaustion ==
  \A t \in Turns : turn[t] = "due" /\ zero[t] # {} =>
    \A b \in zero[t] \cap Gemini : period[b] > seen[t][b]

\* A window at zero whose reset Google does not report keeps the limit Unknown.
UnknownStaysUnknownRule ==
  \A t \in Turns : rec[t] = "timed" => \A b \in zero[t] : b \in Gemini /\ reported[b]

\* When every Gemini window at zero reports its reset, the limit is timed.
KnownIsTimed ==
  \A t \in Turns :
    (turn[t] = "limited" /\ zero[t] # {} /\ \A b \in zero[t] \cap Gemini : reported[b])
      => rec[t] = "timed"

\* Reads happen only after a failed turn: never more reads than failures.
ReadsBounded == reads <= failures

\* A timed limit whose reset falls inside the horizon is continued.
ExhaustionEnds ==
  \A t \in Turns : (turn[t] = "limited" /\ rec[t] = "timed" /\ at[t] <= MaxTime) ~> (turn[t] # "limited")

====
