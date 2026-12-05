---- MODULE SandboxRuns -------------------------------------------------------
\* The leader's run table for one org sandbox (P2-6 thread 6d), one run in
\* it. nessa_sandbox::domain::runs::RunTable is the one authority for the
\* run's state on the leader; the hub feeds it the runner's frames and sends
\* what it asks. The run is launched at command epoch 1 on instance key 1.
\*
\* The runners are the environment. A runner instance of key k dials, says
\* hello listing the runs it holds, replays an end it owes, and is adopted.
\* It sends a connection's output in order, starting after what the leader
\* acked, and applies inputs in order, each once. Connections close; a
\* runner restarts and forgets its runs; another generation (key 2) dials
\* after a reset. Frames of an older connection still arrive, and so do
\* frames of a run of the same name at another epoch. Time passes while no
\* adopted link exists. The hub routes a key's frames to the connection it
\* registered last, which can be newer than the table's link: a runner that
\* redials is registered before its hello reaches the table, so a send the
\* table makes on its own link can be refused, and so can a launch while a
\* snapshot holds the runs. A launch with no adopted link of its key, or one
\* the hub refused, waits queued: the next adopt or tick sends it again. A
\* stop the runner leaves unanswered ends the run past its deadline, and the
\* table owes the runner a stop for it on every adopt whose hello still lists
\* it, until a hello no longer does.
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS
  Scenarios  \* the scenarios a page checks, each chosen at Init

\* Design choices. Each is a definition so a negative control is one edit.
CheckLink == TRUE         \* take a frame only from the link's current connection
CheckEpoch == TRUE        \* take a frame only at the run's command epoch
DropRepeats == TRUE       \* output below the next expected sequence is a repeat
SendOnAdopted == TRUE     \* send only on an adopted link of the run's key
LostByListing == TRUE     \* an adopt whose hello did not list a launched run ends it lost
BudgetBeforeLost == TRUE  \* an unadopted link ends the run only past the lost budget
BoundInput == TRUE        \* a write past the unacked input bound is refused
AbsorbEnd == TRUE         \* an ended run takes no frame
RouteByLink == TRUE       \* a send names the table's connection; the hub refuses any other
OweStop == TRUE           \* a launched run ended without its runner's word owes a stop
KeepOwed == TRUE          \* an owed stop stays owed until a hello no longer lists the run
QueueLaunch == TRUE       \* a launch with no adopted link waits for the next adopt

Keys == {1, 2}
Bound == 1

VARIABLES
  scenario,  \* chosen at Init, never changes
  phase,     \* unlaunched, queued, launching, live, stopping, ended
  cause,     \* why it ended: none, exited, refused, notheld, unreachable, superseded, gap, unsent;
             \* held while a launch the hub refused waits
  ends,      \* how many times the run ended
  started,   \* the runner said started
  next,      \* the next output sequence expected (1 first)
  delivered, \* output handed to the harness: <<inc, ep, seq>> each
  read,      \* output the harness read (acked)
  inNext,    \* inputs written so far
  inAcked,   \* inputs the runner acked
  link,      \* [conn, key, adopted, listed]; conn 0: none
  conns,     \* connections made so far
  unlinked,  \* the link closed and no adopt came since
  long,      \* the lost budget passed while unlinked
  runner,    \* [Keys -> [inc, has, owed, produced, acked, sent, applied]]
  ran,       \* the runner incarnation of key 1 the launch reached (0: none)
  applied,   \* inputs the run's process took, in order
  sends,     \* every frame the leader sent: [ok]
  misjudged, \* a run was ended lost while its runner still held it
  hub,       \* the connection the hub routes to: the one it registered last
  pending,   \* a registered connection whose hello the table has not taken: [conn, key, listed]
  owe        \* the table owes the runner a stop for the ended run

vars == <<scenario, phase, cause, ends, started, next, delivered, read, inNext, inAcked,
          link, conns, unlinked, long, runner, ran, applied, sends, misjudged, hub, pending, owe>>

\* Scenarios.
\*   "output":    key 1 only; output, its acks and replays, connections closing.
\*   "input":     key 1 only; input, its acks and resends, connections closing, a stop.
\*   "restart":   key 1's runner restarts and forgets the run.
\*   "supersede": key 2 dials, as after a reset.
\*   "budget":    the link closes and the lost budget passes.
\*   "stale":     frames of an older connection and of another epoch arrive.
\*   "redial":    key 1's runner redials; the hub registers it before the table takes its hello.
\*   "unanswered": the run is stopped and its runner never answers.
\*   "held":      the hub refuses a launch while a snapshot holds the runs.
Outputs == scenario = "output"
Inputs == scenario = "input"
Restarts == scenario = "restart"
Supersedes == scenario = "supersede"
Budgets == scenario = "budget"
Stale == scenario = "stale"
Redials == scenario = "redial"
Unanswers == scenario = "unanswered"
Helds == scenario = "held"
RunnerKeys == IF Supersedes THEN Keys ELSE {1}
MaxOut == CASE Outputs -> 2 [] Inputs -> 0 [] Redials -> 0 [] Unanswers -> 0 [] Helds -> 0
          [] OTHER -> 1
MaxIn == IF Inputs THEN 2 ELSE 0
MaxConns == CASE Unanswers -> 3 [] Helds -> 1 [] OTHER -> 2

NoLink == [conn |-> 0, key |-> 0, adopted |-> FALSE, listed |-> FALSE]
NoPending == [conn |-> 0, key |-> 0, listed |-> FALSE]
Fresh == [inc |-> 1, has |-> FALSE, owed |-> FALSE, produced |-> 0, acked |-> 0, sent |-> 0, applied |-> 0]
Launched == phase \in {"launching", "live", "stopping"}
Open == phase # "ended"
Sendable == link.conn # 0 /\ link.adopted /\ link.key = 1
MaySend == ~SendOnAdopted \/ Sendable
Sent(ok) == sends' = sends \cup {[ok |-> ok]}

TypeOK ==
  /\ phase \in {"unlaunched", "queued", "launching", "live", "stopping", "ended"}
  /\ ends \in Nat /\ started \in BOOLEAN
  /\ next \in Nat \ {0} /\ read \in Nat
  /\ inNext \in 0..2 /\ inAcked \in 0..2
  /\ conns \in 0..3 /\ unlinked \in BOOLEAN /\ long \in BOOLEAN
  /\ misjudged \in BOOLEAN /\ hub \in 0..3 /\ owe \in BOOLEAN

Init ==
  /\ scenario \in Scenarios
  /\ phase = "unlaunched" /\ cause = "none" /\ ends = 0 /\ started = FALSE
  /\ next = 1 /\ delivered = <<>> /\ read = 0 /\ inNext = 0 /\ inAcked = 0
  /\ link = NoLink /\ conns = 0 /\ unlinked = FALSE /\ long = FALSE
  /\ runner = [k \in Keys |-> Fresh] /\ ran = 0 /\ applied = <<>>
  /\ sends = {} /\ misjudged = FALSE /\ hub = 0 /\ pending = NoPending /\ owe = FALSE

End(c) ==
  /\ phase' = "ended" /\ cause' = c /\ ends' = ends + 1

Abandon(c) ==
  /\ End(c)
  /\ owe' = (owe \/ (OweStop /\ Launched))

Unchanged(vs) == UNCHANGED vs

\* The runner of key k takes inputs from first on, each once and in order.
Apply(k, first) ==
  LET r == runner[k]
      took == IF r.has /\ k = 1 /\ first <= r.applied + 1 /\ inNext > r.applied
                THEN inNext - r.applied ELSE 0
  IN /\ runner' = [runner EXCEPT ![k].applied = @ + took]
     /\ applied' = applied \o [i \in 1..took |-> r.applied + i]

\* A runner instance of key k dials and says hello, listing what it holds.
Hello(k) ==
  /\ ~Redials /\ pending.conn = 0
  /\ k \in RunnerKeys /\ conns < MaxConns
  /\ link' = [conn |-> conns + 1, key |-> k, adopted |-> FALSE, listed |-> runner[k].has]
  /\ conns' = conns + 1
  /\ hub' = conns + 1
  /\ runner' = [runner EXCEPT ![k].sent = runner[k].acked]
  /\ IF k # 1 /\ Open
       THEN Abandon("superseded")
       ELSE UNCHANGED <<phase, cause, ends, owe>>
  /\ UNCHANGED <<scenario, started, next, delivered, read, inNext, inAcked, unlinked, long,
                 ran, applied, sends, misjudged, pending>>

\* Key 1's runner dials and the hub registers the connection, listing what
\* the runner holds now; the table has not taken its hello yet.
Dial ==
  /\ (Redials \/ Unanswers) /\ conns < MaxConns /\ pending.conn = 0
  /\ pending' = [conn |-> conns + 1, key |-> 1, listed |-> runner[1].has]
  /\ conns' = conns + 1
  /\ hub' = conns + 1
  /\ runner' = [runner EXCEPT ![1].sent = runner[1].acked]
  /\ UNCHANGED <<scenario, phase, cause, ends, started, next, delivered, read, inNext, inAcked,
                 link, unlinked, long, ran, applied, sends, misjudged, owe>>

\* The table takes the hello of the registered connection.
Greet ==
  /\ pending.conn # 0
  /\ link' = [conn |-> pending.conn, key |-> pending.key, adopted |-> FALSE,
               listed |-> pending.listed]
  /\ pending' = NoPending
  /\ UNCHANGED <<scenario, phase, cause, ends, started, next, delivered, read, inNext, inAcked,
                 conns, unlinked, long, runner, ran, applied, sends, misjudged, hub, owe>>

\* The runner replays the end it owes, then says adopted; the table resends
\* what the run still needs, sends a queued launch, ends the run lost when
\* the hello did not list it, and sends the stop it owes while the hello
\* lists the run. A send reaches the runner only while the hub still routes
\* to this connection.
Adopted ==
  /\ link.conn # 0 /\ ~link.adopted
  /\ LET k == link.key
         routed == hub = link.conn
         replay == runner[k].owed /\ k = 1 /\ Launched
         notheld == ~replay /\ k = 1 /\ Launched /\ ~link.listed /\ LostByListing
         queued == phase = "queued" /\ k = 1
         stops == owe /\ k = 1 /\ link.listed /\ ~Launched
         settled == owe /\ k = 1 /\ ~link.listed
     IN /\ link' = [link EXCEPT !.adopted = TRUE]
        /\ unlinked' = FALSE /\ long' = FALSE
        /\ IF replay
             THEN /\ End("exited")
                  /\ UNCHANGED <<runner, applied, sends, misjudged, owe, ran>>
             ELSE IF notheld
               THEN /\ End("notheld")
                    /\ misjudged' = (misjudged \/ runner[1].has \/ runner[1].owed)
                    /\ UNCHANGED <<runner, applied, sends, owe, ran>>
               ELSE IF queued
                 THEN /\ IF routed
                           THEN /\ phase' = "launching"
                                /\ Sent(TRUE)
                                /\ runner' = [runner EXCEPT ![1].has = TRUE]
                                /\ ran' = runner[1].inc
                           ELSE UNCHANGED <<phase, sends, runner, ran>>
                      /\ UNCHANGED <<cause, ends, applied, misjudged, owe>>
               ELSE IF stops
                 THEN /\ IF routed
                           THEN /\ runner' = [runner EXCEPT ![1].has = FALSE]
                                /\ Sent(TRUE)
                           ELSE UNCHANGED <<runner, sends>>
                      /\ owe' = (KeepOwed /\ owe)
                      /\ UNCHANGED <<phase, cause, ends, applied, misjudged, ran>>
               ELSE IF settled
                 THEN /\ owe' = FALSE
                      /\ UNCHANGED <<phase, cause, ends, runner, applied, sends, misjudged, ran>>
               ELSE IF k = 1 /\ Launched /\ started /\ routed
                 THEN /\ Apply(1, inAcked + 1)
                      /\ Sent(TRUE)
                      /\ UNCHANGED <<phase, cause, ends, misjudged, owe, ran>>
                 ELSE UNCHANGED <<phase, cause, ends, runner, applied, sends, misjudged, owe, ran>>
  /\ UNCHANGED <<scenario, started, next, delivered, read, inNext, inAcked, conns, hub,
                 pending>>

\* The connection closes.
Close ==
  /\ link.conn # 0 /\ ~Redials /\ ~Helds /\ pending.conn = 0
  /\ link' = NoLink
  /\ unlinked' = Budgets
  /\ UNCHANGED <<scenario, phase, cause, ends, started, next, delivered, read, inNext, inAcked,
                 conns, long, runner, ran, applied, sends, misjudged, hub, pending, owe>>

\* The lost budget passes with no adopted link since the close.
Elapse ==
  /\ Budgets /\ unlinked /\ ~long
  /\ long' = TRUE
  /\ UNCHANGED <<scenario, phase, cause, ends, started, next, delivered, read, inNext, inAcked,
                 link, conns, unlinked, runner, ran, applied, sends, misjudged, hub, pending, owe>>

\* The table's tick.
Tick ==
  /\ Open /\ (BudgetBeforeLost => long) /\ unlinked
  /\ Abandon(IF phase = "queued" THEN "unsent" ELSE "unreachable")
  /\ misjudged' = (misjudged \/ ~long)
  /\ UNCHANGED <<scenario, started, next, delivered, read, inNext, inAcked, link, conns,
                 unlinked, long, runner, ran, applied, sends, hub, pending>>

\* The table's tick past a stop's deadline, the runner silent: the run ends
\* unanswered and the table owes its runner the stop again.
Unanswered ==
  /\ Unanswers /\ phase = "stopping"
  /\ Abandon("unanswered")
  /\ UNCHANGED <<scenario, started, next, delivered, read, inNext, inAcked, link, conns,
                 unlinked, long, runner, ran, applied, sends, misjudged, hub, pending>>

\* A turn starts: the table opens the run and launches it, or queues the
\* launch while no adopted link of its key routes there.
Launch ==
  /\ phase = "unlaunched"
  /\ IF MaySend /\ link.conn # 0 /\ (RouteByLink => hub = link.conn)
       THEN /\ phase' = "launching"
            /\ Sent(Sendable)
            /\ runner' = [runner EXCEPT ![link.key].has = TRUE]
            /\ ran' = IF link.key = 1 THEN runner[1].inc ELSE 0
            /\ UNCHANGED <<cause, ends, owe>>
       ELSE IF QueueLaunch /\ (link.conn = 0 \/ link.key = 1)
         THEN /\ phase' = "queued"
              /\ UNCHANGED <<cause, ends, owe, runner, ran, sends>>
         ELSE /\ Abandon("unsent")
              /\ misjudged' = (misjudged \/ ~long)
              /\ UNCHANGED <<runner, ran, sends>>
  /\ (phase' # "ended" => UNCHANGED misjudged)
  /\ UNCHANGED <<scenario, started, next, delivered, read, inNext, inAcked, link, conns,
                 unlinked, long, applied, hub, pending>>

\* The hub refuses a launch on the table's own adopted link, as while a
\* snapshot holds the runs: the launch waits queued.
Held ==
  /\ Helds /\ phase = "unlaunched" /\ Sendable /\ hub = link.conn
  /\ phase' = IF QueueLaunch THEN "queued" ELSE "ended"
  /\ IF QueueLaunch
       THEN /\ cause' = "held"
            /\ UNCHANGED <<ends, misjudged>>
       ELSE /\ cause' = "unsent" /\ ends' = ends + 1
            /\ misjudged' = (misjudged \/ ~long)
  /\ UNCHANGED <<scenario, started, next, delivered, read, inNext, inAcked, link, conns,
                 unlinked, long, runner, ran, applied, sends, hub, pending, owe>>

\* A queued launch no adopt or tick took within the lost budget of its own
\* queueing is given up; its runner never got it.
QueueTimeout ==
  /\ Helds /\ phase = "queued"
  /\ End("unsent")
  /\ UNCHANGED <<scenario, started, next, delivered, read, inNext, inAcked, link, conns,
                 unlinked, long, runner, ran, applied, sends, misjudged, hub, pending, owe>>

\* The table's tick sends a queued launch again on an adopted link of its
\* key. The gateway also asks the sandbox record that the instance is waking
\* or awake; the record is not modelled here.
Resend ==
  /\ phase = "queued" /\ Sendable /\ (RouteByLink => hub = link.conn)
  /\ phase' = "launching"
  /\ Sent(Sendable)
  /\ runner' = [runner EXCEPT ![link.key].has = TRUE]
  /\ ran' = runner[1].inc
  /\ UNCHANGED <<scenario, cause, ends, started, next, delivered, read, inNext, inAcked, link,
                 conns, unlinked, long, applied, misjudged, hub, pending, owe>>


\* The harness writes an input.
Write ==
  /\ Launched /\ inNext < MaxIn
  /\ BoundInput => inNext - inAcked < Bound
  /\ inNext' = inNext + 1
  /\ IF started /\ MaySend /\ link.conn # 0
       THEN /\ Sent(Sendable)
            /\ LET r == runner[link.key]
                   took == IF r.has /\ link.key = 1 /\ r.applied = inNext THEN 1 ELSE 0
               IN /\ runner' = [runner EXCEPT ![link.key].applied = @ + took]
                  /\ applied' = applied \o [i \in 1..took |-> r.applied + 1]
       ELSE UNCHANGED <<runner, applied, sends>>
  /\ UNCHANGED <<scenario, phase, cause, ends, started, next, delivered, read, inAcked, link,
                 conns, unlinked, long, ran, misjudged, hub, pending, owe>>

\* The harness reads an output frame; the table acks it.
Read ==
  /\ Outputs /\ read < Len(delivered)
  /\ read' = read + 1
  /\ IF Open /\ MaySend /\ link.conn # 0
       THEN /\ Sent(Sendable)
            /\ runner' = [runner EXCEPT ![link.key].acked = IF link.key = 1 THEN read + 1 ELSE @]
       ELSE UNCHANGED <<runner, sends>>
  /\ UNCHANGED <<scenario, phase, cause, ends, started, next, delivered, inNext, inAcked, link,
                 conns, unlinked, long, ran, applied, misjudged, hub, pending, owe>>

\* The leader stops the run.
Stop ==
  /\ (Inputs \/ Unanswers) /\ phase \in {"launching", "live"}
  /\ phase' = "stopping"
  /\ IF MaySend /\ link.conn # 0
       THEN /\ Sent(Sendable)
            /\ IF Unanswers
                 THEN UNCHANGED runner
                 ELSE runner' = [runner EXCEPT ![link.key].has = FALSE,
                                        ![link.key].owed = runner[link.key].has \/ runner[link.key].owed]
       ELSE UNCHANGED <<runner, sends>>
  /\ UNCHANGED <<scenario, cause, ends, started, next, delivered, read, inNext, inAcked, link,
                 conns, unlinked, long, ran, applied, misjudged, hub, pending, owe>>

\* The run's process writes output.
Produce ==
  /\ runner[1].has /\ runner[1].produced < MaxOut
  /\ runner' = [runner EXCEPT ![1].produced = @ + 1]
  /\ UNCHANGED <<scenario, phase, cause, ends, started, next, delivered, read, inNext, inAcked,
                 link, conns, unlinked, long, ran, applied, sends, misjudged, hub, pending, owe>>

\* The run's process exits.
Exit ==
  /\ ~Outputs /\ ~Unanswers /\ ~Helds /\ runner[1].has
  /\ runner' = [runner EXCEPT ![1].has = FALSE, ![1].owed = TRUE]
  /\ UNCHANGED <<scenario, phase, cause, ends, started, next, delivered, read, inNext, inAcked,
                 link, conns, unlinked, long, ran, applied, sends, misjudged, hub, pending, owe>>

\* Key 1's runner restarts and forgets its runs.
Restart ==
  /\ Restarts /\ runner[1].inc = 1
  /\ runner' = [runner EXCEPT ![1] = [Fresh EXCEPT !.inc = 2]]
  /\ link' = IF link.key = 1 THEN NoLink ELSE link
  /\ unlinked' = FALSE
  /\ UNCHANGED <<scenario, phase, cause, ends, started, next, delivered, read, inNext, inAcked,
                 conns, long, ran, applied, sends, misjudged, hub, pending, owe>>

\* The table takes one runner frame: kind, from connection c, of epoch e,
\* naming output <<inc, e, seq>>.
Takes(c, k, e) ==
  /\ (CheckLink => c = link.conn)
  /\ k = 1
  /\ (CheckEpoch => e = 1)
  /\ (AbsorbEnd => Launched)

Taken(kind, c, k, e, inc, seq) ==
  /\ Takes(c, k, e)
  /\ CASE kind = "started" ->
            /\ started' = TRUE
            /\ phase' = IF phase = "launching" THEN "live" ELSE phase
            /\ IF Sendable \/ ~SendOnAdopted
                 THEN /\ Apply(1, inAcked + 1) /\ Sent(Sendable)
                 ELSE UNCHANGED <<runner, applied, sends>>
            /\ UNCHANGED <<cause, ends, next, delivered, inAcked, owe>>
       [] kind = "output" ->
            IF DropRepeats /\ seq < next
              THEN UNCHANGED <<phase, cause, ends, started, next, delivered, inAcked, applied, sends,
                               owe>>
              ELSE IF seq > next
                THEN /\ Abandon("gap")
                     /\ UNCHANGED <<started, next, delivered, inAcked, applied, sends>>
                ELSE /\ next' = next + 1
                     /\ delivered' = Append(delivered, <<inc, e, seq>>)
                     /\ UNCHANGED <<phase, cause, ends, started, inAcked, applied, sends, owe>>
       [] kind = "exited" ->
            /\ End("exited")
            /\ UNCHANGED <<started, next, delivered, inAcked, applied, sends, owe>>
       [] kind = "ack" ->
            /\ inAcked' = IF seq > inAcked /\ seq <= inNext THEN seq ELSE inAcked
            /\ UNCHANGED <<phase, cause, ends, started, next, delivered, applied, sends, owe>>
  /\ UNCHANGED <<scenario, read, inNext, link, conns, unlinked, long, ran, misjudged, hub,
                 pending>>

Dropped ==
  UNCHANGED vars

\* An honest frame from the runner on the current connection.
Honest ==
  /\ link.conn # 0
  /\ LET k == link.key
         r == runner[k]
     IN \/ /\ r.has
           /\ \/ Taken("started", link.conn, k, 1, r.inc, 0)
              \/ ~Takes(link.conn, k, 1) /\ Dropped
        \/ /\ r.sent < r.produced /\ (r.has \/ r.owed)
           /\ runner' = [runner EXCEPT ![k].sent = @ + 1]
           /\ IF Takes(link.conn, k, 1)
                THEN /\ Taken("output", link.conn, k, 1, r.inc, r.sent + 1)
                ELSE UNCHANGED <<scenario, phase, cause, ends, started, next, delivered, read,
                                 inNext, inAcked, link, conns, unlinked, long, ran, applied,
                                 sends, misjudged, hub, pending, owe>>
        \/ /\ r.owed
           /\ \/ Taken("exited", link.conn, k, 1, r.inc, 0) /\ UNCHANGED runner
              \/ ~Takes(link.conn, k, 1) /\ Dropped
        \/ /\ r.applied > 0
           /\ \/ Taken("ack", link.conn, k, 1, r.inc, r.applied) /\ UNCHANGED runner
              \/ ~Takes(link.conn, k, 1) /\ Dropped

\* A frame of an older connection, or of the run's name at another epoch.
Forged ==
  /\ Stale /\ conns > 0
  /\ \E c \in 1..conns, e \in {1, 2}, seq \in 1..MaxOut, kind \in {"output", "exited"} :
       /\ (c # link.conn \/ e # 1)
       /\ IF Takes(c, 1, e)
            THEN Taken(kind, c, 1, e, 0, seq) /\ UNCHANGED runner
            ELSE Dropped

Next ==
  \/ \E k \in Keys : Hello(k)
  \/ Dial \/ Greet
  \/ Adopted \/ Close \/ Elapse \/ Tick \/ Unanswered
  \/ Launch \/ Held \/ Resend \/ QueueTimeout \/ Write \/ Read \/ Stop
  \/ Produce \/ Exit \/ Restart
  \/ Honest \/ Forged

Spec == Init /\ [][Next]_vars

\* ---- invariants ----

\* The harness gets the output of the run's own process, every frame once and in order.
DeliveredIsPrefix ==
  \A i \in 1..Len(delivered) : delivered[i] = <<ran, 1, i>>

\* A run ends once, and an end is final.
EndAbsorbs == ends <= 1 /\ (phase = "ended") = (ends = 1)

\* The run's process takes every input once and in order.
InputAppliedOnce == \A i \in 1..Len(applied) : applied[i] = i

\* The leader keeps no more unacked input than the bound.
UnackedInputBounded == inNext - inAcked <= Bound

\* Every frame the leader sends goes on an adopted link of the run's key.
SendsOnlyOnAdoptedLink == \A x \in sends : x.ok

\* A launched run on an adopted link of its key is one its runner holds or owes an end for.
NoGhostRun == (Launched /\ Sendable) => (runner[1].has \/ runner[1].owed)

\* A run is ended lost, or its launch given up, only when its runner no longer
\* holds it, or past the lost budget.
LostOnlyWhenUnheld == ~misjudged

\* A run that ended while its runner still holds it is owed a stop.
AbandonedIsOwed == (phase = "ended" /\ runner[1].has) => (owe \/ runner[1].owed)


\* Witnesses: claims the model must be able to break, so the invariants above
\* are not vacuous.
NoFullDelivery == Len(delivered) < MaxOut
NoExit == cause # "exited"
NoNotHeld == cause # "notheld"
NoUnreachable == cause # "unreachable"
NoSupersede == cause # "superseded"
NoInput == Len(applied) = 0
NoUnanswered == cause # "unanswered"
NoOwedStop == ~(cause = "unanswered" /\ ~owe /\ ~runner[1].has)
NoQueued == phase # "queued"
NoResend == ~(phase = "launching" /\ cause = "held")
NoLostStop == ~(owe /\ cause = "unanswered" /\ conns = 3 /\ link.adopted /\ runner[1].has)

\* Witness slot. It holds in the design. A witness probe replaces it.
Witness == TRUE

\* Control scope. The design page leaves it TRUE; a negative control may
\* narrow it to the behaviour its counterexample needs.
ControlScope == TRUE
=============================================================================
