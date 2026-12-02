---- MODULE SshForward ----
\* One SSH gateway's forward, run by one owner: the desktop app, or one
\* `nessa host open`. The owner runs one ssh process at a time that carries
\* both of the gateway's forwards: 127.0.0.1:<pN> to the gateway's native
\* pinned-TLS port, for the app, and 127.0.0.1:<pW> to its loopback http
\* port, for the browser. Here the two are one port: they are bound, lost
\* and freed together. ssh never shares a connection or prompts
\* (BatchMode); its exits are classified from stderr as needing
\* interactive auth, or anything else. Each spawn gets the next
\* generation. A process speaks only through notices (ready, exit) that
\* reach the owner later, in any order, each once; the owner applies a
\* notice only when it names the current generation. The kernel is the
\* authority on who holds a port: a forward that cannot bind exits, and
\* once a forward is gone another program may take its port. That program
\* relays bytes to the real gateway through any forward still listening,
\* and otherwise answers with a key of its own. The
\* app's channel is TLS that verifies the gateway's key pinned at add, so a
\* relay carries only ciphertext. The gateway entry is abstract:
\* GatewayEntry.tla owns its mounts and refusals. Here it appears only as
\* the connect attempts it makes, each of which asks the owner for the
\* current URL, and the outcome it reports.
EXTENDS Naturals, FiniteSets
CONSTANTS MaxGen, Ports, K

Gens == 1..MaxGen
Live == {"starting", "listening"}
Stopped == {"NeedsAuth", "Unreachable"}
OwnerPhases == {"Idle", "Starting", "Up", "Lost", "Backoff", "NeedsAuth", "Unreachable",
                "Removing", "Removed"}
EntryPhases == {"Waiting", "Connecting", "Connected", "Refused", "WrongGateway", "Gone"}

\* phase, gen, upPort, timer, lastPort, fails: the owner (fails: ssh exits
\* in a row before ready). proc, pport, inbox: the forward processes, the
\* port each was told to bind, and their notices not yet handled. other:
\* a port another program holds (0: none). entry, via: the gateway entry and
\* the port of its connection. handedOk, leaked, removed, stopDue: ghosts.
VARIABLES phase, gen, upPort, timer, lastPort, fails, proc, pport, inbox, other,
          entry, via, handedOk, leaked, removed, stopDue
vars == <<phase, gen, upPort, timer, lastPort, fails, proc, pport, inbox, other,
          entry, via, handedOk, leaked, removed, stopDue>>
owner == <<phase, gen, upPort, timer, lastPort, fails>>
world == <<proc, pport, inbox, other>>
client == <<entry, via, handedOk, leaked>>

Init == /\ phase = "Idle" /\ gen = 0 /\ upPort = 0 /\ timer = FALSE /\ lastPort = 1
        /\ fails = 0
        /\ proc = [g \in Gens |-> "none"] /\ pport = [g \in Gens |-> 0]
        /\ inbox = {} /\ other = 0
        /\ entry = "Waiting" /\ via = 0
        /\ handedOk = TRUE /\ leaked = FALSE /\ removed = FALSE /\ stopDue = FALSE

\* Who holds port p now, as the kernel sees it.
Held(p) == other = p \/ \E g \in Gens: proc[g] = "listening" /\ pport[g] = p
Ours(p) == \E g \in Gens: proc[g] = "listening" /\ pport[g] = p
\* A relay can reach the gateway only through a forward that is listening.
RelayWorks == \E g \in Gens: proc[g] = "listening"
Min(a, b) == IF a < b THEN a ELSE b

----------------------------------------------------------------------------
\* The owner spawns the next generation, told to bind port p: the
\* gateway's last port when it is free, so the browser's origin survives a
\* restart, otherwise a new one. The port can still be taken between the
\* owner's look and ssh's bind; ssh then exits.
NextPorts == IF lastPort # 0 /\ ~Held(lastPort) THEN {lastPort} ELSE Ports \ {lastPort}
Spawn == \E p \in NextPorts:
  /\ gen < MaxGen
  /\ gen' = gen + 1 /\ phase' = "Starting" /\ timer' = FALSE
  /\ proc' = [proc EXCEPT ![gen + 1] = "starting"]
  /\ pport' = [pport EXCEPT ![gen + 1] = p]
  /\ UNCHANGED <<upPort, lastPort, fails, inbox, other, client, removed, stopDue>>

\* First use of a registered gateway starts its forward.
Start == phase = "Idle" /\ Spawn

\* The backoff wait ends.
Respawn == timer /\ Spawn

\* A start that does not report ready in time is asked to stop. Its exit
\* is still awaited before another spawn.
StartTimeout ==
  /\ phase = "Starting" /\ phase' = "Lost"
  /\ UNCHANGED <<gen, upPort, timer, lastPort, fails, world, client, removed, stopDue>>

\* The person removes the gateway. A live forward is asked to stop and the
\* owner waits for its exit; nothing is spawned again.
Remove ==
  /\ phase \notin {"Removing", "Removed"}
  /\ phase' = IF phase \in {"Starting", "Up", "Lost"} THEN "Removing" ELSE "Removed"
  /\ upPort' = 0 /\ timer' = FALSE /\ removed' = TRUE
  /\ entry' = "Gone"
  /\ UNCHANGED <<gen, lastPort, fails, world, via, handedOk, leaked, stopDue>>

\* The person fixed what stopped the forward (signed in once in a
\* terminal, or the host is back) and presses Retry. Only this leaves a
\* stop state.
PersonRetries ==
  /\ phase \in Stopped /\ phase' = "Idle" /\ fails' = 0 /\ stopDue' = FALSE
  /\ UNCHANGED <<gen, upPort, timer, lastPort, world, client, removed>>

\* A notice reaches the owner.
HandleReady(g) ==
  /\ <<"ready", g>> \in inbox /\ inbox' = inbox \ {<<"ready", g>>}
  /\ IF g = gen /\ phase = "Starting"
     THEN phase' = "Up" /\ upPort' = pport[g] /\ lastPort' = pport[g] /\ fails' = 0
     ELSE UNCHANGED <<phase, upPort, lastPort, fails>>
  /\ UNCHANGED <<gen, timer, proc, pport, other, client, removed, stopDue>>

\* An exit of the current generation. needs_interactive_auth (Permission
\* denied, host key verification, a prompt) stops at once: a retry would
\* prompt again on the person's server. Any other exit backs off; one
\* before ready counts as a fast failure, and K in a row stop the forward
\* as unreachable until the person retries.
HandleExit(g, why) ==
  /\ <<why, g>> \in inbox /\ inbox' = inbox \ {<<why, g>>}
  /\ LET current == g = gen /\ phase \in {"Starting", "Up", "Lost"}
         fast == phase # "Up"
     IN /\ stopDue' = (stopDue \/ (current /\ (why = "auth" \/ (fast /\ fails + 1 >= K))))
        /\ IF current /\ why = "auth"
           THEN phase' = "NeedsAuth" /\ timer' = FALSE /\ upPort' = 0 /\ UNCHANGED fails
           ELSE IF current /\ ~fast
           THEN phase' = "Backoff" /\ timer' = TRUE /\ upPort' = 0 /\ fails' = 0
           ELSE IF current /\ fails + 1 >= K
           THEN phase' = "Unreachable" /\ timer' = FALSE /\ upPort' = 0 /\ fails' = Min(fails + 1, K)
           ELSE IF current
           THEN phase' = "Backoff" /\ timer' = TRUE /\ upPort' = 0 /\ fails' = Min(fails + 1, K)
           ELSE IF g = gen /\ phase = "Removing"
           THEN phase' = "Removed" /\ UNCHANGED <<upPort, timer, fails>>
           ELSE UNCHANGED <<phase, upPort, timer, fails>>
  /\ UNCHANGED <<gen, lastPort, proc, pport, other, client, removed>>

Handle == \E g \in Gens: HandleReady(g) \/ HandleExit(g, "auth") \/ HandleExit(g, "other")

----------------------------------------------------------------------------
\* The world. A starting forward binds its port, or exits when the port is
\* taken (ExitOnForwardFailure). Ready comes from ssh itself once its
\* forwards are bound, never from a probe of the port.
Bind(g) ==
  /\ proc[g] = "starting"
  /\ IF Held(pport[g])
     THEN proc' = [proc EXCEPT ![g] = "gone"] /\ inbox' = inbox \cup {<<"other", g>>}
     ELSE proc' = [proc EXCEPT ![g] = "listening"] /\ inbox' = inbox \cup {<<"ready", g>>}
  /\ UNCHANGED <<pport, other>>

\* A forward exits. While starting, stderr may say it needed interactive
\* auth; any exit may be anything else.
Exit(g) ==
  /\ proc[g] \in Live
  /\ \E why \in IF proc[g] = "starting" THEN {"auth", "other"} ELSE {"other"}:
       proc' = [proc EXCEPT ![g] = "gone"] /\ inbox' = inbox \cup {<<why, g>>}
  /\ UNCHANGED <<pport, other>>

\* Another program takes the gateway's remembered port while it is free,
\* and keeps it.
Squat == other = 0 /\ ~Held(1) /\ other' = 1 /\ UNCHANGED <<proc, pport, inbox>>

World ==
  /\ \/ \E g \in Gens: Bind(g) \/ Exit(g)
     \/ Squat
  /\ UNCHANGED <<owner, client, removed, stopDue>>

----------------------------------------------------------------------------
\* The entry's connect asks the owner for the current URL. Only Up answers
\* one; anything else answers "not yet", and the entry stays Waiting.
Resolve ==
  /\ entry = "Waiting" /\ phase = "Up"
  /\ entry' = "Connecting" /\ via' = upPort
  /\ handedOk' = (phase = "Up" /\ via' = pport[gen])
  /\ UNCHANGED <<owner, world, leaked, removed, stopDue>>

\* The app's channel to the gateway is TLS that verifies the key pinned at
\* add; the credential is sent only inside it.
UsesTls == TRUE

\* The connection reaches whatever holds the port now. When the program
\* there relays to a listening forward, the TLS handshake reaches the real
\* gateway, whose key checks; otherwise its own key does not. Without TLS the credential would cross the relay in the
\* clear, even after a signed challenge passed through it. A program that
\* does not complete the handshake, or nobody, is a lost connection: the
\* entry asks for the current URL again.
Dial ==
  /\ entry = "Connecting"
  /\ LET at == IF Ours(via) THEN "ours" ELSE IF other = via THEN "relay" ELSE "nobody"
         gateway == at = "ours" \/ (at = "relay" /\ RelayWorks)
         readable == at # "ours" /\ ~UsesTls
     IN /\ leaked' = (leaked \/ (gateway /\ readable))
        /\ CASE gateway -> entry' = "Connected"
             [] at = "relay" -> entry' = "Waiting"
             [] OTHER -> entry' = "Waiting"
  /\ UNCHANGED <<owner, world, via, handedOk, removed, stopDue>>

\* The path under a connection is gone: the connection closes.
Drop ==
  /\ entry = "Connected"
  /\ ~(Ours(via) \/ (other = via /\ RelayWorks))
  /\ entry' = "Waiting"
  /\ UNCHANGED <<owner, world, via, handedOk, leaked, removed, stopDue>>

Next == Start \/ Respawn \/ StartTimeout \/ Remove \/ PersonRetries \/ Handle \/ World
        \/ Resolve \/ Dial \/ Drop

Spec == Init /\ [][Next]_vars

----------------------------------------------------------------------------
TypeOK == /\ phase \in OwnerPhases /\ gen \in 0..MaxGen /\ upPort \in Ports \cup {0}
          /\ timer \in BOOLEAN /\ lastPort \in Ports \cup {0} /\ fails \in 0..K
          /\ proc \in [Gens -> {"none", "starting", "listening", "gone"}]
          /\ pport \in [Gens -> Ports \cup {0}]
          /\ inbox \subseteq ({"ready", "auth", "other"} \X Gens)
          /\ other \in Ports \cup {0}
          /\ entry \in EntryPhases /\ via \in Ports \cup {0}
          /\ handedOk \in BOOLEAN /\ leaked \in BOOLEAN
          /\ removed \in BOOLEAN /\ stopDue \in BOOLEAN

\* At most one forward process of this owner is alive.
OneLive == Cardinality({g \in Gens: proc[g] \in Live}) <= 1

\* When the owner says nothing runs, nothing of this gateway's runs: so a
\* spawn never makes a second one.
DownMeansDown == phase \in {"Idle", "Backoff", "Removed"} \cup Stopped =>
                   \A g \in Gens: proc[g] \notin Live

\* Up is the current generation's own ready: its port, and if that process
\* has gone since, its exit is on the way to the owner.
UpIsCurrent ==
  phase = "Up" =>
    /\ upPort = pport[gen] /\ proc[gen] \in {"listening", "gone"}
    /\ (proc[gen] = "gone" => <<"other", gen>> \in inbox)

\* Every URL handed to the entry was the current generation's Up.
HandedIsCurrent == handedOk

\* After Remove nothing restarts the forward.
RemovedStaysDown == removed => phase \in {"Removing", "Removed"} /\ ~timer

\* A stale port, or a program on it, never turns into a refusal.
RefusalIsReal == entry \notin {"Refused", "WrongGateway"}

\* The credential is never readable by a program between the app and the
\* gateway, even one that relays to the real gateway.
CredentialStaysHome == ~leaked

\* Once ssh needed interactive auth, or failed K times in a row before
\* ready, nothing retries or restarts until the person acts.
NoRetryWhileStopped == stopDue => phase \in Stopped \cup {"Removed"} /\ ~timer
====
