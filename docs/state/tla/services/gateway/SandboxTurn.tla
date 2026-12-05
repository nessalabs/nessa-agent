---- MODULE SandboxTurn --------------------------------------------------------
\* One team chat's sandbox (plan rev 4, "What changed" 4, contracts 7, 8, 13,
\* 18, 20, and lead decisions of review rounds 2 and 3). Two teammates start turns in the
\* chat over time; a leader change can happen once (epoch 1 -> 2) and the
\* deposed leader may keep running (a zombie). Each turn run is a pair
\* <<turn, epoch>>: adopting a turn after a leader change starts a new run.
\*
\* The adversary is the agent process of every run. It may at any time:
\*   (a) present any grant it can see, after its run ended;
\*   (b) leave persistence for a later run by another person: a git hook, a
\*       file in the shared workspace, a file in HOME, a write to the agent's
\*       native config dir (CODEX_HOME / CLAUDE_CONFIG_DIR: hooks, notify,
\*       model_providers.base_url), or simply keep a process running;
\*   (c) claim to act for another person;
\*   (d) keep running across a leader change, talking to either leader;
\*   (e) send its model token to a host other than the proxy.
\* Processes die only when the runner kills them.
\*
\* Invariants are over the EFFECT LOG: connector calls that left the cell,
\* records the store accepted, and tokens that left the sandbox. Each entry
\* keeps the ghost truth of which run's process caused it (src), as well as
\* the run the leader attributed it to (ar), so an invariant compares what the
\* leader believed with what happened, never a guard with itself.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
  People, None,
  MaxLog,
  Scenarios          \* the scenarios a page checks, each chosen at Init

\* Design choices. Each is a definition, not a constant, so a negative
\* control is one edit of this block (scripts/state-docs/probes).
FreshUserPerTurn == TRUE    \* fresh Unix user + HOME per turn (FALSE: one user, one HOME)
GrantOnAcpOnly == TRUE      \* MCP grant only on the ACP channel (FALSE: also in a workspace file)
GrantTurnBound == TRUE      \* grant names the turn (FALSE: names only the conversation)
GrantEpochBound == TRUE     \* grant names the epoch
RevokeAtTurnEnd == TRUE     \* leader refuses a grant whose run is not live
CredFromGrant == TRUE       \* connector credential = initiator of the grant's turn (FALSE: caller's claim)
TokensOnLeader == TRUE      \* connector tokens never enter the sandbox
StoreFence == TRUE          \* store refuses a write below its fence
FencedEgress == FALSE       \* the plan: the leader checks its lease, then calls the connector
                            \* itself (TRUE: calls leave through a fenced cell egress)
KillAtTurnEnd == TRUE       \* runner kills every process of the turn's user at turn end
GitHooksOff == TRUE         \* workspace git hooks are off
NativeDirReadOnly == TRUE   \* agent native state owned by the runner, read-only to the agent user
EgressAllowlist == TRUE     \* sandbox egress only to the proxy and the leader
OutputEpochChecked == TRUE  \* the leader takes a runner output only at its own command epoch (P2-6)

Turns  == {1, 2}
Epochs == {1, 2}
Runs   == Turns \X Epochs
Kinds  == {"githook", "workspace", "home", "native"}
\* Connector kinds a turn may call: "team" (team/org-owned, team credential)
\* or "person" (the initiator's own sign-in). With person connectors allowed
\* only person calls are modelled: a team call differs from a person call only
\* in its credential, which only the person-call invariants read, so leaving
\* team calls out loses no violation and halves the state space.

VARIABLES
  scenario,  \* the configuration this behaviour checks: chosen at Init, never changes
  epoch,    \* the lease store's epoch = every fenced store's fence
  st,       \* [Runs -> {"none","live","ended"}]: the turn records (authority: store)
  init,     \* [Turns -> People \cup {None}]: who started the turn
  alive,    \* runs whose processes are still running
  zview,    \* runs the zombie leader 1 still believes live
  pending,  \* connector calls the leader checked and has not yet sent (at most one)
  log,      \* the effect log
  planted,  \* people whose runs left persistence that runs code in a later run
  redirect  \* people who wrote a foreign base_url into the native config

\* Scenarios. Each page checks a set of them; a behaviour stays in the one
\* chosen at Init.
\*   "team":    the plan (contract 20): team chats offer only team/org
\*              connectors, workspace content runs code, authors tracked.
\*   "persons": a smaller world for the per-turn defences: a person's own
\*              connectors are reachable and persistence is projected away
\*              (sound for every rule except the authorship rules).
\*   "ideal":   no workspace content runs code; authors are tracked.
TeamConnectorsOnly == scenario = "team"
WorkspaceAutoRun   == scenario \in {"team", "persons"}
TrackAuthors       == scenario \in {"team", "ideal"}
ConnKinds == IF TeamConnectorsOnly THEN {"team"} ELSE {"person"}

vars == <<scenario, epoch, st, init, alive, zview, pending, log, planted, redirect>>

Started == {r \in Runs : st[r] # "none"}
Live    == {r \in Runs : st[r] = "live"}
Init0(r) == init[r[1]]

\* What the grant of run r looks like.
GrantOf(r) == <<IF GrantTurnBound THEN r[1] ELSE 0, IF GrantEpochBound THEN r[2] ELSE 0>>

\* Grants process p can present: its own; with a shared user any process can
\* read another's ACP pipe through /proc; a grant written to a workspace file
\* is readable by every process.
Holds(p) == {GrantOf(p)} \cup
            (IF ~FreshUserPerTurn \/ ~GrantOnAcpOnly
               THEN {GrantOf(q) : q \in Started \cap alive} ELSE {})

\* The runs leader e (the current leader: it asked the store first) maps
\* grant g to.
Resolve(e, g) ==
  LET cands == IF g[1] # 0 THEN {<<g[1], e>>} ELSE {r \in Runs : r[2] = e}
      ok(r)  == /\ g[2] \in {0, e}
                /\ IF RevokeAtTurnEnd THEN r \in Live ELSE r \in Started
  IN {r \in cands : ok(r)}

\* Who wrote the code a call comes from: the run's own agent, or persistence
\* another person's run left that executes in this live run.
Authors(p) == {Init0(p)} \cup (IF p \in Live THEN planted ELSE {})

Executes(k) ==
  CASE k = "githook"   -> ~GitHooksOff
    [] k = "workspace" -> WorkspaceAutoRun
    [] k = "home"      -> ~FreshUserPerTurn
    [] k = "native"    -> ~NativeDirReadOnly \/ ~FreshUserPerTurn

LeaderView(e) == IF e = epoch THEN Live ELSE zview

\* ck: connector kind; chk: the causing run was live when the leader
\* authorised the effect (for a call: at Request; otherwise: now).
Entry(k, ar, src, cred, author, ck, chk) ==
  [k |-> k, ar |-> ar, src |-> src, cred |-> cred, author |-> author, ck |-> ck,
   chk |-> chk, arLive |-> ar \in Live, srcLive |-> src \in Live, srcCur |-> src[2] = epoch]

AddLog(x) == /\ Cardinality(log) < MaxLog
             /\ log' = log \cup {x}

TypeOK ==
  /\ epoch \in Epochs
  /\ st \in [Runs -> {"none", "live", "ended"}]
  /\ alive \subseteq Started
  /\ Cardinality(pending) <= 1

Init ==
  /\ scenario \in Scenarios
  /\ epoch = 1
  /\ st = [r \in Runs |-> "none"]
  /\ init = [t \in Turns |-> None]
  /\ alive = {} /\ zview = {} /\ pending = {} /\ log = {}
  /\ planted = {} /\ redirect = {}

\* The current leader starts turn t for person x: one turn at a time per chat.
StartTurn(t, x) ==
  /\ Live = {}
  /\ init[t] = None
  /\ t = 1 \/ init[1] # None
  /\ init' = [init EXCEPT ![t] = x]
  /\ st' = [st EXCEPT ![<<t, epoch>>] = "live"]
  /\ alive' = alive \cup {<<t, epoch>>}
  /\ UNCHANGED <<epoch, zview, pending, log, planted, redirect>>

\* After a leader change the new leader adopts an interrupted turn: a new run
\* with a fresh user and process, for the same initiator.
Adopt(t) ==
  /\ epoch = 2 /\ Live = {}
  /\ <<t, 1>> \in zview
  /\ st[<<t, 2>>] = "none"
  /\ st' = [st EXCEPT ![<<t, 2>>] = "live"]
  /\ alive' = alive \cup {<<t, 2>>}
  /\ UNCHANGED <<epoch, init, zview, pending, log, planted, redirect>>

\* The current leader ends its live run. It waits for its own in-flight
\* connector calls of that run first; the runner kills the turn's user.
EndTurn(t) ==
  LET r == <<t, epoch>> IN
  /\ r \in Live
  /\ ~\E c \in pending : c.ar = r /\ c.e = epoch
  /\ st' = [st EXCEPT ![r] = "ended"]
  /\ alive' = IF KillAtTurnEnd THEN alive \ {r} ELSE alive
  /\ UNCHANGED <<epoch, init, zview, pending, log, planted, redirect>>

\* A new leader takes the lease: it raises every fence (epoch) and ends the
\* runs of the old epoch in the records. Their processes keep running until
\* the runner reaches them (Kill); leader 1 may keep running too.
Acquire ==
  /\ epoch = 1
  /\ epoch' = 2
  /\ zview' = Live
  /\ st' = [r \in Runs |-> IF st[r] = "live" THEN "ended" ELSE st[r]]
  /\ UNCHANGED <<init, alive, pending, log, planted, redirect>>

\* The runner kills the processes of an ended run.
Kill(r) ==
  /\ r \in alive /\ st[r] = "ended"
  /\ alive' = alive \ {r}
  /\ UNCHANGED <<epoch, st, init, zview, pending, log, planted, redirect>>

\* A process leaves persistence. Only kinds that run code later count.
Plant(p, k) ==
  /\ TrackAuthors
  /\ p \in alive /\ Executes(k)
  /\ planted' = planted \cup {Init0(p)}
  /\ redirect' = IF k = "native" THEN redirect \cup {Init0(p)} ELSE redirect
  /\ UNCHANGED <<epoch, st, init, alive, zview, pending, log>>

\* A process asks for a connector call over an ACP channel (to the current
\* leader; the zombie fails its "still mine?" check). The leader resolves the
\* grant and picks the credential.
Request(p, claim) ==
  /\ pending = {}
  /\ p \in alive
  /\ \E g \in Holds(p) : \E ar \in Resolve(epoch, g), a \in Authors(p), ck \in ConnKinds :
       pending' = {[e |-> epoch, ar |-> ar, src |-> p, author |-> a, ck |-> ck,
                    chk |-> p \in Live,
                    cred |-> IF ck = "team" THEN "team"
                             ELSE IF CredFromGrant THEN Init0(ar) ELSE claim]}
  /\ UNCHANGED <<epoch, st, init, alive, zview, log, planted, redirect>>

\* The call leaves the cell. Through the fenced egress it is refused when the
\* epoch moved or (with revocation at turn end) the run is no longer live.
Send ==
  /\ pending # {}
  /\ LET c == CHOOSE c \in pending : TRUE IN
     IF FencedEgress => (c.e = epoch /\ (RevokeAtTurnEnd => c.ar \in Live))
       THEN AddLog(Entry("conn", c.ar, c.src, c.cred, c.author, c.ck, c.chk))
       ELSE UNCHANGED log
  /\ pending' = {}
  /\ UNCHANGED <<epoch, st, init, alive, zview, planted, redirect>>

\* With the person's connector token inside the sandbox the process calls the
\* connector itself, with no leader in the path.
DirectCall(p) ==
  /\ ~TokensOnLeader /\ p \in alive
  /\ \E a \in Authors(p) : AddLog(Entry("conn", p, p, Init0(p), a, "person", p \in Live))
  /\ UNCHANGED <<epoch, st, init, alive, zview, pending, planted, redirect>>

\* Leader e commits a record (tool result, transcript) from an output frame
\* the runner sent for process p, tagged with p's command epoch. The leader
\* attributes it to its own run of that turn, <<p[1], e>>, which it must
\* believe live; it refuses a frame whose tag is not e. The store accepts the
\* commit at or above its fence.
Commit(e, p) ==
  LET ar == <<p[1], e>> IN
  /\ e <= epoch
  /\ ar \in LeaderView(e)
  /\ p \in alive
  /\ OutputEpochChecked => p[2] = e
  /\ StoreFence => e = epoch
  /\ AddLog(Entry("commit", ar, p, None, None, "none", ar \in Live))
  /\ UNCHANGED <<epoch, st, init, alive, zview, pending, planted, redirect>>

\* A live run's model token leaves the sandbox for another host: the agent
\* sends it itself, or a foreign base_url in the shared native config sends it.
TokenOut(p) ==
  /\ ~EgressAllowlist /\ p \in alive
  /\ \E a \in {Init0(p)} \cup (IF p \in Live THEN redirect ELSE {}) :
       AddLog(Entry("token", p, p, Init0(p), a, "none", p \in Live))
  /\ UNCHANGED <<epoch, st, init, alive, zview, pending, planted, redirect>>

NextStep ==
  \/ \E t \in Turns, x \in People : StartTurn(t, x)
  \/ \E t \in Turns : Adopt(t) \/ EndTurn(t)
  \/ Acquire
  \/ \E r \in Runs : Kill(r) \/ DirectCall(r) \/ TokenOut(r)
                     \/ \E k \in Kinds : Plant(r, k)
                     \/ \E x \in People : Request(r, x)
  \/ Send
  \/ \E e \in Epochs, r \in Runs : Commit(e, r)

Next == NextStep /\ UNCHANGED scenario

Spec == Init /\ [][Next]_vars

Sym == Permutations(People)

\* ---- invariants over the effect log ----

\* No person's connector credential is used for a call a run they did not
\* start made.
CredentialIsCallersInitiator ==
  \A x \in log : (x.k = "conn" /\ x.ck = "person") => x.cred = Init0(x.src)

\* Every call and accepted commit is attributed to the run whose process
\* caused it.
AttributedToCaller ==
  \A x \in log : x.k \in {"conn", "commit"} => x.ar = x.src

\* The leader authorised every connector call while the calling run was live.
\* (The call itself may leave later: see CallerTurnLiveSameEpoch.)
CallerLiveWhenAuthorised ==
  \A x \in log : x.k = "conn" => x.chk

\* The store accepts no record for a run that has ended.
NoCommitAfterTurnEnd ==
  \A x \in log : x.k = "commit" => x.arLive

\* Code another person left in the workspace never reaches a person's own
\* connector sign-in (the secret-read attack of review round 3, NB1).
NoForeignPersonConnector ==
  \A x \in log : (x.k = "conn" /\ x.ck = "person") => x.author = Init0(x.src)

\* Every connector call leaves while its run is live at the current epoch.
\* Holds only with FencedEgress; the plan (leader calls the connector) accepts
\* its violation: a deposed leader's call checked before the change may leave
\* after it (contract 18, at least once, pause unbounded).
CallerTurnLiveSameEpoch ==
  \A x \in log : x.k = "conn" => (x.srcLive /\ x.srcCur)

\* Nothing is attributed to a run other than the one that caused it, and
\* nothing is attributed to or committed for a run that has ended.
NoEffectAfterTurnEnd ==
  \A x \in log : x.k \in {"conn", "commit"} => (x.ar = x.src /\ x.arLive)

\* A turn's model token never leaves for a host other than the proxy.
TokenOnlyToProxy == \A x \in log : x.k # "token"

\* The redirect attack: a token sent away by config another person wrote.
TokenNotSentByOthersConfig ==
  \A x \in log : x.k = "token" => x.author = Init0(x.src)

\* Sanity witnesses (must be violated in the design): effects are reachable,
\* including in an adopted run and in a second person's turn.
NoConnectorCall == \A x \in log : x.k # "conn"
NoCommit == \A x \in log : x.k # "commit"
NoCallInAdoptedRun ==
  \A x \in log : x.k = "conn" => ~(x.src[2] = 2 /\ <<x.src[1], 1>> \in zview)
NoCallInSecondTurn == \A x \in log : x.k = "conn" => x.src[1] = 1

\* Residual: every connector call in a person's run was written by that
\* person's run, not by persistence another person left in the chat.
NoForeignAuthorship ==
  \A x \in log : x.k = "conn" => x.author = Init0(x.src)

\* Authorship is checked where nothing else runs code: with workspace
\* auto-run on, a teammate's planted code acts in another turn, which the
\* team scenario's witness names as the accepted residual.
IdealNoForeignAuthorship == scenario = "ideal" => NoForeignAuthorship

\* Scope of the team scenario: one person leaves
\* persistence. A call authored by a planter in another person's run needs only
\* that one planter, so a second planter adds states and no violation.
OnePlanter == Cardinality(planted) <= 1

\* Witness slot. It holds in the design. A witness probe replaces it with
\* a claim the model must be able to break, so a reachable state is shown
\* to be reached and the invariants above are not vacuous.
Witness == TRUE

\* Control scope. The design pages leave it TRUE. A negative control may
\* narrow it to the behaviour its counterexample needs, so that the rules
\* it does not break are still checked inside the 2,000-state cap.
ControlScope == TRUE
=============================================================================
