---- MODULE SshForward ----
\* One registered SSH gateway, reached from the desktop app, with both ends
\* of the path. On the laptop the app binds a loopback TCP listener when
\* the gateway is added and holds it until the gateway is removed. Each
\* accepted connection is joined to a local unix socket that one private
\* ssh master per host makes in a 0700 directory the app owns (`-L
\* <local.sock>:<gateway.sock>`). On the host the master's channel reaches
\* the gateway's unix socket, in a 0700 directory only the gateway's user
\* can bind. The gateway also keeps its loopback TCP port for host-local
\* clients; any user on the host may bind that port while the gateway is
\* down, and the gateway then cannot start until it is free. Each master
\* spawn gets the next generation, and a master speaks only through
\* notices (ready, exit) that reach the owner later, in any order, each
\* once. Exits are classified from stderr as needing
\* interactive auth, or anything else. A connection sends the credential
\* first and reads the ready reply, which names the gateway, after.
EXTENDS Naturals, FiniteSets, TLC
CONSTANTS MaxGen, K, Conns

Gens == 1..MaxGen
Stopped == {"NeedsAuth", "Unreachable"}
Phases == {"Idle", "Starting", "Up", "Lost", "Backoff", "NeedsAuth", "Unreachable",
           "Removing", "Removed"}
Peers == {"none", "gateway", "hostUser"}
\* What the path of the current generation's local.sock leads to: its
\* master, nobody, or another owner's master. The name hashes the owner
\* kind, pid, gateway id and generation, so an older generation's master
\* binds a path of its own.
OurSock == "ours"
NoSock == "none"
OtherSock == "other"

\* phase, gen, timer, fails: the master's owner (fails: master exits in a
\* row before ready). proc, inbox: the master processes and their notices
\* not yet handled. localSock: which master the app's local.sock path now
\* leads to. bound, lapSquat: the app's listener holds its port; a
\* program on the laptop holds it. conn, peer: each connection and what
\* answers it. refusal: the entry's final refusal. tcp, hostGw: who holds
\* the gateway's TCP port on the host (the gateway, while it runs, nobody,
\* or another user); which gateway runs there ("ours", "fresh" after a
\* reinstall, "copied" when another id took over our credentials).
\* leaked (the credential reached anything but the gateway on the host),
\* removed, stopDue: ghosts.
VARIABLES phase, gen, timer, fails, proc, inbox, bound, lapSquat, conn, peer,
          refusal, tcp, hostGw, leaked, removed, stopDue, localSock
vars == <<phase, gen, timer, fails, proc, inbox, bound, lapSquat, conn, peer,
          refusal, tcp, hostGw, leaked, removed, stopDue, localSock>>
owner == <<phase, gen, timer, fails>>
masters == <<proc, inbox, localSock>>
laptop == <<bound, lapSquat>>
host == <<tcp, hostGw>>
client == <<conn, peer, refusal, leaked>>

Init == /\ phase = "Idle" /\ gen = 0 /\ timer = FALSE /\ fails = 0
        /\ proc = [g \in Gens |-> "none"] /\ inbox = {}
        /\ bound = TRUE /\ lapSquat = FALSE
        /\ conn = [c \in Conns |-> "idle"] /\ peer = [c \in Conns |-> "none"]
        /\ refusal = "none" /\ tcp = "gateway" /\ hostGw = "ours"
        /\ leaked = FALSE /\ removed = FALSE /\ stopDue = FALSE /\ localSock = NoSock

Min(a, b) == IF a < b THEN a ELSE b
MasterUp == gen > 0 /\ proc[gen] = "up"
Joined == {"sent", "open"}
GwUp == tcp = "gateway"

\* The listener is held for the life of the registration, whatever the
\* master does.
ListenerFollowsMaster == FALSE

\* What a channel of the master reaches on the host: the gateway's unix
\* socket, which only the gateway can bind.
Target == "unix"
HostPeer == IF Target = "unix"
            THEN IF GwUp THEN "gateway" ELSE "none"
            ELSE CASE tcp = "gateway" -> "gateway"
                   [] tcp = "hostUser" -> "hostUser"
                   [] tcp = "free" -> "none"

\* The connections in S close; a closed connection has no peer.
Close(S) == /\ conn' = [c \in Conns |-> IF c \in S THEN "idle" ELSE conn[c]]
            /\ peer' = [c \in Conns |-> IF c \in S THEN "none" ELSE peer[c]]
ViaMaster == {c \in Conns: conn[c] \in Joined}

----------------------------------------------------------------------------
\* The owner starts the next master generation.
Spawn ==
  /\ gen < MaxGen
  /\ gen' = gen + 1 /\ phase' = "Starting" /\ timer' = FALSE
  /\ proc' = [proc EXCEPT ![gen + 1] = "starting"]
  /\ UNCHANGED <<fails, inbox, localSock, laptop, client, host, removed, stopDue>>

\* A connection waits on the listener, or the gateway was just added.
Start == phase = "Idle" /\ refusal = "none" /\ Spawn
\* The backoff wait ends.
Respawn == timer /\ Spawn

\* A master that does not report ready in time is asked to stop; its exit
\* is awaited before another spawn.
StartTimeout ==
  /\ phase = "Starting" /\ phase' = "Lost"
  /\ UNCHANGED <<gen, timer, fails, masters, laptop, client, host, removed, stopDue>>

\* The person removes the gateway: the listener is unbound, every
\* connection closes, and a live master is asked to stop; the owner waits
\* for its exit, and nothing is started again.
Remove ==
  /\ phase \notin {"Removing", "Removed"}
  /\ phase' = IF phase \in {"Starting", "Up", "Lost"} THEN "Removing" ELSE "Removed"
  /\ timer' = FALSE /\ removed' = TRUE
  /\ bound' = FALSE
  /\ Close(Conns)
  /\ UNCHANGED <<gen, fails, masters, lapSquat, refusal, leaked, host, stopDue>>

\* The person fixed what stopped the master (signed in once in a
\* terminal, or the host is back) and presses Retry.
PersonRetries ==
  /\ phase \in Stopped /\ phase' = "Idle" /\ fails' = 0 /\ stopDue' = FALSE
  /\ UNCHANGED <<gen, timer, masters, laptop, client, host, removed>>

\* A notice reaches the owner. Only the current generation's ready
\* counts, and only while Starting.
HandleReady(g) ==
  /\ <<"ready", g>> \in inbox /\ inbox' = inbox \ {<<"ready", g>>}
  /\ IF g = gen /\ phase = "Starting"
     THEN /\ phase' = "Up" /\ fails' = 0
          /\ bound' = IF ListenerFollowsMaster THEN ~lapSquat ELSE bound
     ELSE UNCHANGED <<phase, fails, bound>>
  /\ UNCHANGED <<gen, timer, proc, localSock, lapSquat, client, host, removed, stopDue>>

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
  /\ UNCHANGED <<gen, proc, localSock, lapSquat, client, host, removed>>

Handle == \E g \in Gens: HandleReady(g) \/ HandleExit(g, "auth") \/ HandleExit(g, "other")

----------------------------------------------------------------------------
\* The world. A starting master binds its local socket, and reports ready
\* only once a test connect through it reached the gateway's socket; or it
\* exits; a master that is up can exit, and the connections joined
\* through it close with it. While starting, its stderr may say it needed
\* interactive auth.
Ready(g) ==
  /\ proc[g] = "starting" /\ HostPeer # "none"
  /\ proc' = [proc EXCEPT ![g] = "up"]
  /\ localSock' = IF g = gen THEN OurSock ELSE localSock
  /\ inbox' = inbox \cup {<<"ready", g>>}
  /\ UNCHANGED <<conn, peer>>
Exit(g) ==
  /\ proc[g] \in {"starting", "up"}
  /\ \E why \in IF proc[g] = "starting" THEN {"auth", "other"} ELSE {"other"}:
       proc' = [proc EXCEPT ![g] = "gone"] /\ inbox' = inbox \cup {<<why, g>>}
  /\ localSock' = IF localSock = OurSock /\ g = gen THEN NoSock ELSE localSock
  /\ Close(ViaMaster)

\* A program on the laptop takes the app's port, which it can only do
\* while the app does not hold it.
LaptopSquat == ~removed /\ ~bound /\ ~lapSquat /\ lapSquat' = TRUE
  /\ UNCHANGED <<owner, masters, bound, client, host, removed, stopDue>>

\* The gateway on the host stops (an update, a crash): its unix socket
\* answers nobody and its TCP port is free; another user on the host may
\* bind that port first. When it starts again it may be a reinstall that
\* does not know our credential, or another gateway that took over our
\* credentials with its own id. Only our own gateway is stopped in the
\* model: stopping another adds nothing.
GatewayStops == GwUp /\ hostGw = "ours" /\ tcp' = "free"
  /\ Close({c \in Conns: conn[c] \in Joined /\ peer[c] = "gateway"})
  /\ UNCHANGED <<owner, masters, laptop, refusal, leaked, hostGw, removed, stopDue>>
GatewayStarts == tcp = "free" /\ tcp' = "gateway"
  /\ hostGw' \in (IF hostGw = "ours" /\ ~removed THEN {"ours", "fresh", "copied"} ELSE {hostGw})
  /\ UNCHANGED <<owner, masters, laptop, client, removed, stopDue>>
HostUserBinds == tcp = "free" /\ tcp' = "hostUser"
  /\ UNCHANGED <<owner, masters, laptop, client, hostGw, removed, stopDue>>

\* Another owner (the CLI) runs its own master for the same gateway, with
\* StreamLocalBindUnlink. Its local socket name hashes its own owner kind,
\* pid, gateway id and generation, so it never touches ours.
SameName == FALSE
OtherOwnerBinds == SameName /\ localSock # OtherSock /\ localSock' = OtherSock
  /\ Close(ViaMaster)
  /\ UNCHANGED <<owner, proc, inbox, laptop, refusal, leaked, host, removed, stopDue>>

World ==
  \/ OtherOwnerBinds
  \/ \E g \in Gens: (Ready(g) \/ Exit(g))
       /\ UNCHANGED <<owner, laptop, refusal, leaked, host, removed, stopDue>>
  \/ LaptopSquat \/ GatewayStops \/ GatewayStarts \/ HostUserBinds

----------------------------------------------------------------------------
\* The app opens a connection to the gateway's listener. The app's
\* listener accepts it and, once the master is up, joins it to the
\* master's local socket; the master's channel reaches the target on the
\* host, and the client sends the credential at once. A connection that
\* arrives while the master is not up waits a bounded time and closes,
\* and one that finds nothing at the target closes; neither changes
\* anything, so the model leaves them out. Without the app's listener, a
\* program on the laptop may answer: the app sends it the credential, and
\* whatever it answers after that no longer matters.
Connect(c) ==
  /\ conn[c] = "idle" /\ ~removed /\ refusal = "none"
  /\ LET p == IF bound THEN IF phase = "Up" /\ MasterUp /\ localSock = OurSock THEN HostPeer ELSE "none"
              ELSE IF lapSquat THEN "laptopProgram" ELSE "none"
     IN /\ p # "none"
        /\ leaked' = (leaked \/ p # "gateway")
        /\ IF p = "laptopProgram" THEN UNCHANGED <<conn, peer>>
           ELSE conn' = [conn EXCEPT ![c] = "sent"] /\ peer' = [peer EXCEPT ![c] = p]
  /\ UNCHANGED <<owner, masters, laptop, refusal, host, removed, stopDue>>

\* The peer answers the credential, then the ready reply names its id.
\* The gateway refuses a credential it does not know (authRefused); a
\* ready reply with another id than the one pinned at add is wrong_gateway.
\* Both are final: every connection closes and none opens again. A
\* program that read the credential may answer anything.
Reply(c) ==
  /\ conn[c] = "sent"
  /\ \E r \in IF peer[c] = "gateway"
              THEN {CASE hostGw = "fresh" -> "authRefused"
                      [] hostGw = "copied" -> "wrong_gateway"
                      [] OTHER -> "open"}
              ELSE {"open", "wrong_gateway"}:
       IF r = "open"
       THEN conn' = [conn EXCEPT ![c] = "open"] /\ UNCHANGED <<peer, refusal>>
       ELSE refusal' = r /\ Close(Conns)
  /\ UNCHANGED <<owner, masters, laptop, leaked, host, removed, stopDue>>

Next == Start \/ Respawn \/ StartTimeout \/ Remove \/ PersonRetries \/ Handle \/ World
        \/ \E c \in Conns: Connect(c) \/ Reply(c)

Spec == Init /\ [][Next]_vars

\* The connections are interchangeable.
Symmetric == Permutations(Conns)

----------------------------------------------------------------------------
TypeOK == /\ phase \in Phases /\ gen \in 0..MaxGen /\ timer \in BOOLEAN /\ fails \in 0..K
          /\ proc \in [Gens -> {"none", "starting", "up", "gone"}]
          /\ inbox \subseteq ({"ready", "auth", "other"} \X Gens)
          /\ bound \in BOOLEAN /\ lapSquat \in BOOLEAN
          /\ conn \in [Conns -> {"idle", "sent", "open"}]
          /\ peer \in [Conns -> Peers]
          /\ refusal \in {"none", "authRefused", "wrong_gateway"}
          /\ tcp \in {"free", "gateway", "hostUser"}
          /\ hostGw \in {"ours", "fresh", "copied"}
          /\ leaked \in BOOLEAN /\ removed \in BOOLEAN /\ stopDue \in BOOLEAN
          /\ localSock \in {OurSock, NoSock, OtherSock}

\* The credential reaches only the gateway on the host, because every
\* connection's peer is a socket only we or the gateway can bind.
CredentialStaysHome == ~leaked

\* While the gateway is registered the app's listener holds its port, so
\* no program on the laptop does.
PortHeld == ~removed => bound /\ ~lapSquat

\* While the owner says Up, the app's local socket leads to the current
\* master, so connections are not lost while nothing triggers a respawn.
UpMeansReachable == phase = "Up" /\ MasterUp => localSock = OurSock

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

\* Remove unbinds the listener, closes every connection, and leaves no
\* master once its exit is in.
RemoveEndsAll ==
  /\ removed => ~bound /\ ~timer /\ \A c \in Conns: conn[c] = "idle"
  /\ phase = "Removed" => \A g \in Gens: proc[g] \notin {"starting", "up"}

\* After an auth failure, or K fast failures in a row, nothing retries or
\* restarts until the person acts.
NoRetryWhileStopped == stopDue => phase \in Stopped \cup {"Removed"} /\ ~timer

\* A refusal comes only from a real change on the host: authRefused when
\* the gateway there no longer knows our credential, wrong_gateway when it
\* answers with another id.
RefusalIsReal == /\ refusal = "authRefused" => hostGw = "fresh"
                 /\ refusal = "wrong_gateway" => hostGw = "copied"

\* A refusal is final: no connection opens again until the person re-adds
\* or removes the gateway.
RefusalHolds == refusal # "none" => \A c \in Conns: conn[c] = "idle"
====
