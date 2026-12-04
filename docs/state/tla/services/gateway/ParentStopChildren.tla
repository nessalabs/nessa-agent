---- MODULE ParentStopChildren ----
\* Which owned threads a parent's Stop reaches, and when a thread's lifetime
\* outlives the creation of its conversation.
\* Three facts with three keepers: the ownership graph keeps the child's
\* lifetime (`life`), the conversation store keeps whether the conversation
\* was made (`made`), and the agent history keeps whether it has a history
\* (`written`) and its turns (`turn`). Creating a thread reserves the
\* lifetime, makes the conversation, then opens its agent, which writes the
\* first history record. A restart between any two (`Crash`) leaves the
\* lifetime open without the later facts, and recovery invents none of them.
\* Stop selects under the thread admission lock, which creation also holds,
\* so it never meets a creation half done in this process. Turns are the
\* history's fact: a lifetime with no conversation or no history has no turn
\* to stop, and Stop leaves it out rather than refusing.
EXTENDS Naturals

VARIABLES life, made, written, creating, turn, parent, captured, answer
vars == <<life, made, written, creating, turn, parent, captured, answer>>

Init ==
  /\ life = "none" /\ made = FALSE /\ written = FALSE /\ creating = "no"
  /\ turn = "none" /\ parent = "running" /\ captured = FALSE
  /\ answer = "none"

TypeOK ==
  /\ life \in {"none", "open"}
  /\ made \in BOOLEAN /\ written \in BOOLEAN
  /\ creating \in {"no", "reserved", "made"}
  /\ turn \in {"none", "running", "ended"}
  /\ parent \in {"running", "ended"}
  /\ captured \in BOOLEAN
  /\ answer \in {"none", "stopped", "notFound"}

\* The parent's running turn creates a thread: the graph reserves its lifetime.
Reserve ==
  /\ parent = "running" /\ ~captured /\ life = "none"
  /\ life' = "open" /\ creating' = "reserved"
  /\ UNCHANGED <<made, written, turn, parent, captured, answer>>

\* The factory makes the conversation's record.
Make ==
  /\ creating = "reserved"
  /\ made' = TRUE /\ creating' = "made"
  /\ UNCHANGED <<life, written, turn, parent, captured, answer>>

\* Its agent opens and writes the first history record, finishing creation.
Write ==
  /\ creating = "made"
  /\ written' = TRUE /\ creating' = "no"
  /\ UNCHANGED <<life, made, turn, parent, captured, answer>>

\* The gateway is killed part way through the creation.
Crash ==
  /\ creating # "no"
  /\ creating' = "no"
  /\ UNCHANGED <<life, made, written, turn, parent, captured, answer>>

\* The parent's turn sends the thread its first message. A captured Stop on
\* the parent's turn refuses it, and a send opens the agent first.
Send ==
  /\ made /\ life = "open" /\ turn = "none" /\ creating = "no"
  /\ parent = "running" /\ ~captured
  /\ turn' = "running" /\ written' = TRUE
  /\ UNCHANGED <<life, made, creating, parent, captured, answer>>

ChildEnds ==
  /\ turn = "running"
  /\ turn' = "ended"
  /\ UNCHANGED <<life, made, written, creating, parent, captured, answer>>

\* What the cascade reaches: an open lifetime whose conversation has a
\* history to read turns from.
Reached == life = "open" /\ made /\ written
\* An open lifetime Stop cannot read: none, since one with no conversation
\* or no history yet is left out.
Unreadable == FALSE

\* The person stops the parent's running turn. Selection holds the thread
\* admission lock, so a creation in this process is never half done.
Stop ==
  /\ parent = "running" /\ creating = "no"
  /\ IF Unreadable
       THEN /\ answer' = "notFound"
            /\ UNCHANGED <<life, made, written, creating, turn, parent, captured>>
       ELSE /\ captured' = TRUE /\ parent' = "ended" /\ answer' = "stopped"
            /\ turn' = IF Reached /\ turn = "running" THEN "ended" ELSE turn
            /\ UNCHANGED <<life, made, written, creating>>

Next == Reserve \/ Make \/ Write \/ Crash \/ Send \/ ChildEnds \/ Stop
Spec == Init /\ [][Next]_vars

\* A Stop of a running parent turn is never refused for a thread it owns.
StopIsAnswered == answer # "notFound"
\* A Stop that answered left neither the parent's turn nor its thread's running.
StoppedEndsTheFamily == answer = "stopped" => parent = "ended" /\ turn # "running"
====
