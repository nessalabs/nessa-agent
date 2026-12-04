---------------- MODULE SharedUseCredential ----------------
\* Finite safety abstraction of what a chat's agent runs on, for a person B
\* a share lets use the chat. Use needs the agent to run on an API key, so a
\* teammate never prompts on the owner's personal subscription. Read and
\* comment do not, and are not followed here; ResourceShare.tla follows the
\* share rows, teams and end times with the agent taken to run on a key.
\*
\* Authorities, each read where it is used and never copied:
\* - the gateway's agent credentials: whether the credential stored for the
\*   chat's agent is an API key (`stored`) or its owner's subscription;
\* - the launch record: whether the chat's agent process runs (`proc`) and
\*   what it started with (`running`), written by each start and never by a
\*   change of the stored credential;
\* - the grant store: whether a use share lets B use the chat (`shared`).
\*
\* What the agent runs on is what the running process started with; with
\* none running, what its next start would read. A change of the stored
\* credential applies from the next start.

VARIABLES stored, proc, running, shared, turn, guard, roleBad

vars == <<stored, proc, running, shared, turn, guard, roleBad>>

KeyNow == IF proc THEN running ELSE stored

\* The rule: B drives only through a use share, on an agent that runs on
\* an API key.
Truth == shared /\ KeyNow

\* What the code asks Cedar: the share, and `agentCredential == "api_key"`
\* from the launch record, else from what a start would read.
Decide == shared /\ KeyNow

Init ==
  /\ stored \in BOOLEAN /\ proc = FALSE /\ running = FALSE
  /\ shared = FALSE /\ turn = "off" /\ guard = FALSE /\ roleBad = FALSE

\* The owner stores an API key for the agent, or signs it in with their own
\* subscription. A running process keeps what it started with.
SetKey(k) ==
  /\ stored # k /\ stored' = k
  /\ UNCHANGED <<proc, running, shared, turn, guard, roleBad>>

\* The owner's own work starts the agent: the start records what it read.
Launch ==
  /\ ~proc /\ proc' = TRUE /\ running' = stored
  /\ UNCHANGED <<stored, shared, turn, guard, roleBad>>

\* An idle agent is parked; its process ends.
Park ==
  /\ proc /\ turn = "off" /\ ~guard /\ proc' = FALSE /\ running' = FALSE
  /\ UNCHANGED <<stored, shared, turn, guard, roleBad>>

\* Someone in the owner shares the chat with B to use, or stops it. A stop
\* waits for the guard and stops B's turn.
SetShare(b) ==
  /\ ~guard /\ shared # b /\ shared' = b
  /\ turn' = IF b THEN turn ELSE "off"
  /\ UNCHANGED <<stored, proc, running, guard, roleBad>>

\* B starts a turn. A parked agent is started for it, with what the start
\* reads.
StartTurnB ==
  /\ turn = "off" /\ Decide
  /\ turn' = "on" /\ proc' = TRUE /\ running' = KeyNow
  /\ roleBad' = (roleBad \/ ~Truth)
  /\ UNCHANGED <<stored, shared, guard>>

\* A call of B's turn takes the guard and asks Cedar again. A refused call
\* stops the turn.
Check ==
  /\ turn = "on" /\ ~guard
  /\ IF Decide THEN guard' = TRUE /\ turn' = turn ELSE turn' = "off" /\ guard' = guard
  /\ UNCHANGED <<stored, proc, running, shared, roleBad>>

\* The call starts under the guard, then lets it go.
Start ==
  /\ guard
  /\ roleBad' = (roleBad \/ ~Truth)
  /\ guard' = FALSE
  /\ UNCHANGED <<stored, proc, running, shared, turn>>

EndTurn ==
  /\ turn = "on" /\ ~guard /\ turn' = "off"
  /\ UNCHANGED <<stored, proc, running, shared, guard, roleBad>>

Next ==
  /\ ~roleBad
  /\ \/ \E k \in BOOLEAN : SetKey(k)
     \/ \E b \in BOOLEAN : SetShare(b)
     \/ Launch \/ Park \/ StartTurnB \/ Check \/ Start \/ EndTurn

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ stored \in BOOLEAN /\ proc \in BOOLEAN /\ running \in BOOLEAN
  /\ shared \in BOOLEAN /\ turn \in {"off", "on"} /\ guard \in BOOLEAN
  /\ roleBad \in BOOLEAN

RoleRespected == ~roleBad

=============================================================================
