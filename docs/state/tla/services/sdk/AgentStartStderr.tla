---------------------------- MODULE AgentStartStderr ----------------------------
\* One agent process from spawn until its first initialize answer (HOSTRT-043).
\* Its stderr is a pipe that one drain task reads for the whole life of the
\* process, so the child never blocks on a full pipe. Until initialize answers,
\* the drain keeps a bounded tail of what it read; once initialize answers, the
\* tail is dropped and later bytes are read and thrown away. When initialize
\* fails because stdout closed, the worker waits until the drain has read
\* stderr to its end or a short window has passed, then logs the tail it
\* holds, once. When the start deadline passed, the agent is still running
\* and is killed after: the tail held at that moment is logged at once.
EXTENDS Naturals
CONSTANTS MaxWrites, MaxTail, PipeCap

DropOnAnswer == TRUE
DrainAfterAnswer == TRUE
WaitForEnd == TRUE

VARIABLES phase, alive, written, read, tail, ended, window, logged
vars == <<phase, alive, written, read, tail, ended, window, logged>>
NoLog == 99
Min(a, b) == IF a < b THEN a ELSE b

TypeOK ==
  /\ phase \in {"starting", "answered", "failed", "reported"}
  /\ alive \in BOOLEAN
  /\ written \in 0..MaxWrites
  /\ read \in 0..MaxWrites
  /\ tail \in 0..MaxTail
  /\ ended \in BOOLEAN
  /\ window \in {"none", "open", "expired"}
  /\ logged \in 0..MaxTail \cup {NoLog}

Init ==
  /\ phase = "starting"
  /\ alive = TRUE
  /\ written = 0
  /\ read = 0
  /\ tail = 0
  /\ ended = FALSE
  /\ window = "none"
  /\ logged = NoLog

Write ==
  /\ alive
  /\ written < MaxWrites
  /\ written - read < PipeCap
  /\ written' = written + 1
  /\ UNCHANGED <<phase, alive, read, tail, ended, window, logged>>

Keeping == phase \in {"starting", "failed"}

Drain ==
  /\ read < written
  /\ DrainAfterAnswer \/ phase /= "answered"
  /\ read' = read + 1
  /\ tail' = IF Keeping THEN Min(tail + 1, MaxTail) ELSE tail
  /\ UNCHANGED <<phase, alive, written, ended, window, logged>>

ReadEnd ==
  /\ ~alive
  /\ ~ended
  /\ read = written
  /\ ended' = TRUE
  /\ UNCHANGED <<phase, alive, written, read, tail, window, logged>>

Exit ==
  /\ alive
  /\ alive' = FALSE
  /\ UNCHANGED <<phase, written, read, tail, ended, window, logged>>

Answer ==
  /\ phase = "starting"
  /\ alive
  /\ phase' = "answered"
  /\ tail' = IF DropOnAnswer THEN 0 ELSE tail
  /\ UNCHANGED <<alive, written, read, ended, window, logged>>

StdoutClosed ==
  /\ phase = "starting"
  /\ ~alive
  /\ phase' = "failed"
  /\ window' = "open"
  /\ UNCHANGED <<alive, written, read, tail, ended, logged>>

StartDeadline ==
  /\ phase = "starting"
  /\ alive
  /\ phase' = "failed"
  /\ alive' = FALSE
  /\ window' = "expired"
  /\ UNCHANGED <<written, read, tail, ended, logged>>

WindowPasses ==
  /\ window = "open"
  /\ window' = "expired"
  /\ UNCHANGED <<phase, alive, written, read, tail, ended, logged>>

Log ==
  /\ phase = "failed"
  /\ ended \/ window = "expired" \/ ~WaitForEnd
  /\ phase' = "reported"
  /\ logged' = tail
  /\ UNCHANGED <<alive, written, read, tail, ended, window>>

Next ==
  \/ Write \/ Drain \/ ReadEnd \/ Exit \/ Answer \/ StdoutClosed
  \/ StartDeadline \/ WindowPasses \/ Log

Spec == Init /\ [][Next]_vars

NothingKeptAfterAnswer == phase = "answered" => tail = 0
LogOnlyAfterFailure == logged /= NoLog => phase = "reported"
LogHasEverythingWritten ==
  (phase = "reported" /\ window /= "expired") => logged = Min(written, MaxTail)
DrainNeverStops == read < written => ENABLED Drain
=============================================================================
