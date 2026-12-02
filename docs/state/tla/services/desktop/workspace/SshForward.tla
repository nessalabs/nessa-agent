---- MODULE SshForward ----
\* One registered SSH gateway, reached from the desktop host. The host
\* process binds a loopback listener for the gateway when it is added and
\* holds it until the gateway is removed: ssh only carries bytes. A private
\* ssh master per host (ControlMaster=yes, its ControlPath in a 0700 dir
\* the host process owns, BatchMode) carries the connections; each
\* accepted connection is piped through `ssh -S <ctl> -W
\* 127.0.0.1:<hostPort> <host>`. Each master spawn gets the next
\* generation, and a master speaks only through notices (ready, exit) that
\* reach the owner later, in any order, each once. Exits are classified
\* from stderr as needing interactive auth, or anything else. Because the
\* listener stays bound through every master state, no other program can
\* take its port; another program may take it only when it is unbound. The
\* gateway's ready reply names its id, pinned at add; a different id
\* through our own listener is a real identity change. The browser
\* listener, which exists only while `nessa host open` asks for it, is
\* bound and held the same way and is not modeled separately.
EXTENDS Naturals, FiniteSets
CONSTANTS MaxGen, K

Gens == 1..MaxGen
Stopped == {"NeedsAuth", "Unreachable"}
Phases == {"Idle", "Starting", "Up", "Lost", "Backoff", "NeedsAuth", "Unreachable",
           "Removing", "Removed"}
EntryPhases == {"Idle", "Accepted", "Piped", "Connected", "IdentityChanged", "Gone"}

\* phase, gen, timer, fails: the master's owner (fails: master exits in a
\* row before ready). proc, inbox: the master processes and their notices
\* not yet handled. bound, squatted: our listener holds the port; another
\* program holds it. entry, pipeGen: the app's connection and
\* the master it is piped through. hostId: the id of the gateway now on
\* the host. answeredBy, idSeen, removed, stopDue: ghosts for the rules.
VARIABLES phase, gen, timer, fails, proc, inbox, bound, squatted,
          entry, pipeGen, hostId, answeredBy, idSeen, removed, stopDue
vars == <<phase, gen, timer, fails, proc, inbox, bound, squatted,
          entry, pipeGen, hostId, answeredBy, idSeen, removed, stopDue>>
owner == <<phase, gen, timer, fails>>
masters == <<proc, inbox>>
port == <<bound, squatted>>
client == <<entry, pipeGen, answeredBy, idSeen>>

Init == /\ phase = "Idle" /\ gen = 0 /\ timer = FALSE /\ fails = 0
        /\ proc = [g \in Gens |-> "none"] /\ inbox = {}
        /\ bound = TRUE /\ squatted = FALSE
        /\ entry = "Idle" /\ pipeGen = 0 /\ hostId = "ours"
        /\ answeredBy = "none" /\ idSeen = FALSE /\ removed = FALSE /\ stopDue = FALSE

Min(a, b) == IF a < b THEN a ELSE b
MasterUp == gen > 0 /\ proc[gen] = "up"

\* The listener is held for the life of the registration, whatever the
\* master does.
ListenerFollowsMaster == FALSE

----------------------------------------------------------------------------
\* The owner starts the next master generation.
Spawn ==
  /\ gen < MaxGen
  /\ gen' = gen + 1 /\ phase' = "Starting" /\ timer' = FALSE
  /\ proc' = [proc EXCEPT ![gen + 1] = "starting"]
  /\ UNCHANGED <<fails, inbox, port, client, hostId, removed, stopDue>>

\* A connection waits on the listener, or the gateway was just added.
Start == phase = "Idle" /\ Spawn
\* The backoff wait ends.
Respawn == timer /\ Spawn

\* A master that does not report ready in time is asked to stop; its exit
\* is awaited before another spawn.
StartTimeout ==
  /\ phase = "Starting" /\ phase' = "Lost"
  /\ UNCHANGED <<gen, timer, fails, masters, port, client, hostId, removed, stopDue>>

\* The person removes the gateway: the listener is unbound, every
\* connection closes, and a live master is asked to stop; the owner waits
\* for its exit, and nothing is started again.
Remove ==
  /\ phase \notin {"Removing", "Removed"}
  /\ phase' = IF phase \in {"Starting", "Up", "Lost"} THEN "Removing" ELSE "Removed"
  /\ timer' = FALSE /\ removed' = TRUE
  /\ bound' = FALSE
  /\ entry' = "Gone"
  /\ UNCHANGED <<gen, fails, masters, squatted, pipeGen, hostId, answeredBy, idSeen, stopDue>>

\* The person fixed what stopped the master (signed in once in a
\* terminal, or the host is back) and presses Retry.
PersonRetries ==
  /\ phase \in Stopped /\ phase' = "Idle" /\ fails' = 0 /\ stopDue' = FALSE
  /\ UNCHANGED <<gen, timer, masters, port, client, hostId, removed>>

\* A notice reaches the owner. Only the current generation's ready
\* counts, and only while Starting.
HandleReady(g) ==
  /\ <<"ready", g>> \in inbox /\ inbox' = inbox \ {<<"ready", g>>}
  /\ IF g = gen /\ phase = "Starting"
     THEN /\ phase' = "Up" /\ fails' = 0
          /\ bound' = IF ListenerFollowsMaster THEN ~squatted ELSE bound
     ELSE UNCHANGED <<phase, fails, bound>>
  /\ UNCHANGED <<gen, timer, proc, squatted, client, hostId, removed, stopDue>>

\* An exit of the current master. needs_interactive_auth stops at once;
\* anything else backs off, and K fast failures in a row (exits before
\* ready) stop as unreachable. An exit from an older master changes nothing.
HandleExit(g, why) ==
  /\ <<why, g>> \in inbox /\ inbox' = inbox \ {<<why, g>>}
  /\ LET current == g = gen /\ phase \in {"Starting", "Up", "Lost"}
         fast == phase # "Up"
     IN /\ stopDue' = (stopDue \/ (current /\ (why = "auth" \/ (fast /\ fails + 1 >= K))))
        /\ bound' = IF current /\ ListenerFollowsMaster THEN FALSE ELSE bound
        /\ IF current /\ why = "auth"
           THEN phase' = "NeedsAuth" /\ timer' = FALSE /\ UNCHANGED fails
           ELSE IF current /\ ~fast
           THEN phase' = "Backoff" /\ timer' = TRUE /\ fails' = 0
           ELSE IF current /\ fails + 1 >= K
           THEN phase' = "Unreachable" /\ timer' = FALSE /\ fails' = Min(fails + 1, K)
           ELSE IF current
           THEN phase' = "Backoff" /\ timer' = TRUE /\ fails' = Min(fails + 1, K)
           ELSE IF g = gen /\ phase = "Removing"
           THEN phase' = "Removed" /\ UNCHANGED <<timer, fails>>
           ELSE UNCHANGED <<phase, timer, fails>>
  /\ UNCHANGED <<gen, proc, squatted, client, hostId, removed>>

Handle == \E g \in Gens: HandleReady(g) \/ HandleExit(g, "auth") \/ HandleExit(g, "other")

----------------------------------------------------------------------------
\* The world. A starting master connects and reports ready, or exits; a
\* master that is up can exit. While starting, its stderr may say it
\* needed interactive auth.
Ready(g) ==
  /\ proc[g] = "starting" /\ proc' = [proc EXCEPT ![g] = "up"]
  /\ inbox' = inbox \cup {<<"ready", g>>}
Exit(g) ==
  /\ proc[g] \in {"starting", "up"}
  /\ \E why \in IF proc[g] = "starting" THEN {"auth", "other"} ELSE {"other"}:
       proc' = [proc EXCEPT ![g] = "gone"] /\ inbox' = inbox \cup {<<why, g>>}

\* Another program takes the port, which it can only do while nothing of
\* ours holds it. (After Remove the port is no longer ours to hold.)
Squat == ~removed /\ ~bound /\ ~squatted /\ squatted' = TRUE
  /\ UNCHANGED <<owner, masters, bound, client, hostId, removed, stopDue>>

\* The host is reinstalled: a gateway with another id now runs there.
Reinstall == ~removed /\ hostId = "ours" /\ hostId' = "other"
  /\ UNCHANGED <<owner, masters, port, client, removed, stopDue>>

World ==
  \/ \E g \in Gens: (Ready(g) \/ Exit(g))
       /\ UNCHANGED <<owner, port, client, hostId, removed, stopDue>>
  \/ Squat \/ Reinstall

----------------------------------------------------------------------------
\* The app connects to the gateway's listener. Our listener accepts it;
\* without one, another program at the port may answer, or nobody does.
Connect ==
  /\ entry = "Idle" /\ ~removed
  /\ IF bound
     THEN entry' = "Accepted" /\ UNCHANGED answeredBy
     ELSE IF squatted
     THEN entry' = "Piped" /\ answeredBy' = "other"
     ELSE UNCHANGED <<entry, answeredBy>>
  /\ UNCHANGED <<owner, masters, port, pipeGen, idSeen, hostId, removed, stopDue>>

\* An accepted connection is piped through the master once it is up
\* (`ssh -S <ctl> -W`), or closes after a bounded wait; the client then
\* connects again.
Pipe ==
  /\ entry = "Accepted"
  /\ IF phase = "Up" /\ MasterUp
     THEN entry' = "Piped" /\ pipeGen' = gen /\ answeredBy' = "gateway"
     ELSE IF phase = "Up"
     THEN entry' = "Idle" /\ UNCHANGED <<pipeGen, answeredBy>>
     ELSE FALSE
  /\ UNCHANGED <<owner, masters, port, idSeen, hostId, removed, stopDue>>
WaitEnds ==
  /\ entry = "Accepted" /\ entry' = "Idle"
  /\ UNCHANGED <<owner, masters, port, pipeGen, answeredBy, idSeen, hostId, removed, stopDue>>

\* The ready reply names the gateway. A different id than the one pinned
\* at add is identity_changed: refused, with no retry.
Answer ==
  /\ entry = "Piped"
  /\ LET id == IF answeredBy = "gateway" THEN hostId ELSE "other" IN
     IF id = "ours"
     THEN entry' = "Connected" /\ UNCHANGED idSeen
     ELSE entry' = "IdentityChanged" /\ idSeen' = TRUE
  /\ UNCHANGED <<owner, masters, port, pipeGen, answeredBy, hostId, removed, stopDue>>

\* The master under a connection is gone: the connection closes and the
\* client connects again, to the same listener.
Drop ==
  /\ entry \in {"Piped", "Connected"} /\ answeredBy = "gateway"
  /\ proc[pipeGen] # "up"
  /\ entry' = "Idle"
  /\ UNCHANGED <<owner, masters, port, pipeGen, answeredBy, idSeen, hostId, removed, stopDue>>

Next == Start \/ Respawn \/ StartTimeout \/ Remove \/ PersonRetries
        \/ Handle \/ World \/ Connect \/ Pipe \/ WaitEnds \/ Answer \/ Drop

Spec == Init /\ [][Next]_vars

----------------------------------------------------------------------------
TypeOK == /\ phase \in Phases /\ gen \in 0..MaxGen /\ timer \in BOOLEAN /\ fails \in 0..K
          /\ proc \in [Gens -> {"none", "starting", "up", "gone"}]
          /\ inbox \subseteq ({"ready", "auth", "other"} \X Gens)
          /\ bound \in BOOLEAN /\ squatted \in BOOLEAN
          /\ entry \in EntryPhases /\ pipeGen \in 0..MaxGen /\ hostId \in {"ours", "other"}
          /\ answeredBy \in {"none", "gateway", "other"} /\ idSeen \in BOOLEAN
          /\ removed \in BOOLEAN /\ stopDue \in BOOLEAN

\* While the gateway is registered our listener holds its port, so no
\* other program ever does.
PortHeld == ~removed => bound /\ ~squatted

\* At most one master for the host is alive.
OneMaster == Cardinality({g \in Gens: proc[g] \in {"starting", "up"}}) <= 1

\* When the owner says no master runs, none does: so a spawn never makes
\* a second one.
DownMeansDown == phase \in {"Idle", "Backoff", "Removed"} \cup Stopped =>
                   \A g \in Gens: proc[g] \notin {"starting", "up"}

\* Up is the current master's own ready; if that master has gone since,
\* its exit is on the way to the owner.
UpIsCurrent == phase = "Up" => proc[gen] \in {"up", "gone"}
                               /\ (proc[gen] = "gone" => <<"other", gen>> \in inbox)

\* Remove unbinds the listener, closes the connection, and leaves no
\* master once its exit is in.
RemoveEndsAll ==
  /\ removed => ~bound /\ entry = "Gone" /\ ~timer
  /\ phase = "Removed" => \A g \in Gens: proc[g] \notin {"starting", "up"}

\* After an auth failure, or K fast failures in a row, nothing retries or
\* restarts until the person acts.
NoRetryWhileStopped == stopDue => phase \in Stopped \cup {"Removed"} /\ ~timer

\* identity_changed comes only from the gateway on the host, reached
\* through our own listener, when its id really changed.
RefusalIsReal == entry = "IdentityChanged" => answeredBy = "gateway" /\ hostId = "other"

\* identity_changed is final: the entry does not connect again until the
\* person re-adds the gateway (or removes it).
IdentityChangedHolds == idSeen => entry \in {"IdentityChanged", "Gone"}
====
