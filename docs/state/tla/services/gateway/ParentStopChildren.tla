---- MODULE ParentStopChildren ----
\* Which owned threads a parent's Stop reaches, and when a thread's lifetime
\* outlives the creation of its conversation.
\* Two facts with two keepers: the ownership graph keeps the child's
\* lifetime (`life`), the conversation store keeps whether the conversation
\* was made (`made`) and its history keeps its turns (`turn`). Creating a
\* thread reserves the lifetime first, then makes the conversation. A
\* restart between the two (`Crash`) leaves the lifetime reserved and open
\* with no conversation, and recovery does not invent one.
\* Stop selects under the thread admission lock, which creation also holds,
\* so it never meets a creation half done in this process. Turns are the
\* conversation's fact: a lifetime whose conversation was never made has no
\* turn to stop, and Stop leaves it out rather than refusing.
EXTENDS Naturals

VARIABLES life, made, creating, turn, parent, captured, answer
vars == <<life, made, creating, turn, parent, captured, answer>>

Init ==
  /\ life = "none" /\ made = FALSE /\ creating = FALSE
  /\ turn = "none" /\ parent = "running" /\ captured = FALSE
  /\ answer = "none"

TypeOK ==
  /\ life \in {"none", "open", "closed"}
  /\ made \in BOOLEAN /\ creating \in BOOLEAN
  /\ turn \in {"none", "running", "ended"}
  /\ parent \in {"running", "ended"}
  /\ captured \in BOOLEAN
  /\ answer \in {"none", "stopped", "notFound"}

\* The parent's running turn creates a thread: the graph reserves its lifetime.
Reserve ==
  /\ parent = "running" /\ ~captured /\ life = "none"
  /\ life' = "open" /\ creating' = TRUE
  /\ UNCHANGED <<made, turn, parent, captured, answer>>

\* The factory makes the conversation, finishing the creation.
Make ==
  /\ creating
  /\ made' = TRUE /\ creating' = FALSE
  /\ UNCHANGED <<life, turn, parent, captured, answer>>

\* The gateway is killed between the reservation and the conversation.
Crash ==
  /\ creating
  /\ creating' = FALSE
  /\ UNCHANGED <<life, made, turn, parent, captured, answer>>

\* The parent's turn sends the thread its first message. A captured Stop on
\* the parent's turn refuses it.
Send ==
  /\ made /\ life = "open" /\ turn = "none"
  /\ parent = "running" /\ ~captured
  /\ turn' = "running"
  /\ UNCHANGED <<life, made, creating, parent, captured, answer>>

ChildEnds ==
  /\ turn = "running"
  /\ turn' = "ended"
  /\ UNCHANGED <<life, made, creating, parent, captured, answer>>

\* What the cascade reaches: an open lifetime whose conversation was made.
\* One never made has no turns.
Reached == life = "open" /\ made
\* An open lifetime Stop cannot read: none, since one never made is left out.
Unreadable == FALSE

\* The person stops the parent's running turn. Selection holds the thread
\* admission lock, so a creation in this process is never half done.
Stop ==
  /\ parent = "running" /\ ~creating
  /\ IF Unreadable
       THEN /\ answer' = "notFound"
            /\ UNCHANGED <<life, made, creating, turn, parent, captured>>
       ELSE /\ captured' = TRUE /\ parent' = "ended" /\ answer' = "stopped"
            /\ turn' = IF Reached /\ turn = "running" THEN "ended" ELSE turn
            /\ UNCHANGED <<life, made, creating>>

Next == Reserve \/ Make \/ Crash \/ Send \/ ChildEnds \/ Stop
Spec == Init /\ [][Next]_vars

\* A Stop of a running parent turn is never refused for a thread it owns.
StopIsAnswered == answer # "notFound"
\* A Stop that answered left neither the parent's turn nor its thread's running.
StoppedEndsTheFamily == answer = "stopped" => parent = "ended" /\ turn # "running"
====
