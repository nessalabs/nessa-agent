---- MODULE HostInstall ----
\* The box side of installing and updating a gateway on a remote Linux host:
\* the `nessa service` command (plan D2-D4, R4-R7, R11, R14, R18, R19). One
\* host with v1 installed and running, and v2 already staged and reserved by
\* an earlier run; a client may stage v3 and activate v2 or v3, so an
\* activate can be stale. v2 never answers health and v3 does, so both a
\* rollback and a commit happen, and a stale v2 can arrive after v3.
\*
\* Durable facts, each changed by one atomic rename:
\*   dir[v]  the versions directory: absent, partial (unpacked in a temp
\*           directory, not yet renamed in) or staged;
\*   link    the `current` symlink, which the service runs;
\*   st      state.json {machine, current, previous, pending}. pending
\*           reserves one staged version for the activate that follows;
\*   live, copy
\*           the gateway's data directory and the cold copy activate makes
\*           before it starts a new version (data.before-<version>). Each
\*           holds data at a version's schema, or is absent; "fresh" is a
\*           newly provisioned empty store. A live directory a rollback
\*           renames aside (data.failed-<version>) is kept for inspection;
\*           nothing reads it again, so the model does not track it.
\* A version migrates the data to its schema when it starts; an older
\* version cannot run on a newer schema. A gateway refuses to start with no
\* data directory, and refuses namespace_in_use when anything else holds
\* the namespace flock (R18). A running gateway holds it, and so does a
\* `nessa service` call for every step that touches the data directory
\* (copy, aside, copy-in; R31). The call releases it just before it starts
\* the gateway, so another gateway can win that moment.
\* The service is a systemd --user unit (linger required), so it runs
\* whatever link named when it last started, and starts again at boot. Its
\* drain lives in the gateway's memory: any restart admits work again.
\* A desktop-managed gateway (the Linux desktop app's own unit) can be
\* installed on the same namespace at any time, even in the middle of a
\* call, and its gateway (or a hand-run `nessa server`) tries to start at
\* any time. Once its unit file is there, every new mutating call refuses
\* desktop_managed: the desktop updates itself.
\*
\* Calls run on a machine. A home directory shared by two machines (NFS)
\* has flocks that do not see each other; state.json names the owning
\* machine and a call from another is refused (shared_home) before it
\* changes anything. Every mutating subcommand then takes a non-blocking
\* flock or answers `locked`. An ssh drop does not end a call (R5). A call
\* still dies when it is killed or the machine reboots.
\*
\* `status` is read-only and takes no flock. `repair` fixes what a dead call
\* left. pending, naming the exact version-digest, fences activate.
EXTENDS Naturals, FiniteSets
CONSTANTS Calls, Crashes

None == "none"
Versions == {"v1", "v2", "v3"}
Targets == {"v2", "v3"}
Rank(v) == CASE v = "v1" -> 1 [] v = "v2" -> 2 [] v = "v3" -> 3 [] OTHER -> 0
Procs == {"a", "c", "b"}
Machines == {"m1", "m2"}
\* Calls a and c run on the owning machine, call b on another machine that
\* shares the home directory. To fit the state limit, c only prunes.
Machine(p) == IF p = "b" THEN "m2" ELSE "m1"
Commands == {"stage", "activate", "repair", "prune"}
ActSteps == {"act.check", "act.copy", "act.swap", "act.start", "act.health",
             "act.aside", "act.relink", "act.copyin", "act.back"}
Steps == {"idle", "stage.unpack", "stage.rename", "stage.reserve",
          "repair.aside", "repair.copyin", "repair.fix", "prune.delete"} \cup ActSteps
Data == Versions \cup {None, "fresh", "torn"}

VARIABLES dir, link, st, svc, live, copy, desk, ns, lock, pc, arg, from,
          calls, crashes, bad, orphan, settled, seen, statusChanged,
          clash, lateStart, loose
host == <<dir, link, st, svc, live, copy, desk>>
vars == <<host, ns, lock, pc, arg, from, calls, crashes, bad, orphan,
          settled, seen, statusChanged, clash, lateStart, loose>>

NoSnap == [cur |-> None, prev |-> None]
NoSeen == [res |-> None, good |-> TRUE]
Healthy(v) == v # None /\ v \notin bad
Down == [ver |-> None, drained |-> FALSE]
\* Start this install's gateway at v: it refuses with no data directory or
\* while the desktop gateway holds the namespace flock; otherwise it runs
\* and migrates the data forward. Whoever starts it has released ns.
Starts(v) == live \in Versions /\ desk # "running"
StartGw(v) == IF Starts(v) THEN [ver |-> v, drained |-> FALSE] ELSE Down
Migrated(v) == IF Starts(v) /\ Rank(v) > Rank(live) THEN v ELSE live
Run(v) == svc' = StartGw(v) /\ live' = Migrated(v)

Init ==
  /\ bad = {"v2"}
  /\ dir = [v \in Versions |-> IF v = "v3" THEN "absent" ELSE "staged"]
  /\ link = "v1"
  /\ st = [machine |-> "m1", cur |-> "v1", prev |-> None, pend |-> "v2"]
  /\ svc = [ver |-> "v1", drained |-> FALSE]
  /\ live = "v1" /\ copy = None /\ desk = "none"
  /\ ns = None /\ clash = FALSE /\ lateStart = FALSE /\ loose = {}
  /\ lock = [m \in Machines |-> None] /\ pc = [p \in Procs |-> "idle"]
  /\ arg = [p \in Procs |-> None] /\ from = [p \in Procs |-> NoSnap]
  /\ calls = Calls /\ crashes = Crashes
  /\ orphan = FALSE /\ settled = FALSE /\ seen = NoSeen /\ statusChanged = FALSE

Go(p, s) == pc' = [pc EXCEPT ![p] = s]
\* Return: answer the caller, write its receipt, release the flock.
Done(p) == /\ pc' = [pc EXCEPT ![p] = "idle"]
           /\ lock' = [lock EXCEPT ![Machine(p)] = None]
           /\ from' = [from EXCEPT ![p] = NoSnap]
Store == <<live, copy>>
\* A step that renames or copies in the data directory. clash records one
\* that ran while a gateway could write there.
Touch == clash' = (clash \/ svc.ver # None \/ desk = "running")
\* Take the namespace flock, which needs no gateway running.
Take(p) == ns = None /\ desk # "running" /\ svc.ver = None /\ ns' = p

----------------------------------------------------------------------------
\* A call checks the machine (shared_home) and the desktop unit
\* (desktop_managed), then takes its machine's flock (locked). Each refusal
\* changes nothing, which is a stutter here. stage names a version newer
\* than current: the client refuses a downgrade before it uploads. Only v3
\* is staged here (v2 was staged by an earlier run), to fit the state limit.
Start(p, c, v) ==
  /\ pc[p] = "idle" /\ calls > 0 /\ calls' = calls - 1
  /\ st.machine = Machine(p)
  /\ desk = "none"
  /\ lock[Machine(p)] = None /\ lock' = [lock EXCEPT ![Machine(p)] = p]
  /\ c = "stage" => v = "v3" /\ Rank(v) > Rank(st.cur)
  /\ lateStart' = (desk # "none")
  /\ c \in {"repair", "prune"} => v = "v2"
  /\ p = "c" => c = "prune"
  /\ arg' = [arg EXCEPT ![p] = IF c \in {"stage", "activate"} THEN v ELSE None]
  /\ Go(p, CASE c = "stage" -> "stage.unpack"
             [] c = "activate" -> "act.check"
             [] c = "repair" -> "repair.aside"
             [] c = "prune" -> "prune.delete")
  /\ UNCHANGED <<host, ns, from, settled, clash>>

\* stage: unpack into a temp directory, rename it into versions/, then
\* reserve it in pending. A version already staged is only reserved.
StageUnpack(p) ==
  /\ pc[p] = "stage.unpack"
  /\ IF dir[arg[p]] = "staged" THEN Go(p, "stage.reserve") /\ UNCHANGED dir
     ELSE dir' = [dir EXCEPT ![arg[p]] = "partial"] /\ Go(p, "stage.rename")
  /\ UNCHANGED <<link, st, svc, Store, desk, ns, lock, from, clash>>

StageRename(p) ==
  /\ pc[p] = "stage.rename"
  /\ dir' = [dir EXCEPT ![arg[p]] = "staged"] /\ Go(p, "stage.reserve")
  /\ UNCHANGED <<link, st, svc, Store, desk, ns, lock, from, clash>>

StageReserve(p) ==
  /\ pc[p] = "stage.reserve"
  /\ st' = [st EXCEPT !.pend = arg[p]] /\ Done(p)
  /\ UNCHANGED <<dir, link, svc, Store, desk, ns, clash>>

\* activate: proceeds only when its version is the one reserved in pending,
\* staged, and the link and the live data are at the committed current
\* (else repair first: a copy over a half-rolled-back store would lose it).
\* Then gateway.drain closes the gateway only when nothing runs (else busy,
\* nothing changed).
ActCheck(p) ==
  /\ pc[p] = "act.check"
  /\ IF st.pend = arg[p] /\ dir[arg[p]] = "staged" /\ link = st.cur /\ live = st.cur
     THEN \/ Done(p) /\ UNCHANGED svc
          \/ /\ svc' = [svc EXCEPT !.drained = svc.ver # None]
             /\ from' = [from EXCEPT ![p] = [cur |-> st.cur, prev |-> st.prev]]
             /\ Go(p, "act.copy") /\ UNCHANGED lock
     ELSE Done(p) /\ UNCHANGED svc
  /\ UNCHANGED <<dir, link, st, Store, desk, ns, clash>>

\* Check free space while the gateway is drained: without room, reopen it
\* and answer insufficient_space. Then stop the service, which releases its
\* namespace flock, and take the flock: the desktop gateway may have
\* started in that moment (namespace_in_use, nothing to roll back). Copy
\* the data cold (cp -a --reflink=auto into a temp name, renamed into
\* place).
ActCopy(p) ==
  /\ pc[p] = "act.copy"
  /\ IF svc.ver # None
     THEN \/ svc' = [svc EXCEPT !.drained = FALSE] /\ Done(p) /\ UNCHANGED <<live, copy, ns, clash>>
          \/ svc' = Down /\ UNCHANGED <<live, copy, ns, lock, from, pc, clash>>
     ELSE IF desk = "running"
     THEN Done(p) /\ UNCHANGED <<svc, live, copy, ns, clash>>
     ELSE Take(p) /\ copy' = live /\ Touch /\ Go(p, "act.swap")
          /\ UNCHANGED <<svc, live, lock, from>>
  /\ UNCHANGED <<dir, link, st, desk>>

\* The symlink swap can fail (disk full, permissions): start the old
\* version again and answer the failure. Either way the flock is released
\* before the start.
ActSwap(p) ==
  /\ pc[p] = "act.swap"
  /\ ns' = None
  /\ \/ link' = arg[p] /\ Go(p, "act.start") /\ UNCHANGED <<svc, live, lock, from>>
     \/ Run(link) /\ Done(p) /\ UNCHANGED link
  /\ UNCHANGED <<dir, st, copy, desk, clash>>

ActStart(p) ==
  /\ pc[p] = "act.start"
  /\ Run(link) /\ Go(p, "act.health")
  /\ UNCHANGED <<dir, link, st, copy, desk, ns, lock, from, clash>>

\* Wait for /health on this install's own endpoint. The answer names the
\* gateway's identity; another gateway on the machine can answer when this
\* one does not. Only this install's gateway, at the target version,
\* commits: current is the target, previous the version that was current,
\* and pending is cleared. The copy stays until the next update.
ActHealth(p) ==
  /\ pc[p] = "act.health"
  /\ \E ans \in IF Healthy(svc.ver) THEN {[gid |-> "ours", ver |-> svc.ver]}
                ELSE {[gid |-> None, ver |-> None], [gid |-> "desktop", ver |-> arg[p]]}:
       IF ans.gid = "ours" /\ ans.ver = arg[p]
       THEN /\ st' = [st EXCEPT !.cur = arg[p], !.prev = from[p].cur, !.pend = None]
            /\ seen' = [res |-> "activated",
                        good |-> /\ link = arg[p] /\ svc.ver = arg[p] /\ ~svc.drained
                                 /\ Healthy(svc.ver) /\ live = arg[p]]
            /\ Done(p)
       ELSE Go(p, "act.aside") /\ UNCHANGED <<st, lock, from>>
  /\ UNCHANGED <<dir, link, svc, Store, desk, ns, clash>>

\* Roll back, one rename at a time: stop the gateway, take the flock (or
\* answer namespace_in_use when the desktop gateway got the namespace
\* first), rename the live directory aside, point current back, rename the
\* copy in, release, then start. With the live directory missing nothing
\* can start, so a reboot between these steps starts nothing. Renaming the
\* copy in before current points back would let a reboot start the new
\* version on the old data, migrate it again, and lose the only copy.
ActAside(p) ==
  /\ pc[p] = "act.aside"
  /\ IF svc.ver # None
     THEN svc' = Down /\ UNCHANGED <<live, ns, lock, from, pc, clash>>
     ELSE IF desk = "running"
     THEN Done(p) /\ UNCHANGED <<svc, live, ns, clash>>
     ELSE /\ Take(p) /\ live' = None /\ Touch
          /\ Go(p, "act.relink") /\ UNCHANGED <<svc, lock, from>>
  /\ UNCHANGED <<dir, link, st, copy, desk>>

ActRelink(p) ==
  /\ pc[p] = "act.relink"
  /\ link' = from[p].cur /\ Go(p, "act.copyin")
  /\ UNCHANGED <<dir, st, svc, Store, desk, ns, lock, from, clash>>

ActCopyIn(p) ==
  /\ pc[p] = "act.copyin"
  /\ live' = copy /\ copy' = None /\ Touch /\ ns' = None /\ Go(p, "act.back")
  /\ UNCHANGED <<dir, link, st, svc, desk, lock, from>>

\* Start the old version; answer health_failed_rolled_back, or
\* namespace_in_use when the desktop gateway took the namespace first.
\* pending is kept, so a retry need not upload again.
ActBack(p) ==
  /\ pc[p] = "act.back"
  /\ Run(link)
  /\ seen' = IF ~Starts(link) THEN [res |-> "inUse", good |-> TRUE]
             ELSE [res |-> "rolledBack",
                   good |-> /\ st.cur = from[p].cur /\ st.prev = from[p].prev
                            /\ link = from[p].cur /\ svc'.ver = from[p].cur
                            /\ live' = from[p].cur]
  /\ Done(p)
  /\ UNCHANGED <<dir, link, st, copy, desk, ns, clash>>

\* repair, in the rollback's order. It recognizes every point a rollback
\* or a reboot can leave. When the data directory needs work (a live
\* directory not at current's schema, or none), it stops the gateway and
\* takes the flock (or answers namespace_in_use); a live directory not at
\* current's schema is renamed aside and current is pointed back (one step
\* here: with no live directory nothing can start in between); a missing
\* live directory gets the copy renamed in; the flock is released; then
\* the service starts, or is reopened when drained. Its answer is ok only
\* when /health answers.
\* Point current back at the committed current.
Relink == link' = st.cur

RepairAside(p) ==
  /\ pc[p] = "repair.aside"
  /\ IF live = st.cur
     THEN Relink /\ Go(p, "repair.copyin") /\ UNCHANGED <<svc, live, ns, lock, clash>>
     ELSE IF svc.ver # None
     THEN svc' = Down /\ UNCHANGED <<link, live, ns, lock, pc, clash>>
     ELSE IF desk = "running"
     THEN Done(p) /\ UNCHANGED <<link, svc, live, ns, clash>>
     ELSE /\ Take(p) /\ UNCHANGED <<svc, lock>>
          /\ IF live # None THEN live' = None /\ Touch ELSE UNCHANGED <<live, clash>>
          /\ Relink /\ Go(p, "repair.copyin")
  /\ UNCHANGED <<dir, st, copy, desk, from>>

RepairCopyIn(p) ==
  /\ pc[p] = "repair.copyin"
  /\ IF live = None /\ copy = st.cur
     THEN live' = copy /\ copy' = None /\ Touch
     ELSE UNCHANGED <<live, copy, clash>>
  /\ ns' = None /\ Go(p, "repair.fix")
  /\ UNCHANGED <<dir, link, st, svc, desk, lock, from>>

RepairFix(p) ==
  /\ pc[p] = "repair.fix"
  /\ IF svc.ver # link THEN Run(link)
     ELSE svc' = [svc EXCEPT !.drained = FALSE] /\ UNCHANGED live
  /\ Done(p)
  /\ UNCHANGED <<dir, link, st, copy, desk, ns, clash>>

\* prune keeps current, previous, pending and whatever the link names, and
\* removes temp directories: holding the flock, no stage is live.
PruneDelete(p) ==
  /\ pc[p] = "prune.delete"
  /\ dir' = [v \in Versions |->
               IF v \in {st.cur, st.prev, st.pend, link} /\ dir[v] = "staged"
               THEN dir[v] ELSE "absent"]
  /\ Done(p)
  /\ UNCHANGED <<link, st, svc, Store, desk, ns, clash>>

\* loose: trees renamed into place (a staged version, the copy) whose
\* contents are not yet on disk. A reboot drops what is loose: the version
\* is partial again, the copy torn. Every tree is flushed before its rename
\* publishes it, so nothing is ever loose.
Loose(p) == loose

Step(p) ==
  \/ StageUnpack(p) \/ StageRename(p) \/ StageReserve(p)
  \/ ActCheck(p) \/ ActCopy(p) \/ ActSwap(p) \/ ActStart(p) \/ ActHealth(p)
  \/ ActAside(p) \/ ActRelink(p) \/ ActCopyIn(p) \/ ActBack(p)
  \/ RepairAside(p) \/ RepairCopyIn(p) \/ RepairFix(p) \/ PruneDelete(p)

\* status reads state.json, the link, the data directories, the service
\* and the newest receipt, and answers. It takes no flock and writes nothing.
Status ==
  /\ UNCHANGED host
  /\ statusChanged' = (host' # host)
  /\ UNCHANGED <<ns, lock, pc, arg, from, calls, crashes, bad, orphan, settled, seen,
                 clash, lateStart, loose>>

\* The desktop app is installed on the same namespace at any time, even
\* while a call runs (bounded to fit the state limit: not during a stage or
\* a prune, which touch neither the data nor the service). Its gateway tries to start at any time and starts
\* only when it gets the namespace flock: no gateway running and no call
\* holding it.
DeskInstall ==
  /\ desk = "none"
  /\ \A p \in Procs: pc[p] \notin {"stage.unpack", "stage.rename", "stage.reserve", "prune.delete"}
  /\ desk' = "stopped"
  /\ UNCHANGED <<dir, link, st, svc, Store>>
DeskStart ==
  /\ desk = "stopped" /\ svc.ver = None /\ ns = None
  /\ desk' = "running"
  /\ UNCHANGED <<dir, link, st, svc, Store>>

\* A reboot loses what was not on disk: a loose version is partial again and
\* a loose copy is torn. A killed call keeps the page cache.
Drop ==
  /\ dir' = [v \in Versions |-> IF v \in loose THEN "partial" ELSE dir[v]]
  /\ copy' = IF "copy" \in loose THEN "torn" ELSE copy
  /\ loose' = {}

\* A call is killed, or the machine reboots: the kernel drops the flocks.
\* After a reboot systemd starts both units and one gets the namespace.
Crash ==
  /\ crashes > 0 /\ crashes' = crashes - 1
  /\ pc' = [p \in Procs |-> "idle"] /\ lock' = [m \in Machines |-> None] /\ ns' = None
  /\ from' = [p \in Procs |-> NoSnap] /\ arg' = [p \in Procs |-> None]
  /\ \/ UNCHANGED <<svc, live, desk, dir, copy, loose>>
     \/ \* Reboot; this install's gateway gets the namespace.
        /\ desk' = IF desk = "none" THEN "none" ELSE "stopped"
        /\ svc' = IF live \in Versions THEN [ver |-> link, drained |-> FALSE] ELSE Down
        /\ live' = IF live \in Versions /\ Rank(link) > Rank(live) THEN link ELSE live
        /\ Drop
     \/ \* Reboot; the desktop gateway gets it.
        /\ desk # "none" /\ desk' = "running" /\ svc' = Down /\ UNCHANGED live
        /\ Drop
  /\ orphan' = svc'.drained /\ settled' = FALSE /\ seen' = NoSeen
  /\ statusChanged' = FALSE
  /\ UNCHANGED <<link, st, calls, bad, clash, lateStart>>

\* orphan: a drain left by a call that died, until something restarts or
\* reopens the gateway. settled: the last repair answered ok and nothing
\* changed the host since. seen: the receipt an activate wrote, with the
\* host as it was at that moment; it lasts one state. statusChanged: the last step was a status that
\* changed the host.
Next ==
  \/ \E p \in Procs, c \in Commands, v \in Targets:
       Start(p, c, v) /\ seen' = NoSeen /\ statusChanged' = FALSE
       /\ UNCHANGED <<crashes, bad, orphan, loose>>
  \/ \E p \in Procs:
       /\ Step(p)
       /\ pc[p] \notin {"act.health", "act.back"} => seen' = NoSeen
       /\ pc[p] = "act.health" /\ pc'[p] # "idle" => seen' = NoSeen
       /\ orphan' = (orphan /\ svc'.drained)
       /\ settled' = (pc[p] = "repair.fix" /\ Healthy(svc'.ver))
       /\ arg' = IF pc'[p] = "idle" THEN [arg EXCEPT ![p] = None] ELSE arg
       /\ statusChanged' = FALSE
       /\ loose' = Loose(p)
       /\ UNCHANGED <<calls, crashes, bad, lateStart>>
  \/ Status
  \/ (DeskInstall \/ DeskStart) /\ seen' = NoSeen /\ statusChanged' = FALSE
     /\ settled' = FALSE
     /\ UNCHANGED <<ns, lock, pc, arg, from, calls, crashes, bad, orphan,
                    clash, lateStart, loose>>
  \/ Crash

Spec == Init /\ [][Next]_vars

----------------------------------------------------------------------------
TypeOK ==
  /\ dir \in [Versions -> {"absent", "partial", "staged"}]
  /\ link \in Versions /\ live \in Data /\ copy \in Data
  /\ st.cur \in Versions /\ st.prev \in Versions \cup {None}
  /\ st.pend \in Versions \cup {None}
  /\ svc \in [ver : Versions \cup {None}, drained : BOOLEAN]
  /\ desk \in {"none", "stopped", "running"}
  /\ lock \in [Machines -> Procs \cup {None}] /\ pc \in [Procs -> Steps]
  /\ ns \in Procs \cup {None}
  /\ loose \subseteq Versions \cup {"copy"}

\* current, as both the symlink and state.json name it, is fully staged.
CurrentStaged == dir[link] = "staged" /\ dir[st.cur] = "staged"

\* prune never deletes previous, the reserved pending version, or a
\* version still being renamed into place.
PreviousKept == st.prev # None => dir[st.prev] = "staged"
PendingKept == st.pend # None => dir[st.pend] = "staged"
StagingKept == \A p \in Procs: pc[p] = "stage.rename" => dir[arg[p]] = "partial"

\* One call past its flock at a time, even from two machines sharing the
\* home, whose flocks do not see each other. On one machine the flock alone
\* gives this; across machines only the machine check does.
OneCall == Cardinality({p \in Procs: pc[p] # "idle"}) <= 1

\* Never two gateways writing one namespace.
OneWriter == ~(svc.ver # None /\ desk = "running")

\* Once the desktop app's unit is there, no new nessa service call starts
\* on the namespace (a call already running finishes under the flock).
DesktopManagedUntouched == ~lateStart

\* Nothing renames or copies in the data directory while a gateway can
\* write it: every such step holds the namespace flock.
DataStepsExclusive == ~clash

\* The running version always matches the data's schema. A stale activate
\* that got through would start an older version on newer data.
SchemaMatches == svc.ver # None => live = svc.ver

\* The committed current's data is never lost: it is live, or the copy a
\* rollback or repair will rename back in, and never replaced by a fresh
\* store.
DataKept == st.cur \in {live, copy} /\ live # "fresh"

\* A gateway is drained only while the activate that drained it holds the
\* flock, or after that call died and before something restarts it.
DrainOwned == svc.drained => (\E p \in Procs: pc[p] = "act.copy") \/ orphan

\* After repair answers ok, the committed current runs, open and healthy, on
\* its own data, and the link names it: old or new, never neither.
RepairSettles ==
  settled => /\ link = st.cur /\ svc.ver = st.cur /\ live = st.cur
             /\ ~svc.drained /\ Healthy(svc.ver)

\* status changes nothing.
StatusReadOnly == ~statusChanged

\* When activate answers activated, the target is current, linked, running,
\* open, healthy and on its own data at that moment.
ActivatedRuns == seen.res = "activated" => seen.good

\* A rollback restores exactly the state before the activation, data too.
RollbackExact == seen.res = "rolledBack" => seen.good
====
