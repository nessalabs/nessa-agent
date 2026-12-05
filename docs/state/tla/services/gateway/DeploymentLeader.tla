---- MODULE DeploymentLeader ---------------------------------------------------
\* One org deployment, one DeploymentLease, several gateway processes.
\* Plan rev 2: "What changed" 1 and 5, contracts 1-5 and 8, plus the lead's
\* round-2 decisions: (1) ONE fence per store per org, checked inside that
\* store's apply transaction (per-stream fences deferred); (2) external
\* effects cannot be fenced by a store: they are at-least-once, carry an
\* idempotency key, and the sender re-checks its epoch against the lease
\* store immediately before each effect.
\*
\* Owners (one per fact):
\*   lease      the lease store: holder and epoch. Its deadline is store-side;
\*              Expire may fire while the holder is paused. The core never
\*              reads a clock.
\*   fence[s]   store s, for itself, one per org. With OwnFence = FALSE the
\*              audit store keeps none and checks the record store's fence
\*              in a separate step ("check another table").
\*   log[s]     store s: what it committed, in order. Append only.
\*   mine, pc, raised, replayed, view, decided, wi, chk, sent, echk, esent
\*              each process, for itself: the epoch it believes it holds,
\*              its acquire progress, the revisions it replayed (its
\*              expected_revision), its one decision's write progress, and
\*              the effect it checked and is about to send.
\*   sbEpoch, running, done
\*              the sandbox runner: the controller epoch it adopted, the
\*              command it works on. It outlives leaders.
\*   fview      the follower's view of the registry store.
\*   Ghost effect logs, which the invariants read:
\*   rd         <<e, s, n>>: the leader of epoch e read store s at revision n.
\*   sbLog      what the sandbox did: <<"adopt", e>> / <<"act", e>>.
\*   xlog       what reached the outside world, plus acquire markers:
\*              <<"acq", e, -, ->> / <<"eff", intent, key, sender epoch>>.
\*
\* Every invariant reads log, rd, sbLog, xlog or fview. None reads a guard
\* variable of the action it checks.
\*
\* Processes are ReplicaIds: slot + incarnation ("a2" is slot a restarted).
\* Any process may step at any time, so a holder that decided writes, was
\* paused past its deadline and resumed is just a process whose steps
\* interleave with the next leader's acquire: a zombie.
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
  MaxEpoch,       \* bound on acquires
  Scenarios       \* the scenarios a page checks, each chosen at Init

None == "none"
AllProcs == {"a1", "a2", "b1"}
Slot == [p \in AllProcs |-> IF p = "b1" THEN "b" ELSE "a"]
Stores == {"reg", "rec", "aud"}   \* registry/metadata, records, audit
RecFirst == <<"rec", "reg", "aud">>   \* the intent reaches the records first
RegFirst == <<"reg", "rec", "aud">>
First == "a1"

\* Design choices. Each is a definition, not a constant, so a negative
\* control is one edit of this block (scripts/state-docs/probes).
WriteOrder == RecFirst         \* order a decision's write set reaches the stores
RaiseBeforeReplay == TRUE      \* raise every fence before reading any store
OwnFence == TRUE               \* the audit store keeps its own fence
FenceCheck == TRUE             \* stores check the fence, not only expected_revision
RetakeBumps == TRUE            \* a restarted incarnation retakes only by bumping
RollForward == TRUE            \* new leader completes torn decisions after replay
OneCommitPerWrite == TRUE      \* a store commits one decision's write in one transaction
SandboxEpochCheck == TRUE      \* runner acts only on commands of its adopted epoch
AdoptMonotone == TRUE          \* runner ignores an Adopt older than the one it has
StampCmdEpoch == TRUE          \* output is stamped with its command's epoch
AcceptChecksEpoch == TRUE      \* leader accepts output only stamped with its epoch
WakeThenRead == TRUE           \* a wake carries no data; the follower re-reads
IdemKey == TRUE                \* an effect's key is its intent id, not per sender
PreEffectCheck == TRUE         \* re-check "still yours at epoch N" before an effect
BoundedPause == TRUE           \* timing assumption: check-to-send < lease remaining

VARIABLES
  scenario,  \* the configuration this behaviour checks: chosen at Init, never changes
  lease, mine, pc, raised, replayed, view, decided, wi, chk, sent,
  fence, log, rd,
  adopts, cmds, done, running, outs, sbEpoch, sbLog,
  wake, dwakes, fview,
  echk, esent, xlog

\* Scenarios. Each page checks a set of them; a behaviour stays in the one
\* chosen at Init. "follower": two processes decide while a follower reads.
\* "retake": slot a restarts as a second incarnation. "sandbox": the
\* runner follows leader changes. "effects": decisions send external effects.
Procs == IF scenario = "retake" THEN {"a1", "a2", "b1"} ELSE {"a1", "b1"}
Parts == CASE scenario = "follower" -> {"decide", "follower"}
           [] scenario = "retake"   -> {"decide"}
           [] scenario = "sandbox"  -> {"sandbox"}
           [] scenario = "effects"  -> {"decide", "effects"}

proc  == <<mine, pc, raised, replayed, view, decided, wi, chk, sent>>
store == <<fence, log, rd>>
sbox  == <<adopts, cmds, done, running, outs, sbEpoch, sbLog>>
fol   == <<wake, dwakes, fview>>
eff   == <<echk, esent, xlog>>
vars  == <<scenario, lease, proc, store, sbox, fol, eff>>

Entry(e, w, d) == [e |-> e, w |-> w, d |-> d]
On(x) == x \in Parts

\* Epoch 1 is already established by "a1": acquired, fenced, replayed
\* (empty stores), adopted by the sandbox. Epoch 2 is what is checked.
Init ==
  /\ scenario \in Scenarios
  /\ lease = [holder |-> First, epoch |-> 1]
  /\ mine = [p \in Procs |-> IF p = First THEN 1 ELSE 0]
  /\ pc = [p \in Procs |-> IF p = First THEN "ready" ELSE "idle"]
  /\ raised = [p \in Procs |-> IF p = First THEN Stores ELSE {}]
  /\ replayed = [p \in Procs |-> IF p = First THEN Stores ELSE {}]
  /\ view = [p \in Procs |-> [s \in Stores |-> 0]]
  /\ decided = [p \in Procs |-> FALSE]
  /\ wi = [p \in Procs |-> 0]
  /\ chk = [p \in Procs |-> FALSE]
  /\ sent = [p \in Procs |-> FALSE]
  /\ fence = [s \in Stores |-> IF s = "aud" /\ ~OwnFence THEN 0 ELSE 1]
  /\ log = [s \in Stores |-> << >>]
  /\ rd = {<<1, s, 0>> : s \in Stores}
  /\ adopts = {1} /\ cmds = {} /\ done = {} /\ running = 0 /\ outs = {}
  /\ sbEpoch = 1 /\ sbLog = << <<"adopt", 1>> >>
  /\ wake = FALSE /\ dwakes = {} /\ fview = << >>
  /\ echk = [p \in Procs |-> None] /\ esent = [p \in Procs |-> {}]
  /\ xlog = << >>

\* A process learns it is deposed and drops its leader state. A check it
\* already passed for an effect is not undone: it may still send.
Drop(p) ==
  /\ mine' = [mine EXCEPT ![p] = 0]
  /\ pc' = [pc EXCEPT ![p] = "idle"]
  /\ raised' = [raised EXCEPT ![p] = {}]
  /\ replayed' = [replayed EXCEPT ![p] = {}]
  /\ wi' = [wi EXCEPT ![p] = 0]
  /\ chk' = [chk EXCEPT ![p] = FALSE]

NotifyReg(s) == wake' = (On("follower") /\ (wake \/ s = "reg"))

\* ---------------------------------------------------------------- lease
\* The store-side deadline passes; the holder is not told. Under the
\* timing assumption BoundedPause it cannot pass between the holder's
\* pre-effect check and that effect.
Expire ==
  /\ lease.holder # None
  /\ BoundedPause => echk[lease.holder] = None
  /\ lease' = [lease EXCEPT !.holder = None]
  /\ UNCHANGED <<proc, store, sbox, fol, eff>>

\* Acquire bumps the epoch. Control RetakeBumps = FALSE: a new incarnation
\* of the holder's slot takes the row at once, keeping the epoch.
Acquire(p) ==
  /\ mine[p] = 0
  /\ \/ /\ lease.holder = None /\ lease.epoch < MaxEpoch
        /\ lease' = [holder |-> p, epoch |-> lease.epoch + 1]
     \/ /\ ~RetakeBumps
        /\ lease.holder # None /\ lease.holder # p
        /\ Slot[lease.holder] = Slot[p]
        /\ lease' = [lease EXCEPT !.holder = p]
  /\ mine' = [mine EXCEPT ![p] = lease'.epoch]
  /\ pc' = [pc EXCEPT ![p] = "acquire"]
  /\ decided' = [decided EXCEPT ![p] = FALSE]
  /\ sent' = [sent EXCEPT ![p] = FALSE]
  /\ xlog' = Append(xlog, <<"acq", lease'.epoch, 0, 0>>)
  /\ UNCHANGED <<raised, replayed, view, wi, chk, store, sbox, fol, echk, esent>>

\* Leave "acquire" once every fence is raised and every store replayed.
AcquireDone(r1, r2) ==
  IF r1 = Stores /\ r2 = Stores
  THEN IF RollForward THEN "repair" ELSE "adopt"
  ELSE "acquire"

\* Raise one store's fence: one store at a time, not atomic across stores.
\* A store refuses a raise below its fence; the raiser is deposed.
Raise(p, s) ==
  /\ pc[p] = "acquire" /\ s \notin raised[p]
  /\ IF s = "aud" /\ ~OwnFence
     THEN \* no fence of its own: nothing to raise
          /\ raised' = [raised EXCEPT ![p] = @ \cup {s}]
          /\ pc' = [pc EXCEPT ![p] = AcquireDone(raised'[p], replayed[p])]
          /\ UNCHANGED <<fence, mine, replayed, wi, chk>>
     ELSE IF fence[s] <= mine[p]
     THEN /\ fence' = [fence EXCEPT ![s] = mine[p]]
          /\ raised' = [raised EXCEPT ![p] = @ \cup {s}]
          /\ pc' = [pc EXCEPT ![p] = AcquireDone(raised'[p], replayed[p])]
          /\ UNCHANGED <<mine, replayed, wi, chk>>
     ELSE /\ Drop(p) /\ UNCHANGED fence
  /\ UNCHANGED <<view, decided, sent, log, rd, lease, sbox, fol, eff>>

\* Replay: read store s, only after every fence is raised (contract 2),
\* unless the control lets a read come first.
Replay(p, s) ==
  /\ pc[p] = "acquire" /\ s \notin replayed[p]
  /\ RaiseBeforeReplay => raised[p] = Stores
  /\ view' = [view EXCEPT ![p][s] = Len(log[s])]
  /\ rd' = rd \cup {<<mine[p], s, Len(log[s])>>}
  /\ replayed' = [replayed EXCEPT ![p] = @ \cup {s}]
  /\ pc' = [pc EXCEPT ![p] = AcquireDone(raised[p], replayed'[p])]
  /\ UNCHANGED <<mine, raised, decided, wi, chk, sent, fence, log, lease, sbox, fol, eff>>

\* ---------------------------------------------------------------- apply
\* apply(scope = s, expected_revision = view[p][s], write_set = {x})
\*   -> Deposed (epoch below the store's fence) | Stale | Applied.
\* The fence check comes first, in the store's own transaction.
DecIds(s) == {log[s][i].d : i \in {j \in DOMAIN log[s] : log[s][j].d[1] = "dec"}}
Next1(k) == IF k = Len(WriteOrder) THEN 0 ELSE k + 1

\* One write of p's decision, to the store next in WriteOrder. A process
\* writes whatever the lease now says: it cannot know it was paused.
Write(p) ==
  /\ wi[p] > 0
  /\ LET s == WriteOrder[wi[p]]
         x == Entry(mine[p], p, <<"dec", mine[p]>>)
     IN
     IF s = "aud" /\ ~OwnFence
     THEN \* two steps: read the record store's fence, then commit
       IF ~chk[p]
       THEN IF FenceCheck /\ mine[p] < fence["rec"]
            THEN Drop(p) /\ UNCHANGED <<view, log, wake>>
            ELSE /\ chk' = [chk EXCEPT ![p] = TRUE]
                 /\ UNCHANGED <<mine, pc, raised, replayed, view, wi, log, wake>>
       ELSE IF view[p][s] # Len(log[s])
            THEN /\ view' = [view EXCEPT ![p][s] = Len(log[s])]
                 /\ chk' = [chk EXCEPT ![p] = FALSE]
                 /\ UNCHANGED <<mine, pc, raised, replayed, wi, log, wake>>
            ELSE /\ log' = [log EXCEPT ![s] = Append(@, x)]
                 /\ view' = [view EXCEPT ![p][s] = @ + 1]
                 /\ wi' = [wi EXCEPT ![p] = Next1(@)]
                 /\ chk' = [chk EXCEPT ![p] = FALSE]
                 /\ UNCHANGED <<mine, pc, raised, replayed, wake>>
     ELSE IF FenceCheck /\ mine[p] < fence[s]
     THEN Drop(p) /\ UNCHANGED <<view, log, wake>>
     ELSE IF view[p][s] # Len(log[s])
     THEN \* Stale: re-read and retry
          /\ view' = [view EXCEPT ![p][s] = Len(log[s])]
          /\ UNCHANGED <<mine, pc, raised, replayed, wi, chk, log, wake>>
     ELSE IF ~OneCommitPerWrite /\ s = "rec" /\ ~chk[p]
     THEN \* control: the first part of the write commits on its own
          /\ log' = [log EXCEPT ![s] = Append(@, Entry(mine[p], p, <<"part", mine[p]>>))]
          /\ view' = [view EXCEPT ![p][s] = @ + 1]
          /\ chk' = [chk EXCEPT ![p] = TRUE]
          /\ UNCHANGED <<mine, pc, raised, replayed, wi, wake>>
     ELSE /\ chk' = [chk EXCEPT ![p] = FALSE]
          /\ log' = [log EXCEPT ![s] = Append(@, x)]
          /\ view' = [view EXCEPT ![p][s] = @ + 1]
          /\ wi' = [wi EXCEPT ![p] = Next1(@)]
          /\ NotifyReg(s)
          /\ UNCHANGED <<mine, pc, raised, replayed>>
  /\ UNCHANGED <<decided, sent, fence, rd, lease, sbox, dwakes, fview, eff>>

\* Roll forward: after replay, copy a decision found in the record store
\* into a store that lacks it, under the new epoch, same decision id.
Repair(p) ==
  /\ pc[p] = "repair"
  /\ LET missing == {s \in Stores \ {"rec"} : DecIds("rec") \ DecIds(s) # {}}
     IN
     IF missing = {}
     THEN /\ pc' = [pc EXCEPT ![p] = "adopt"]
          /\ UNCHANGED <<log, view, wake>>
     ELSE \E s \in missing : \E d \in DecIds("rec") \ DecIds(s) :
            IF FenceCheck /\ mine[p] < fence[s]
            THEN UNCHANGED <<log, view, pc, wake>>   \* deposed: stuck, harmless
            ELSE IF view[p][s] # Len(log[s])
            THEN /\ view' = [view EXCEPT ![p][s] = Len(log[s])]
                 /\ UNCHANGED <<log, pc, wake>>
            ELSE /\ log' = [log EXCEPT ![s] = Append(@, Entry(mine[p], p, d))]
                 /\ view' = [view EXCEPT ![p][s] = @ + 1]
                 /\ NotifyReg(s)
                 /\ UNCHANGED pc
  /\ UNCHANGED <<mine, raised, replayed, decided, wi, chk, sent, fence, rd, lease, sbox, dwakes, fview, eff>>

\* Adopt the running sandbox: tell its runner the new controller epoch.
\* The message may be delayed, repeated or reordered (it stays in adopts).
Adopt(p) ==
  /\ pc[p] = "adopt"
  /\ adopts' = IF On("sandbox") THEN adopts \cup {mine[p]} ELSE adopts
  /\ pc' = [pc EXCEPT ![p] = "ready"]
  /\ UNCHANGED <<mine, raised, replayed, view, decided, wi, chk, sent, store,
                 cmds, done, running, outs, sbEpoch, sbLog, lease, fol, eff>>

\* A ready leader decides one write set over all stores. With the control
\* WakeThenRead = FALSE it also broadcasts the registry change as data.
Decide(p) ==
  /\ On("decide")
  /\ pc[p] = "ready" /\ ~decided[p]
  /\ decided' = [decided EXCEPT ![p] = TRUE]
  /\ wi' = [wi EXCEPT ![p] = 1]
  /\ dwakes' = IF WakeThenRead \/ ~On("follower") THEN dwakes
               ELSE dwakes \cup {<<view[p]["reg"] + 1, Entry(mine[p], p, <<"dec", mine[p]>>)>>}
  /\ UNCHANGED <<mine, pc, raised, replayed, view, chk, sent, store, lease, sbox, wake, fview, eff>>

\* ---------------------------------------------------------------- effects
\* An effect (webhook POST, GitHub edit, connector call) for a decision
\* committed in the record store (the outbox). The leader does not know
\* whether an earlier leader already sent it, so effects are at-least-once.
\* Step 1: re-check "still yours at epoch N" against the lease store.
EffCheck(p) ==
  /\ On("effects")
  /\ pc[p] = "ready" /\ wi[p] = 0 /\ echk[p] = None
  /\ \E d \in DecIds("rec") \ esent[p] :
       IF ~PreEffectCheck \/ (lease.holder = p /\ lease.epoch = mine[p])
       THEN /\ echk' = [echk EXCEPT ![p] = <<d, mine[p]>>]
            /\ UNCHANGED <<mine, pc, raised, replayed, wi, chk>>
       ELSE Drop(p) /\ UNCHANGED echk
  /\ UNCHANGED <<view, decided, sent, store, lease, sbox, fol, esent, xlog>>

\* Step 2: the effect reaches the outside world.
EffSend(p) ==
  /\ echk[p] # None
  /\ LET d == echk[p][1]
         e == echk[p][2]
     IN /\ xlog' = Append(xlog, <<"eff", d, IF IdemKey THEN d ELSE <<d, e>>, e>>)
        /\ esent' = [esent EXCEPT ![p] = @ \cup {d}]
  /\ echk' = [echk EXCEPT ![p] = None]
  /\ UNCHANGED <<lease, proc, store, sbox, fol>>

\* ---------------------------------------------------------------- sandbox
\* A ready leader sends the sandbox one command stamped with its epoch.
SendCmd(p) ==
  /\ On("sandbox")
  /\ pc[p] = "ready" /\ ~sent[p]
  /\ sent' = [sent EXCEPT ![p] = TRUE]
  /\ cmds' = cmds \cup {mine[p]}
  /\ UNCHANGED <<mine, pc, raised, replayed, view, decided, wi, chk, store, lease,
                 adopts, done, running, outs, sbEpoch, sbLog, fol, eff>>

\* The leader accepts a sandbox output and commits it to the record store.
AcceptOut(p) ==
  /\ On("sandbox")
  /\ pc[p] = "ready" /\ wi[p] = 0
  /\ \E o \in outs :
     /\ AcceptChecksEpoch => o.tag = mine[p]
     /\ IF FenceCheck /\ mine[p] < fence["rec"]
        THEN Drop(p) /\ UNCHANGED <<view, log, outs>>
        ELSE IF view[p]["rec"] # Len(log["rec"])
        THEN /\ view' = [view EXCEPT ![p]["rec"] = Len(log["rec"])]
             /\ UNCHANGED <<mine, pc, raised, replayed, wi, chk, log, outs>>
        ELSE /\ log' = [log EXCEPT !["rec"] = Append(@, Entry(mine[p], p, <<"out", o.cause>>))]
             /\ view' = [view EXCEPT ![p]["rec"] = @ + 1]
             /\ outs' = outs \ {o}
             /\ UNCHANGED <<mine, pc, raised, replayed, wi, chk>>
  /\ UNCHANGED <<decided, sent, fence, rd, lease, adopts, cmds, done, running, sbEpoch, sbLog, fol, eff>>

SbAdopt ==
  \E e \in adopts :
    /\ e # sbEpoch
    /\ AdoptMonotone => e > sbEpoch
    /\ sbEpoch' = e
    /\ sbLog' = Append(sbLog, <<"adopt", e>>)
    /\ UNCHANGED <<adopts, cmds, done, running, outs>>
    /\ UNCHANGED <<lease, proc, store, fol, eff>>

\* Commands arrive late or repeated; each is acted on at most once.
SbAct ==
  \E e \in cmds \ done :
    /\ running = 0
    /\ SandboxEpochCheck => e = sbEpoch
    /\ running' = e /\ done' = done \cup {e}
    /\ sbLog' = Append(sbLog, <<"act", e>>)
    /\ UNCHANGED <<adopts, cmds, outs, sbEpoch>>
    /\ UNCHANGED <<lease, proc, store, fol, eff>>

\* The work finishes, possibly after a new leader adopted the sandbox.
SbEmit ==
  /\ running # 0
  /\ outs' = outs \cup {[tag |-> IF StampCmdEpoch THEN running ELSE sbEpoch,
                         cause |-> running]}
  /\ running' = 0
  /\ UNCHANGED <<adopts, cmds, done, sbEpoch, sbLog>>
  /\ UNCHANGED <<lease, proc, store, fol, eff>>

\* ---------------------------------------------------------------- follower
\* ChangeNotify: a wake may be dropped or repeated; the follower re-reads,
\* and polls to recover a lost wake.
FolStep(x) == x /\ UNCHANGED <<lease, proc, store, sbox, eff>>
DropWake == FolStep(wake /\ wake' = FALSE /\ UNCHANGED <<dwakes, fview>>)
OnWake == FolStep(wake /\ fview' = log["reg"] /\ UNCHANGED <<wake, dwakes>>)
Poll == FolStep(On("follower") /\ fview # log["reg"] /\ fview' = log["reg"]
                /\ UNCHANGED <<wake, dwakes>>)
\* Control: the wake carries the change; the follower applies it in order.
OnDataWake == FolStep(\E m \in dwakes : m[1] = Len(fview) + 1
                      /\ fview' = Append(fview, m[2]) /\ UNCHANGED <<wake, dwakes>>)

NextStep ==
  \/ Expire
  \/ \E p \in Procs :
       \/ Acquire(p) \/ Write(p) \/ Repair(p) \/ Adopt(p) \/ Decide(p)
       \/ EffCheck(p) \/ EffSend(p) \/ SendCmd(p) \/ AcceptOut(p)
       \/ \E s \in Stores : Raise(p, s) \/ Replay(p, s)
  \/ SbAdopt \/ SbAct \/ SbEmit
  \/ DropWake \/ OnWake \/ Poll \/ OnDataWake

Next == NextStep /\ UNCHANGED scenario

Spec == Init /\ [][Next]_vars

\* Bounds the adopt log under the AdoptMonotone = FALSE control only.
SbBound == Len(sbLog) <= 4

\* ================================================================ invariants
\* 1. Per store, committed epochs never go down.
EpochMonotonePerStore ==
  \A s \in Stores : \A i, j \in DOMAIN log[s] : i < j => log[s][i].e <= log[s][j].e

\* 2. One process per epoch, across all stores.
OneWriterPerEpoch ==
  \A s, t \in Stores : \A i \in DOMAIN log[s], j \in DOMAIN log[t] :
    log[s][i].e = log[t][j].e => log[s][i].w = log[t][j].w

\* 3. Nothing from an older epoch lands in a store after a newer leader's
\*    replay read of that store.
NoCommitAfterReplay ==
  \A r \in rd : \A i \in DOMAIN log[r[2]] :
    i > r[3] => log[r[2]][i].e >= r[1]

\* 4. Once the holder has settled (acquired, repaired, adopted, no write in
\*    flight), every decision is in all stores or in none.
Settled ==
  \E p \in Procs : lease.holder = p /\ mine[p] = lease.epoch
                   /\ pc[p] = "ready" /\ wi[p] = 0
NoTornDecision == Settled => \A s, t \in Stores : DecIds(s) = DecIds(t)

\* 4b. A newer leader's replay never ends inside a write: what it reads
\*     of a store is whole decisions, so nothing is left half done that
\*     only the deposed writer could finish.
WholeWritesReplayed ==
  \A r \in rd : r[3] = 0 \/ log[r[2]][r[3]].d[1] # "part"

\* 5. After the sandbox adopted epoch e, it acts on no command below e.
SandboxOneController ==
  \A i, j \in DOMAIN sbLog :
    (i < j /\ sbLog[i][1] = "adopt" /\ sbLog[j][1] = "act") => sbLog[j][2] >= sbLog[i][2]

\* 6. An output committed under epoch e came from a command of epoch e.
OutputFromOwnEpoch ==
  \A i \in DOMAIN log["rec"] :
    log["rec"][i].d[1] = "out" => log["rec"][i].d[2] = log["rec"][i].e

\* 7. The follower shows only what the registry store committed.
FollowerShowsCommitted ==
  /\ Len(fview) <= Len(log["reg"])
  /\ \A i \in DOMAIN fview : fview[i] = log["reg"][i]

\* 8. Duplicate external effects of one intent always carry one key, so
\*    the receiver can drop the repeat.
EffectDuplicatesShareKey ==
  \A i, j \in DOMAIN xlog :
    (xlog[i][1] = "eff" /\ xlog[j][1] = "eff" /\ xlog[i][2] = xlog[j][2])
      => xlog[i][3] = xlog[j][3]

\* 9. No effect from epoch e reaches the outside after epoch e' > e was
\*    acquired. Holds only under the BoundedPause timing assumption.
NoEffectAfterSuccessor ==
  \A i, j \in DOMAIN xlog :
    (i < j /\ xlog[i][1] = "acq" /\ xlog[j][1] = "eff") => xlog[j][4] >= xlog[i][2]

\* Witness (expected to be VIOLATED where reachable): a zombie's effect
\* reaches the outside after the new leader's effect for the same intent.
NoZombieEffectAfterNew ==
  ~\E i, j \in DOMAIN xlog :
     /\ i < j /\ xlog[i][1] = "eff" /\ xlog[j][1] = "eff"
     /\ xlog[i][2] = xlog[j][2] /\ xlog[j][4] < xlog[i][4]

\* Witnesses (expected VIOLATED in the design configs): they show the hard
\* interleavings are reached, so the invariants above are not vacuous.
\* W1: a zombie decision reached the records, and the new leader rolled
\*     it forward into the registry under epoch 2.
NoRollForwardHappens ==
  ~\E i \in DOMAIN log["reg"] : log["reg"][i].d = <<"dec", 1>> /\ log["reg"][i].e = 2
\* W2: the epoch-1 leader decided and was later refused (Deposed).
NoZombieRefused == ~\E p \in Procs : decided[p] /\ mine[p] = 0 /\ wi[p] = 0 /\ p = First
\* W3: an output of an epoch-1 command is waiting after the sandbox adopted 2.
NoStaleOutputAfterAdopt == ~\E o \in outs : o.cause = 1 /\ sbEpoch = 2

\* Witness slot. It holds in the design. A witness probe replaces it with
\* a claim the model must be able to break, so a reachable state is shown
\* to be reached and the invariants above are not vacuous.
Witness == TRUE

\* Control scope. The design pages leave it TRUE. A negative control may
\* narrow it to the behaviour its counterexample needs, so that the rules
\* it does not break are still checked inside the 2,000-state cap.
ControlScope == TRUE
=============================================================================
