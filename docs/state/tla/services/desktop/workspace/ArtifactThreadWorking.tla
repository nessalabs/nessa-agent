---- MODULE ArtifactThreadWorking ----
\* Whether a comment thread shows the agent working, on the desktop. The
\* gateway owns the asks that name the thread and their turns
\* (ArtifactAskThread.tla); here a turn is only unfinished or ended, and a
\* queued turn may end before it starts. The desktop is its own process: it
\* learns of asks and turn ends from events that may arrive in any order,
\* twice, or never, and it can read the chat again. It keeps which asks it
\* knows and which of them ended, and shows the agent working while any ask
\* it knows has not ended; it keeps no working flag of its own.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxAsks

Asks == 1..MaxAsks

VARIABLES n, done, events, known, ended
vars == <<n, done, events, known, ended>>

\* n: how many asks named the thread. done: the asks whose turn ended.
\* events: sent to the desktop and not yet received.
\* known, ended: the asks the desktop knows of, and those it knows ended.

Init == n = 0 /\ done = {} /\ events = {} /\ known = {} /\ ended = {}

Ask ==
  /\ n < MaxAsks /\ n' = n + 1
  /\ events' = events \cup {[k |-> "ask", i |-> n + 1]}
  /\ UNCHANGED <<done, known, ended>>

End(i) ==
  /\ i \in 1..n /\ i \notin done
  /\ done' = done \cup {i}
  /\ events' = events \cup {[k |-> "end", i |-> i]}
  /\ UNCHANGED <<n, known, ended>>

\* The desktop receives one event, in any order. An event never received
\* stands for a lost one; a copy received again changes nothing, since both
\* updates only add to a set.
Receive ==
  \E e \in events :
    /\ IF e.k = "ask" THEN known' = known \cup {e.i} /\ UNCHANGED ended
                      ELSE ended' = ended \cup {e.i} /\ UNCHANGED known
    /\ events' = events \ {e}
    /\ UNCHANGED <<n, done>>

\* The desktop reads the chat again.
Resync ==
  /\ known' = 1..n /\ ended' = done
  /\ UNCHANGED <<n, done, events>>

Next == Ask \/ Receive \/ Resync \/ \E i \in Asks : End(i)

Spec == Init /\ [][Next]_vars

\* What the gateway holds, and what the desktop shows.
Working == \E i \in 1..n : i \notin done
Shown == \E i \in known : i \notin ended

\* The desktop knows of no ask the chat lacks, and of no ask as ended that
\* has not ended. It may be behind; it is never ahead.
KnowsOnlyTruth == known \subseteq 1..n /\ ended \subseteq done

\* Sanity check of the view: a desktop that knows every ask and every end
\* shows working exactly when the gateway holds an unfinished ask.
CaughtUpShowsTruth == (known = 1..n /\ ended = done) => Shown = Working
====
