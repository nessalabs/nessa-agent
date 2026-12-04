---- MODULE LeaderStores ----------------------------------------------------------
\* One org deployment, two gateway replicas, two of the stores that a leader
\* used to hold with a process-lifetime file lock: the browser-session store
\* and the webhook outbox. Plan rev 4 contracts 2-4 and 18, P2-3: each store
\* keeps its own fence, raised on acquire before anything is read; the outbox
\* recovers rows left Sending only after its fence is raised; a POST happens
\* only after its Sending row is committed, keyed by the delivery id.
\*
\* Owners (one per fact):
\*   holder, epoch   the lease store; Expire frees it and the holder is not told.
\*   fence[s]        store s itself, one per org.
\*   session         the session store's row: live or revoked.
\*   out             the outbox's delivery row: state and the epoch it was sent at.
\*   phase, mine     each replica, for itself.
\*   Ghosts the invariants read:
\*   log             every committed write, <<store, epoch, what>>, in commit order.
\*   effects         every POST that reached the receiver, <<key, epoch, whether the row was Unknown then>>.
\*   refused         whether a store ever refused a write as Deposed.
EXTENDS Naturals, Sequences

CONSTANTS MaxEpoch

None == "none"
Procs == {"a", "b"}
Stores == {"sessions", "outbox"}

\* Design choices; a negative control is one edit of this block.
FenceChecked == TRUE      \* a store refuses a write whose epoch is not its fence
RecoverAfterRaise == TRUE \* outbox recovery waits for the outbox fence
PostAfterCommit == TRUE   \* a POST only follows its committed Sending row

VARIABLES holder, epoch, fence, phase, mine, raised, session, out, log, effects, refused

vars == <<holder, epoch, fence, phase, mine, raised, session, out, log, effects, refused>>

Init ==
  /\ holder = None /\ epoch = 0
  /\ fence = [s \in Stores |-> 0]
  /\ phase = [p \in Procs |-> "wait"]
  /\ mine = [p \in Procs |-> 0]
  /\ raised = [p \in Procs |-> {}]
  /\ session = "live"
  /\ out = [st |-> "queued", e |-> 0]
  /\ log = <<>> /\ effects = {} /\ refused = FALSE

Leads(p) == phase[p] \in {"raising", "ready"}

Expire ==
  /\ holder # None
  /\ holder' = None
  /\ UNCHANGED <<epoch, fence, phase, mine, raised, session, out, log, effects, refused>>

Acquire(p) ==
  /\ holder = None /\ epoch < MaxEpoch /\ phase[p] = "wait"
  /\ holder' = p /\ epoch' = epoch + 1
  /\ mine' = [mine EXCEPT ![p] = epoch + 1]
  /\ phase' = [phase EXCEPT ![p] = "raising"]
  /\ raised' = [raised EXCEPT ![p] = {}]
  /\ UNCHANGED <<fence, session, out, log, effects, refused>>

Raise(p, s) ==
  /\ phase[p] = "raising" /\ s \notin raised[p]
  /\ IF fence[s] > mine[p]
       THEN /\ phase' = [phase EXCEPT ![p] = "wait"]
            /\ UNCHANGED <<fence, raised>>
       ELSE /\ fence' = [fence EXCEPT ![s] = mine[p]]
            /\ raised' = [raised EXCEPT ![p] = raised[p] \cup {s}]
            /\ UNCHANGED phase
  /\ UNCHANGED <<holder, epoch, mine, session, out, log, effects, refused>>

Admits(p, s) == ~FenceChecked \/ fence[s] = mine[p]

Deposed(p) ==
  /\ phase' = [phase EXCEPT ![p] = "wait"]
  /\ refused' = TRUE

\* The outbox's recovery: every row left Sending becomes Unknown and is never
\* POSTed again automatically. It is the last step before a leader serves.
Recover(p) ==
  /\ phase[p] = "raising"
  /\ IF RecoverAfterRaise THEN raised[p] = Stores ELSE "outbox" \notin raised[p]
  /\ IF Admits(p, "outbox")
       THEN /\ IF out.st = "sending"
                 THEN /\ out' = [st |-> "unknown", e |-> out.e]
                      /\ log' = Append(log, <<"outbox", mine[p], "unknown">>)
                 ELSE UNCHANGED <<out, log>>
            /\ phase' = [phase EXCEPT ![p] =
                           IF RecoverAfterRaise THEN "ready" ELSE "raising"]
            /\ UNCHANGED refused
       ELSE /\ Deposed(p) /\ UNCHANGED <<out, log>>
  /\ UNCHANGED <<holder, epoch, fence, mine, raised, session, effects>>

Ready(p) ==
  /\ ~RecoverAfterRaise /\ phase[p] = "raising" /\ raised[p] = Stores
  /\ phase' = [phase EXCEPT ![p] = "ready"]
  /\ UNCHANGED <<holder, epoch, fence, mine, raised, session, out, log, effects, refused>>

\* A leader (or a zombie that has not noticed) writes one store.
Write(p, s, what) ==
  IF Admits(p, s)
    THEN /\ log' = Append(log, <<s, mine[p], what>>)
         /\ UNCHANGED <<phase, refused>>
    ELSE /\ Deposed(p) /\ UNCHANGED log

\* A sign-out reaches the replica the route names, which is the lease holder.
Revoke(p) ==
  /\ phase[p] = "ready" /\ holder = p /\ session = "live"
  /\ Write(p, "sessions", "revoke")
  /\ session' = IF Admits(p, "sessions") THEN "revoked" ELSE session
  /\ UNCHANGED <<holder, epoch, fence, mine, raised, out, effects>>

\* A zombie's view of the session is the one it read; it renews what it saw.
Renew(p) ==
  /\ phase[p] = "ready" /\ session = "revoked"
  /\ Write(p, "sessions", "renew")
  /\ session' = IF Admits(p, "sessions") THEN "live" ELSE session
  /\ UNCHANGED <<holder, epoch, fence, mine, raised, out, effects>>

Admit(p) ==
  /\ phase[p] = "ready" /\ out.st = "queued"
  /\ Write(p, "outbox", "sending")
  /\ out' = IF Admits(p, "outbox") THEN [st |-> "sending", e |-> mine[p]] ELSE out
  /\ UNCHANGED <<holder, epoch, fence, mine, raised, session, effects>>

\* The POST itself; nothing downstream holds a fence (contract 18).
Post(p) ==
  /\ phase[p] = "ready"
  /\ ~\E x \in effects : x[2] = mine[p]
  /\ PostAfterCommit => \E i \in 1..Len(log) : log[i] = <<"outbox", mine[p], "sending">>
  /\ effects' = effects \cup {<<"d", mine[p], out.st = "unknown">>}
  /\ UNCHANGED <<holder, epoch, fence, phase, mine, raised, session, out, log, refused>>

Settle(p) ==
  /\ phase[p] = "ready" /\ out.st = "sending" /\ out.e = mine[p]
  /\ Write(p, "outbox", "delivered")
  /\ out' = IF Admits(p, "outbox") THEN [st |-> "delivered", e |-> out.e] ELSE out
  /\ UNCHANGED <<holder, epoch, fence, mine, raised, session, effects>>

Next ==
  \/ Expire
  \/ \E p \in Procs :
       \/ Acquire(p) \/ Recover(p) \/ Ready(p)
       \/ Revoke(p) \/ Renew(p) \/ Admit(p) \/ Post(p) \/ Settle(p)
       \/ \E s \in Stores : Raise(p, s)

Spec == Init /\ [][Next]_vars

Commits(s) == SelectSeq(log, LAMBDA w : w[1] = s)

\* 1. Each store's committed writes never go back in epoch: once a newer
\*    leader has written, a zombie's late write is not committed after it.
CommitsMonotone ==
  \A s \in Stores :
    LET c == Commits(s) IN
    \A i, j \in 1..Len(c) : i < j => c[i][2] <= c[j][2]

\* 2. A leader that serves owns every Sending row: none is left from an older
\*    epoch, where no sender would ever settle or recover it.
NoOrphanSending ==
  \A p \in Procs :
    (phase[p] = "ready" /\ holder = p /\ mine[p] = epoch /\ out.st = "sending")
      => out.e = mine[p]

\* 3. Every POST that reached the receiver follows a committed Sending row of
\*    the same epoch, so the receiver can always dedup it by the delivery id.
PostFollowsCommit ==
  \A x \in effects : \E i \in 1..Len(log) : log[i] = <<"outbox", x[2], "sending">>

\* Witness claims (each VIOLATED where reachable):
\* W1: a zombie's write is refused by a store's fence.
NoRefusal == ~refused
\* W2: a zombie's POST reached the receiver after its successor had already
\*     recovered the row to Unknown (at least once, deduped by the delivery id).
NoLatePost == \A x \in effects : ~x[3]
\* W3: recovery turned a Sending row into Unknown.
NoUnknown == out.st # "unknown"
\* W4: a successor revoked a session while a zombie still believed it led.
NoRevokeBesideZombie ==
  ~(session = "revoked" /\ \E p \in Procs : phase[p] = "ready" /\ mine[p] < epoch)

Witness == TRUE

\* Bounds the run: at most this many committed writes.
Bound == Len(log) <= 3

ControlScope == TRUE
=============================================================================
