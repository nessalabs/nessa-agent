---- MODULE RemoteOperation ----
\* The client side of one `nessa host add <ssh-name>` or
\* `nessa host update <ssh-name>` run (plan D6, R5), from a laptop over the
\* person's own ssh. The host is an abstraction of HostInstall: each
\* `nessa service` call takes the host's flock and has one effect. What the
\* client can learn of the host:
\*   hcur   the committed current version (state.json);
\*   hrun   the version the service runs. It differs from hcur only after
\*          the machine rebooted during an activate; `repair` puts the
\*          committed one back;
\*   hpend  the target is staged and reserved;
\*   hgid   the gateway id, made when its data directory was made. The
\*          client pins it in its registry: the id it read on add, or the
\*          one already registered on update;
\*   hcreds the live desktop credentials minted for this client's key;
\*   hbusy  a call still running, holding the flock.
\* The SSH connection can drop during any remote call. The call does not
\* end with it (R5): it either never reached the host, or keeps running,
\* holding the flock, and finishes later with its effect; its answer is
\* lost. The run ends with ssh_failed and the command is run again from the
\* start. A probe that finds the flock held waits for it, up to a bound, and
\* then answers locked. Drops and wait timeouts together are faults.
\* Someone else can act on the host once: reinstall it (a new gateway
\* identity, its credentials gone), roll it back to v1 (another client), or
\* add it under another ssh name from this laptop.
\* The fetch and upload refusals that never touch the host
\* (unsupported_platform, digest_mismatch), shared_home, and the
\* desktop_gateway_present path are left out. On a desktop-managed host,
\* `host add` registers the desktop's gateway the same way and never edits
\* the desktop's config.
\* The laptop knows a host by its gateway id, not by the ssh name: two names
\* can reach one host. Every run of this laptop mints for the laptop's one
\* client key, so a mint revokes the credential any other registration of
\* the same gateway holds. Before a run of a name not yet added can mint,
\* it claims the pinned id: it takes the laptop's lock for that id, held
\* to the end of the run, and reads the laptop's registrations; one for the
\* same id under another name is alreadyAdded. Another name's whole add run
\* is one step here, taken only while this run does not hold the claim.
EXTENDS Naturals, FiniteSets
CONSTANTS MaxRuns, Faults, Others

None == "none"
Target == "v2"
Versions == {"v1", "v2"}
Gids == {"g1", "g2"}
Calls == {"stage", "activate", "repair", "mint"}
ExternalCalls == {"reinstall", "rebuild"}
CallPhases == {"Repairing", "Staging", "Activating", "Registering"}
Phases == {"Probing", "Claiming", "Waiting", "Repairing", "Fetching", "Uploading", "Staging",
           "Activating", "StatusChecking", "Registering", "ReadyChecking", "Done",
           "Refused", "RolledBack"}
Causes == {None, "ssh_failed", "locked", "busy", "health_mismatch", "wrong_gateway",
           "authRefused", "alreadyAdded"}
Cred(g, n) == [gid |-> g, n |-> n]
\* "Nothing" for the record-valued variables.
NoCred == Cred(None, 0)
NoConf == [build |-> None, ver |-> None, gid |-> None, cred |-> NoCred]
NoReg == [gid |-> None, cred |-> NoCred, ver |-> None, hver |-> None, hgid |-> None]
NoOReg == [gid |-> None, cred |-> NoCred]
Ended == {"Done", "Refused", "RolledBack"}

VARIABLES phase, cause, run, seenCommit, conf, cred, reg, firstGid, regs, pin,
          claimed, resume, hcur, hrun, hpend, hgid, hcreds, mints, hbusy, faults,
          others, leaked, oreg, hbuild, expected
client == <<phase, cause, run, seenCommit, conf, cred, reg, firstGid, regs, pin, claimed, resume>>
host == <<hcur, hrun, hpend, hgid, hcreds, mints, hbusy>>
laptop == <<oreg>>
vars == <<expected, hbuild, client, host, faults, others, leaked, laptop>>

Init ==
  /\ \/ \* A fresh install: nothing on the host, nothing registered.
        /\ hcur = None /\ hrun = None /\ hcreds = {}
        /\ reg = NoReg /\ firstGid = None
     \/ \* An update: v1 runs and the client holds its credential.
        /\ hcur = "v1" /\ hrun = "v1" /\ hcreds = {Cred("g1", 0)}
        /\ reg = [gid |-> "g1", cred |-> Cred("g1", 0), ver |-> "v1",
                  hver |-> "v1", hgid |-> "g1"]
        /\ firstGid = "g1"
  /\ expected = None /\ hbuild = "b1"
  /\ hpend = FALSE /\ hgid = "g1" /\ mints = 0 /\ hbusy = None
  /\ phase = "Probing" /\ cause = None /\ run = 1 /\ seenCommit = FALSE
  /\ conf = NoConf /\ cred = NoCred /\ regs = 0 /\ pin = None
  /\ claimed = None /\ resume = None
  /\ faults = Faults /\ others = Others /\ leaked = FALSE
  /\ oreg = NoOReg

Refuse(c) == phase' = "Refused" /\ cause' = c
Keep == UNCHANGED <<run, seenCommit, conf, cred, reg, firstGid, regs, pin, claimed, resume>>

----------------------------------------------------------------------------
\* The effects of each call on the host, as one step under the flock.
\* activate: commit, or nothing changed (busy, or health failed and rolled
\* back); a call that finishes unseen may also have been cut by a reboot
\* after it started the target, which then runs uncommitted.
Effect(c) ==
  CASE c = "stage" -> hpend' = TRUE /\ UNCHANGED <<hcur, hrun, hcreds, mints>>
    [] c = "activate" ->
         /\ \/ hcur' = Target /\ hrun' = Target /\ hpend' = FALSE
            \/ UNCHANGED <<hcur, hrun, hpend>>
            \/ hrun' = Target /\ UNCHANGED <<hcur, hpend>>
         /\ UNCHANGED <<hcreds, mints>>
    [] c = "repair" -> hrun' = hcur /\ UNCHANGED <<hcur, hpend, hcreds, mints>>
    [] c = "mint" ->
         /\ mints' = mints + 1 /\ hcreds' = {Cred(hgid, mints + 1)}
         /\ UNCHANGED <<hcur, hrun, hpend>>

\* The connection drops during call c. The call never reached the host, or
\* keeps running under the flock. A mint that names another gateway than
\* the one running is refused at the host and has no effect.
Drop(c) ==
  /\ faults > 0 /\ faults' = faults - 1
  /\ Refuse("ssh_failed") /\ Keep
  /\ hbusy' \in IF hbusy = None /\ (c = "mint" => hgid = pin) THEN {None, c} ELSE {hbusy}
  /\ UNCHANGED <<hcur, hrun, hpend, hgid, hcreds, mints>>

\* The connection drops during a step that is not a `nessa service` call
\* (status reads, the upload, the client's own health check).
ReadDrop ==
  /\ phase \in {"Probing", "Uploading", "StatusChecking", "ReadyChecking"}
  /\ faults > 0 /\ faults' = faults - 1
  /\ Refuse("ssh_failed") /\ Keep /\ UNCHANGED host

\* The holder commits its effect and releases the flock.
Finish ==
  /\ hbusy # None /\ hbusy' = None
  /\ CASE hbusy = "reinstall" ->
            hgid' = "g2" /\ hcreds' = {} /\ UNCHANGED <<hbuild, hcur, hrun, hpend, mints>>
       [] hbusy = "rebuild" ->
            hbuild' = "b2" /\ UNCHANGED <<hgid, hcur, hrun, hpend, hcreds, mints>>
       [] OTHER -> Effect(hbusy) /\ UNCHANGED <<hgid, hbuild>>
  /\ UNCHANGED faults /\ UNCHANGED client

----------------------------------------------------------------------------
\* `nessa service status` reads and changes nothing. The client pins the
\* gateway id status shows; on update it must be the registered one, or the
\* run refuses wrong_gateway before it changes the host. A call holding the flock means wait. A service not running the committed current means
\* repair first. A host already current at the target skips to the health
\* check: a re-run after a lost answer does not activate again. A name not
\* yet added claims the pinned id before it goes on.
Probe ==
  /\ phase = "Probing"
  /\ pin' = hgid
  /\ cred' = IF pin = hgid THEN cred ELSE NoCred
  /\ conf' = IF pin = hgid THEN conf ELSE NoConf
  /\ IF reg # NoReg /\ hgid # reg.gid
     THEN Refuse("wrong_gateway") /\ UNCHANGED <<seenCommit, resume>>
     ELSE LET after == CASE hbusy # None -> "Waiting"
                         [] hrun # hcur -> "Repairing"
                         [] hcur = Target -> "StatusChecking"
                         [] OTHER -> "Fetching"
          IN /\ seenCommit' = (seenCommit \/ after = "StatusChecking")
             /\ UNCHANGED cause
             /\ IF reg = NoReg /\ claimed # hgid
                THEN phase' = "Claiming" /\ resume' = after
                ELSE phase' = after /\ UNCHANGED resume
  /\ UNCHANGED <<run, reg, firstGid, regs, claimed, faults>> /\ UNCHANGED host

\* Take the laptop's lock for the pinned id and read its registrations.
Claim ==
  /\ phase = "Claiming"
  /\ IF oreg.gid = pin
     THEN Refuse("alreadyAdded") /\ UNCHANGED <<claimed, resume>>
     ELSE phase' = resume /\ claimed' = pin /\ UNCHANGED <<cause, resume>>
  /\ UNCHANGED <<run, seenCommit, conf, cred, reg, firstGid, regs, pin, faults>>
  /\ UNCHANGED host

\* Wait for the flock, then probe again.
Recheck ==
  /\ phase = "Waiting" /\ hbusy = None /\ phase' = "Probing"
  /\ UNCHANGED <<cause, faults>> /\ Keep /\ UNCHANGED host

\* The wait's bound runs out first: locked.
Timeout ==
  /\ phase = "Waiting" /\ faults > 0 /\ faults' = faults - 1
  /\ Refuse("locked") /\ Keep /\ UNCHANGED host

\* A call that finds the flock held answers locked and changes nothing;
\* the client waits as after a probe. The probe's own wait makes this rare.
LockedAnswer ==
  /\ phase \in CallPhases /\ hbusy # None /\ phase' = "Waiting"
  /\ UNCHANGED <<cause, faults>> /\ Keep /\ UNCHANGED host

\* `nessa service repair`, then probe again.
Repair ==
  /\ phase = "Repairing" /\ hbusy = None /\ Effect("repair") /\ phase' = "Probing"
  /\ UNCHANGED <<cause, faults, hgid, hbusy>> /\ Keep

\* Download and verify the bundle locally; upload into a private temp
\* directory on the host. Neither changes what is modeled.
Fetch ==
  /\ phase = "Fetching" /\ phase' = "Uploading"
  /\ UNCHANGED <<cause, faults>> /\ Keep /\ UNCHANGED host
Upload ==
  /\ phase = "Uploading" /\ phase' = "Staging"
  /\ UNCHANGED <<cause, faults>> /\ Keep /\ UNCHANGED host

\* `nessa service stage` is idempotent: a staged target is only reserved.
Stage ==
  /\ phase = "Staging" /\ hbusy = None /\ Effect("stage") /\ phase' = "Activating"
  /\ UNCHANGED <<cause, faults, hgid, hbusy>> /\ Keep

\* `nessa service activate` drains, backs up, swaps, restarts and waits for
\* its own gateway's health, then commits or rolls back (code and data).
\* Its answer: activated, busy, or health_failed_rolled_back.
Activate ==
  /\ phase = "Activating" /\ hbusy = None /\ hpend
  /\ \/ /\ hcur' = Target /\ hrun' = Target /\ hpend' = FALSE
        /\ phase' = "StatusChecking" /\ seenCommit' = TRUE /\ UNCHANGED cause
     \/ Refuse("busy") /\ UNCHANGED <<hcur, hrun, hpend, seenCommit>>
     \/ phase' = "RolledBack" /\ UNCHANGED <<cause, hcur, hrun, hpend, seenCommit>>
  /\ UNCHANGED <<run, conf, cred, reg, firstGid, regs, pin, claimed, resume>>
  /\ UNCHANGED <<hgid, hcreds, mints, hbusy, faults>>

\* Before any credential: `nessa service status` over ssh gives the
\* running version and the gateway id (R30). Another id than the pin is
\* wrong_gateway; another version is health_mismatch.
StatusCheck ==
  /\ phase = "StatusChecking"
  /\ expected' = hbuild
  /\ conf' = IF conf.build = hbuild THEN conf ELSE NoConf
  /\ CASE hgid # pin -> Refuse("wrong_gateway") /\ UNCHANGED resume
       [] hrun # Target -> Refuse("health_mismatch") /\ UNCHANGED resume
       [] reg = NoReg /\ claimed # pin ->
            phase' = "Claiming" /\ resume' = "Registering" /\ UNCHANGED cause
       [] OTHER -> phase' = "Registering" /\ UNCHANGED <<cause, resume>>
  /\ UNCHANGED <<run, seenCommit, cred, reg, firstGid, regs, pin, claimed, faults>>
  /\ UNCHANGED host

\* `nessa service credential --key <client> --gateway <pin>` only when the
\* client holds no credential for this host. The host checks the gateway
\* id under its flock and refuses wrong_gateway: the status check above
\* is older than this call, and a reinstall can fall in between. Minting
\* for a key revokes the key's earlier credential, so one lost to a drop
\* does not stay live. An update keeps the credential it already uses.
Mint ==
  /\ phase = "Registering" /\ cred = NoCred /\ reg = NoReg /\ hbusy = None
  /\ IF hgid = pin
     THEN /\ Effect("mint") /\ cred' = Cred(hgid, mints + 1) /\ phase' = "ReadyChecking"
          /\ UNCHANGED cause
     ELSE Refuse("wrong_gateway") /\ UNCHANGED <<cred, hcur, hrun, hpend, hcreds, mints>>
  /\ UNCHANGED <<run, seenCommit, conf, reg, firstGid, regs, pin, claimed, resume>>
  /\ UNCHANGED <<hgid, hbusy, faults>>

\* A run reuses its registered or minted credential when the build needs confirmation.
Keeps ==
  /\ phase = "Registering" /\ (reg # NoReg \/ cred # NoCred) /\ conf = NoConf /\ phase' = "ReadyChecking"
  /\ UNCHANGED <<cause, faults>> /\ Keep /\ UNCHANGED host

\* The CLI's own forward (R38: a temporary ssh master for the life of the
\* command) reaches the host gateway's unix socket (R34), in a 0700
\* directory only the gateway's user can bind. So the peer is always the
\* gateway that owns the namespace. A TCP port on the host's loopback is
\* shared by every user there: while the gateway is stopped (an update),
\* another user's process could hold it.
Peers == {"gateway"}

\* The client sends the credential first (authenticate), then reads the
\* ready reply: the gateway's id and version. The order means only who can
\* bind the target protects the credential; the id check comes after it
\* has gone. A credential the gateway does not hold is authRefused (a
\* reinstalled host); another id is wrong_gateway; another version is
\* health_mismatch (R37).
Ready ==
  /\ phase = "ReadyChecking"
  /\ \E peer \in Peers:
     LET c == IF cred # NoCred THEN cred ELSE reg.cred
     IN /\ leaked' = (leaked \/ peer # "gateway")
        /\ CASE peer # "gateway" -> Refuse("wrong_gateway") /\ UNCHANGED conf
             [] c \notin hcreds -> Refuse("authRefused") /\ UNCHANGED conf
             [] hgid # pin -> Refuse("wrong_gateway") /\ UNCHANGED conf
             [] hrun # Target -> Refuse("health_mismatch") /\ UNCHANGED conf
             [] hbuild # expected -> Refuse("health_mismatch") /\ UNCHANGED conf
             [] OTHER -> /\ conf' = [build |-> hbuild, ver |-> hrun, gid |-> hgid, cred |-> c]
                         /\ phase' = "Registering" /\ UNCHANGED cause
  /\ UNCHANGED <<run, seenCommit, cred, reg, firstGid, regs, pin, claimed, resume, faults>>
  /\ UNCHANGED host

\* Register through the laptop gateway's `remoteGateways.add` (R41), which keeps
\* the record and credential in its vault, under the pinned gateway id,
\* with the credential the ready reply accepted.
Register ==
  /\ phase = "Registering" /\ conf # NoConf /\ hbusy = None
  /\ reg' = [gid |-> pin, cred |-> conf.cred, ver |-> Target,
             hver |-> conf.ver, hgid |-> conf.gid]
  /\ regs' = regs + 1 /\ phase' = "Done" /\ UNCHANGED cause
  /\ firstGid' = IF firstGid = None THEN pin ELSE firstGid
  /\ UNCHANGED <<run, seenCommit, conf, cred, pin, claimed, resume, faults>> /\ UNCHANGED host

\* Run the command again after a drop or a wait that ran out, from the start.
Rerun ==
  /\ phase = "Refused" /\ cause \in {"ssh_failed", "locked"} /\ run < MaxRuns
  /\ run' = run + 1 /\ phase' = "Probing" /\ cause' = None
  /\ seenCommit' = FALSE /\ conf' = NoConf /\ cred' = NoCred /\ regs' = 0 /\ pin' = None
  /\ claimed' = None /\ resume' = None
  /\ UNCHANGED <<reg, firstGid, faults>> /\ UNCHANGED host

\* Someone else reinstalls the host (new identity, credentials gone) or
\* rebuilds it, or rolls it back to v1. A reinstall or rebuild holds the flock until Finish.
Other ==
  /\ others > 0 /\ others' = others - 1 /\ hbusy = None
  /\ \/ hgid = "g1" /\ hbusy' = "reinstall" /\ UNCHANGED <<hgid, hcreds, hcur, hrun>>
     \/ hbusy' = "rebuild" /\ UNCHANGED <<hgid, hcreds, hcur, hrun>>
     \/ hbusy' = None /\ hcur = Target /\ hcur' = "v1" /\ hrun' = "v1"
        /\ UNCHANGED <<hgid, hcreds>>
  /\ UNCHANGED <<hpend, mints, faults>> /\ UNCHANGED client

\* Another name for the same host is added by this laptop: its run claims
\* the id, finds no registration for it, mints for the laptop's key (which
\* revokes the key's earlier credential) and registers. Its claim waits
\* while this run holds the lock; a registration of the id refuses it.
OtherAlias ==
  /\ others > 0 /\ others' = others - 1 /\ hbusy = None /\ oreg = NoOReg
  /\ ~(claimed = hgid /\ phase \notin Ended)
  /\ reg.gid # hgid
  /\ mints' = mints + 1 /\ hcreds' = {Cred(hgid, mints + 1)}
  /\ oreg' = [gid |-> hgid, cred |-> Cred(hgid, mints + 1)]
  /\ UNCHANGED <<hcur, hrun, hpend, hgid, hbusy, faults, leaked>> /\ UNCHANGED client

Progress == Claim \/ Recheck \/ LockedAnswer \/ Repair \/ Fetch \/ Upload \/ Stage \/ Activate
            \/ Keeps \/ Register \/ Rerun
ClientStep == ((Progress \/ Mint \/ Probe) /\ UNCHANGED expected) \/ StatusCheck
Next ==
  \/ ClientStep /\ UNCHANGED <<hbuild, others, leaked, laptop>>
  \/ Finish /\ UNCHANGED <<expected, others, leaked, laptop>>
  \/ (Timeout \/ ReadDrop) /\ UNCHANGED <<expected, hbuild, others, leaked, laptop>>
  \/ Ready /\ UNCHANGED <<expected, hbuild, others, laptop>>
  \/ \E c \in Calls:
       /\ phase = CASE c = "repair" -> "Repairing" [] c = "stage" -> "Staging"
                    [] c = "activate" -> "Activating" [] c = "mint" -> "Registering"
       /\ c = "mint" => cred = NoCred /\ reg = NoReg
       /\ c = "activate" => hpend
       /\ Drop(c) /\ UNCHANGED <<expected, hbuild, others, leaked, laptop>>
  \/ Other /\ UNCHANGED <<expected, hbuild, leaked, laptop>>
  \/ OtherAlias /\ UNCHANGED <<expected, hbuild>>

\* The client keeps going and a running call finishes; drops, timeouts and
\* the other actor may never happen.
Spec == Init /\ [][Next]_vars
        /\ WF_vars(((ClientStep /\ UNCHANGED leaked) \/ (Ready /\ UNCHANGED expected)) /\ UNCHANGED <<hbuild, others, laptop>>)
        /\ WF_vars(Finish /\ UNCHANGED <<expected, others, leaked, laptop>>)

----------------------------------------------------------------------------
TypeOK ==
  /\ phase \in Phases /\ cause \in Causes /\ run \in 1..MaxRuns
  /\ hcur \in Versions \cup {None} /\ hrun \in Versions \cup {None}
  /\ hgid \in Gids /\ hpend \in BOOLEAN /\ seenCommit \in BOOLEAN
  /\ hbusy \in Calls \cup ExternalCalls \cup {None}
  /\ hbuild \in {"b1", "b2"} /\ expected \in {None, "b1", "b2"}
  /\ conf \in {NoConf} \cup [build : {"b1", "b2"}, ver : Versions, gid : Gids, cred : [gid : Gids, n : 0..MaxRuns + 1]]
  /\ pin \in Gids \cup {None} /\ claimed \in Gids \cup {None}
  /\ resume \in Phases \cup {None}
  /\ oreg \in {NoOReg} \cup [gid : Gids, cred : [gid : Gids, n : 0..MaxRuns + 1]]
  /\ hcreds \subseteq [gid : Gids, n : 0..MaxRuns + 1]

\* The probe waits for a dropped call from this client. Someone else may
\* acquire the flock after the probe and cause a locked answer.
CallsNeverCollide == phase \in CallPhases => hbusy \notin Calls

\* A registration names the target only after the gateway's own ready
\* reply answered with exactly the target.
RegisterAfterHealth == reg # NoReg /\ reg.ver = Target => reg.hver = Target

\* The pinned id is the gateway whose ready reply was confirmed, and that
\* gateway minted the registered credential.
CredentialOfIdentity == reg # NoReg => reg.cred.gid = reg.gid /\ reg.hgid = reg.gid

\* The client never holds a credential minted by a gateway other than the
\* one it pinned.
MintOnPinned == cred # NoCred => cred.gid = pin

\* The credential is only ever sent to the gateway that owns the namespace.
CredentialStaysHome == ~leaked

\* A host registered for one gateway is never silently re-registered for
\* another (a reinstalled host is refused).
IdentityKept == reg # NoReg => reg.gid = firstGid

\* A registered host is repaired, uploaded to, staged or activated only
\* after this run's probe saw the registered gateway on it.
ChangesOnlyRegistered ==
  reg # NoReg /\ phase \in {"Repairing", "Fetching", "Uploading", "Staging", "Activating"}
    => pin = reg.gid

\* A run registers at most once.
OncePerRun == regs <= 1

\* While the host keeps its identity, the credential the client holds is
\* live: an update never revokes it, and a re-run's mint replaces only a
\* credential the client never registered.
RegisteredCredentialLive == reg # NoReg /\ reg.gid = hgid => reg.cred \in hcreds

\* A dropped mint leaves no second live credential for the client's key.
OneLiveCredential == Cardinality(hcreds) <= 1

\* A run never revokes the credential the laptop holds for the same host
\* under another name.
OtherRegistrationLive == oreg # NoOReg /\ oreg.gid = hgid => oreg.cred \in hcreds

\* The laptop holds at most one registration for a gateway id.
OneRegistrationPerGateway == ~(reg # NoReg /\ oreg # NoOReg /\ reg.gid = oreg.gid)

\* Done means this run saw the target committed as current (activate's
\* answer, or status before skipping) and then the pinned gateway, holding
\* the credential, answered ready at the target.
\* It is a receipt as of that check, not a claim about the host now.
DoneAfterCommit == phase = "Done" => seenCommit /\ conf # NoConf /\ conf.ver = Target /\ conf.build = expected

\* Re-running converges: with fewer faults (drops and wait timeouts) than
\* runs, and every call finishing, the operation ends registered, rolled
\* back, or refused for a cause the host or the person owns.
Converges ==
  <>(\/ phase \in {"Done", "RolledBack"}
     \/ phase = "Refused"
        /\ cause \in {"busy", "health_mismatch", "wrong_gateway", "authRefused", "alreadyAdded"})
====
