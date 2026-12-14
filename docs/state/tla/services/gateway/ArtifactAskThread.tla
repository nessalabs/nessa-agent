---- MODULE ArtifactAskThread ----
\* Asking the agent from a comment thread of one artifact: who may write for
\* an ask, and when. Each ask is a person's send that names the
\* thread (ArtifactAsk.tla owns how the ask is stored and rendered); any of
\* the person's windows may send one. The chat runs its turns one at a time,
\* oldest first; a running turn may restart (given to the agent again under a
\* new lease) and a queued one may be stopped before it starts. While a turn
\* runs, the agent may reply in the thread and may edit the artifact naming
\* the thread as the edit's cause. Each such write carries the lease of the
\* delivery that made it, and the gateway writes it under the session lock
\* only while that lease is the chat's live lease and the comment store
\* holds the thread. The thread's life (replies, resolve, the store removing
\* it with its artifact) is ArtifactComments.tla's: a resolved thread still
\* takes replies, as it does for people; a removed one takes none.
\*
\* What the desktop shows while the agent works is its own model,
\* ArtifactThreadWorking.tla. One thread is modelled; asks from other
\* threads share the same turn queue and change nothing here but the order.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxAsks, MaxRestarts

Asks == 1..MaxAsks
NoLease == [i |-> 0, a |-> 0]

VARIABLES thread, n, turns, attempt, lease, badWrite
vars == <<thread, n, turns, attempt, lease, badWrite>>

\* thread: "present" or "removed" (resolved changes no rule here).
\* n: how many asks named the thread (the newest is ask n).
\* turns[i]: "none", "queued", "running" or "ended", the turn of ask i.
\* attempt[i]: how many times turn i was given to the agent.
\* lease: the chat's live lease, [i, a] for attempt a of turn i, or none.
\* badWrite: a write landed from a delivery that was not the turn's current
\*   running attempt, or into a thread the store no longer held.

Init ==
  /\ thread = "present" /\ n = 0
  /\ turns = [i \in Asks |-> "none"]
  /\ attempt = [i \in Asks |-> 0]
  /\ lease = NoLease /\ badWrite = FALSE

Unfinished(i) == turns[i] \in {"queued", "running"}

Ask ==
  /\ thread = "present" /\ n < MaxAsks
  /\ n' = n + 1
  /\ turns' = [turns EXCEPT ![n + 1] = "queued"]
  /\ UNCHANGED <<thread, attempt, lease, badWrite>>

\* The oldest queued turn starts when none runs, under a new lease.
Start(i) ==
  /\ turns[i] = "queued" /\ lease = NoLease
  /\ \A j \in 1..(i - 1) : turns[j] # "queued"
  /\ turns' = [turns EXCEPT ![i] = "running"]
  /\ attempt' = [attempt EXCEPT ![i] = attempt[i] + 1]
  /\ lease' = [i |-> i, a |-> attempt[i] + 1]
  /\ UNCHANGED <<thread, n, badWrite>>

Restart(i) ==
  /\ turns[i] = "running" /\ attempt[i] <= MaxRestarts
  /\ turns' = [turns EXCEPT ![i] = "queued"]
  /\ lease' = NoLease
  /\ UNCHANGED <<thread, n, attempt, badWrite>>

\* A reply, or an edit naming the thread, from attempt a of turn i (an
\* earlier attempt's process may still be trying), written under the
\* session lock.
Write(i, a) ==
  /\ a \in 1..attempt[i]
  /\ lease = [i |-> i, a |-> a] /\ thread = "present"
  /\ badWrite' = (badWrite \/ turns[i] # "running" \/ a # attempt[i] \/ thread # "present")
  /\ UNCHANGED <<thread, n, turns, attempt, lease>>

\* The turn finishes, fails, or is stopped (also before it started).
End(i) ==
  /\ Unfinished(i)
  /\ turns' = [turns EXCEPT ![i] = "ended"]
  /\ lease' = IF lease.i = i THEN NoLease ELSE lease
  /\ UNCHANGED <<thread, n, attempt, badWrite>>

\* The artifact is removed and the store removes its threads with it.
Remove ==
  /\ thread = "present" /\ thread' = "removed"
  /\ UNCHANGED <<n, turns, attempt, lease, badWrite>>

Next ==
  \/ Ask \/ Remove
  \/ \E i \in Asks : Start(i) \/ Restart(i) \/ End(i)
  \/ \E i \in Asks, a \in 1..(MaxRestarts + 1) : Write(i, a)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ thread \in {"present", "removed"}
  /\ n \in 0..MaxAsks
  /\ \A i \in Asks : turns[i] \in {"none", "queued", "running", "ended"}

\* A reply or caused edit lands only from the turn's current, running
\* delivery, into a thread the store still holds: not from a delivery a
\* restart replaced, nor after the turn ended.
WritesFromLiveDelivery == ~badWrite

\* The live lease is always the current attempt of a running turn.
LeaseIsCurrent ==
  lease # NoLease => (turns[lease.i] = "running" /\ lease.a = attempt[lease.i])

\* Turns run one at a time, and a turn runs only once every older ask's turn
\* has ended.
OldestFirst ==
  \A i, j \in Asks : (i < j /\ turns[j] = "running") => turns[i] = "ended"
====
