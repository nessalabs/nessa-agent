---- MODULE HostedRestore -------------------------------------------------------
\* Point-in-time restore of one org deployment, in place (P2-H, piece 3).
\* The provider restores the cell database to a point T into a scratch
\* database; adopt-restore copies only d_<D> and r_<D> back into the cell
\* database, over the live rows, in one transaction. The lease row and every
\* store fence of D live in d_<D>, so the copy rolls them back to T unless
\* adopt-restore raises them. u_<D> (usage, revocations, refusals) is not
\* copied: it keeps every row written after T. Every restore, a local
\* BackupRestore included, mints a new store incarnation.
\*
\* Owners (one per fact):
\*   oldEpoch     the lease row's epoch on the live deployment (after T).
\*   lease        the lease row of d_<D>: [inc, epoch]; adopt-restore writes
\*                it in the copy transaction.
\*   fence        every store fence of d_<D>/r_<D> (one value: they move together).
\*   nE           the restored leader's epoch (0 before it acquires).
\*   rGen, rInc   the sandbox: which generation exists and the lease-store
\*                incarnation it was created for (fixed at create).
\*   rAdopt       the runner: the epoch it adopted (only goes up).
\*   ledger       u_<D> usage rows (not copied by the restore).
\*   rows         u_<D> turn_revocations and budget_refusals rows.
\*   sessOld/New  the browser-session store before / after the copy.
\*   memOld/New   the registry membership before / after the copy.
\*   caughtUp     the restored leader's directory-feed catch-up.
\*   blob, refOld the blob store object and the live reference.
\*   destroyed    adopt-restore has destroyed D's instances (list_deployment,
\*                then destroy until each state is Gone).
\*   eInc, eEp    the egress proxy's cached term for D. It refreshes on its
\*                own (a ChangeNotify wake on the lease scope, or the TTL), so
\*                it may still hold the pre-restore term after the copy.
\* Ghost effect logs, which the invariants read:
\*   sbLog        what a runner did: <<generation, epoch, who, afterNew>>.
\*   stLog        what a fenced d_<D> store accepted: <<epoch, who, afterRestore>>.
\*   refused      a runner refused a command of the restored leader.
\*   egLog        what the egress proxy forwarded: <<who, afterRestore, cached incarnation>>.
\*   spent        ledger rows a provider really charged.
\*   admLog       each admission of the successor turn after the restore:
\*                [stale: a row written before the restore matched, hit: any row matched].
\*   sessAdmits   for each cookie admission after the restore: was it revoked?
\*   memAdmits    for each sign-in admission after the restore: was it removed?
\*   blobReads    for each read of a referenced blob after the restore: present?
\*   retired      sandbox instance keys the provider destroyed; it never
\*                creates one again.
\*   askLog       for each wake: was the key it asked for retired?
\*   kGen         the sandbox record's generation counter in d_<D>
\*                (rolled back to T by the copy).
EXTENDS Naturals, FiniteSets

CONSTANTS Scenarios

VARIABLES scenario, phase, oldEpoch, lease, fence, nE,
          rAdopt, rGen, rInc, sbLog, stLog, newActed, refused, egLog,
          ledger, spent, rows, admLog,
          sessOld, sessNew, revoked, sessAdmits,
          memOld, memNew, removed, caughtUp, memAdmits,
          blob, refOld, windowClosed, blobReads,
          kGen, retired, askLog,
          destroyed, eInc, eEp

vars == <<scenario, phase, oldEpoch, lease, fence, nE,
          rAdopt, rGen, rInc, sbLog, stLog, newActed, refused, egLog,
          ledger, spent, rows, admLog,
          sessOld, sessNew, revoked, sessAdmits,
          memOld, memNew, removed, caughtUp, memAdmits,
          blob, refOld, windowClosed, blobReads,
          kGen, retired, askLog,
          destroyed, eInc, eEp>>

\* Design rules. A negative control flips one to FALSE.
DestroyHolders == TRUE
RunnerChecksIncarnation == TRUE
IncarnationInToken == TRUE
LedgerOwnScope == TRUE
RevokeSessionsOnRestore == TRUE
AdmitAfterCatchUp == TRUE
GcGraceCoversWindow == TRUE
KeyHasIncarnation == TRUE
RestoredEpochAboveLive == TRUE  \* FALSE: the copy writes T's epoch + 1 ("the next epoch")
LedgerKeyHasIncarnation == TRUE \* FALSE: u_<D> rows keyed by ids the restore issues again
DestroyBeforeCopy == TRUE       \* FALSE: D's instances are destroyed after the copy transaction
ControlScope == TRUE

SnapEpoch == 1
egVars == <<destroyed, eInc, eEp>>
epochVars == <<oldEpoch, lease, fence, nE, rAdopt, rGen, rInc, sbLog, stLog, newActed, refused, egLog, rows, admLog, egVars>>
termVars == <<oldEpoch, lease, fence, nE>>
dataVars == <<ledger, spent, sessOld, sessNew, revoked, sessAdmits,
              memOld, memNew, removed, caughtUp, memAdmits,
              blob, refOld, windowClosed, blobReads>>
CurInc == lease.inc
EpochScopes == {"epoch", "ledger", "egress"}
keyVars == <<kGen, retired, askLog>>
SnapGen == 1
Key(i, g) == <<IF KeyHasIncarnation THEN i ELSE 1, g>>

Init ==
  /\ scenario \in Scenarios
  /\ phase = "live"
  /\ oldEpoch = 1 /\ lease = [inc |-> 1, epoch |-> 1] /\ fence = 1 /\ nE = 0
  /\ rAdopt = 0 /\ rGen = 1 /\ rInc = 1 /\ sbLog = {} /\ stLog = {} /\ newActed = FALSE
  /\ rows = {} /\ admLog = {}
  /\ refused = FALSE /\ egLog = {}
  /\ ledger = {"r1"} /\ spent = {"r1"}
  /\ sessOld = TRUE /\ sessNew = FALSE /\ revoked = FALSE /\ sessAdmits = {}
  /\ memOld = TRUE /\ memNew = FALSE /\ removed = FALSE /\ caughtUp = FALSE /\ memAdmits = {}
  /\ blob = TRUE /\ refOld = TRUE /\ windowClosed = FALSE /\ blobReads = {}
  /\ kGen = SnapGen /\ retired = {} /\ askLog = {}
  /\ destroyed = FALSE /\ eInc = 1 /\ eEp = 1

\* ---- epoch and ledger scenarios ------------------------------------------
\* T is taken at epoch 1. Leader changes on the live deployment after T, each
\* raising the fence.
OldAcquire ==
  /\ scenario \in EpochScopes /\ phase = "live" /\ oldEpoch < 3
  /\ oldEpoch' = oldEpoch + 1
  /\ lease' = [lease EXCEPT !.epoch = oldEpoch + 1] /\ fence' = oldEpoch + 1
  /\ UNCHANGED <<scenario, phase, nE, rAdopt, rGen, rInc, sbLog, stLog, newActed, refused, egLog, rows, admLog>>
  /\ UNCHANGED dataVars /\ UNCHANGED egVars

\* A pre-restore leader of epoch e (the live one, or a paused zombie after
\* the freeze) commands the sandbox generation it knows.
OldAct(e) ==
  /\ scenario = "epoch" /\ e \in 1..oldEpoch /\ rGen = 1 /\ e >= rAdopt
  /\ (RunnerChecksIncarnation => rInc = 1)
  /\ (phase = "live" => e = oldEpoch)
  /\ rAdopt' = e
  /\ sbLog' = sbLog \cup {<<rGen, e, "old", newActed>>}
  /\ UNCHANGED <<scenario, phase, stLog, rows, admLog>> /\ UNCHANGED termVars
  /\ UNCHANGED <<rGen, rInc, newActed, refused, egLog>>
  /\ UNCHANGED dataVars /\ UNCHANGED egVars

\* A paused pre-restore leader of epoch e (a zombie, after the freeze)
\* writes a d_<D> store. Store fences compare epochs only; they do not read
\* the incarnation. (Live writes before the freeze are left out: nothing
\* reads them.)
OldWrite(e) ==
  /\ scenario = "epoch" /\ e \in 1..oldEpoch /\ e >= fence
  /\ phase # "live"
  /\ stLog' = stLog \cup {<<e, "old", phase = "restored">>}
  /\ UNCHANGED <<scenario, phase, rAdopt, rGen, rInc, sbLog, newActed, refused, egLog, rows, admLog>>
  /\ UNCHANGED termVars /\ UNCHANGED dataVars /\ UNCHANGED egVars

\* A model request with a per-turn token minted at term (tinc, te). A
\* pre-restore request comes from a process in the old sandbox, so it exists
\* only while that sandbox does. The egress proxy checks the token against
\* its cached term, not the live lease row.
Forward(who, tinc, te) ==
  /\ scenario = "egress" /\ te > 0
  /\ (who = "old" => te <= oldEpoch /\ tinc = 1 /\ rInc = 1)
  /\ (who = "new" => te = nE /\ tinc = 2)
  /\ (IncarnationInToken => tinc = eInc)
  /\ te >= eEp
  /\ egLog' = egLog \cup {<<who, phase = "restored", eInc>>}
  /\ UNCHANGED <<scenario, phase>> /\ UNCHANGED dataVars /\ UNCHANGED termVars
  /\ UNCHANGED <<rAdopt, rGen, rInc, sbLog, stLog, newActed, refused, rows, admLog>>
  /\ UNCHANGED egVars

\* The egress proxy reads D's lease row into its cache.
EgressRefresh ==
  /\ scenario = "egress" /\ <<eInc, eEp>> # <<lease.inc, lease.epoch>>
  /\ eInc' = lease.inc /\ eEp' = lease.epoch
  /\ UNCHANGED <<scenario, phase, destroyed>> /\ UNCHANGED dataVars /\ UNCHANGED termVars
  /\ UNCHANGED <<rAdopt, rGen, rInc, sbLog, stLog, newActed, refused, egLog, rows, admLog>>

\* The freeze stops D's replicas and D's egress work. A paused process may
\* survive it: the zombie actions above.
Freeze ==
  /\ phase = "live" /\ phase' = "frozen"
  /\ UNCHANGED <<scenario>> /\ UNCHANGED epochVars /\ UNCHANGED dataVars

\* adopt-restore destroys every instance of D: list_deployment, then destroy
\* until each state is Gone. The next wake creates a new generation for the
\* restored incarnation.
Destroy ==
  /\ scenario \in EpochScopes /\ ~destroyed
  /\ phase = IF DestroyBeforeCopy THEN "frozen" ELSE "restored"
  /\ destroyed' = TRUE
  /\ IF DestroyHolders
       THEN rGen' = 2 /\ rInc' = 2 /\ rAdopt' = 0
       ELSE UNCHANGED <<rGen, rInc, rAdopt>>
  /\ UNCHANGED <<scenario, phase, eInc, eEp>> /\ UNCHANGED termVars /\ UNCHANGED dataVars
  /\ UNCHANGED <<sbLog, stLog, newActed, refused, egLog, rows, admLog>>

\* adopt-restore: take the live lease as slot "restore" (grant epoch
\* oldEpoch + 1, fence raised), then in one transaction copy d_<D>/r_<D>
\* from the scratch database, write the lease row (a new incarnation, the
\* restored epoch) and raise every copied fence to the restored epoch.
RestoreEpoch ==
  /\ scenario \in EpochScopes /\ phase = "frozen"
  /\ DestroyBeforeCopy => destroyed
  /\ LET restored == IF RestoredEpochAboveLive THEN oldEpoch + 1 ELSE SnapEpoch + 1 IN
       /\ lease' = [inc |-> 2, epoch |-> restored]
       /\ fence' = restored
  /\ phase' = "restored"
  /\ UNCHANGED <<scenario, oldEpoch, nE, rGen, rInc, rAdopt, sbLog, stLog, newActed, refused, egLog, rows, admLog>>
  /\ UNCHANGED dataVars /\ UNCHANGED egVars

\* The first replica on the restored deployment acquires: an ordinary bump.
NewAcquire ==
  /\ scenario \in EpochScopes /\ phase = "restored" /\ nE = 0 /\ destroyed
  /\ nE' = lease.epoch + 1
  /\ lease' = [lease EXCEPT !.epoch = lease.epoch + 1] /\ fence' = lease.epoch + 1
  /\ UNCHANGED <<scenario, phase, oldEpoch, rAdopt, rGen, rInc, sbLog, stLog, newActed, refused, egLog, rows, admLog>>
  /\ UNCHANGED dataVars /\ UNCHANGED egVars

NewAct ==
  /\ scenario = "epoch" /\ phase = "restored" /\ nE > 0 /\ ~refused
  /\ IF nE >= rAdopt /\ (RunnerChecksIncarnation => rInc = 2)
       THEN /\ rAdopt' = nE /\ newActed' = TRUE
            /\ sbLog' = sbLog \cup {<<rGen, nE, "new", TRUE>>}
            /\ UNCHANGED refused
       ELSE /\ refused' = TRUE
            /\ UNCHANGED <<rAdopt, newActed, sbLog>>
  /\ UNCHANGED <<scenario, phase, rGen, rInc, egLog, stLog, rows, admLog>> /\ UNCHANGED termVars
  /\ UNCHANGED dataVars /\ UNCHANGED egVars

NewWrite ==
  /\ scenario = "epoch" /\ phase = "restored" /\ nE > 0 /\ nE >= fence
  /\ stLog' = stLog \cup {<<nE, "new", TRUE>>}
  /\ UNCHANGED <<scenario, phase, rAdopt, rGen, rInc, sbLog, newActed, refused, egLog, rows, admLog>>
  /\ UNCHANGED termVars /\ UNCHANGED dataVars /\ UNCHANGED egVars

\* Turn "x" was running at T. After T its successor "x2" (an id derived from
\* "x") is revoked or refused by budget, which writes a u_<D> row keyed by
\* the term it ran under. After the restore the restored leader resumes "x"
\* and gets "x2" again. A turn_revocations key carries the run epoch; a
\* budget_refusals key does not.
RowKey(k, i, e) ==
  <<k, IF LedgerKeyHasIncarnation THEN i ELSE 0, "x2", IF k = "revocation" THEN e ELSE 0>>
Kinds == {"revocation", "refusal"}

WriteRow(k) ==
  /\ scenario = "ledger" /\ phase \in {"live", "restored"}
  /\ phase = "restored" => nE > 0
  /\ rows' = rows \cup {[key |-> RowKey(k, CurInc, lease.epoch), pre |-> phase = "live"]}
  /\ UNCHANGED <<scenario, phase, rAdopt, rGen, rInc, sbLog, stLog, newActed, refused, egLog, admLog>>
  /\ UNCHANGED termVars /\ UNCHANGED dataVars /\ UNCHANGED egVars

\* The restored leader admits "x2": it reads both tables under its own term.
AdmitSuccessor ==
  /\ scenario = "ledger" /\ phase = "restored" /\ nE > 0
  /\ LET hits == {r \in rows : r.key \in {RowKey(k, CurInc, nE) : k \in Kinds}} IN
       admLog' = admLog \cup {[stale |-> \E r \in hits : r.pre, hit |-> hits # {}]}
  /\ UNCHANGED <<scenario, phase, rAdopt, rGen, rInc, sbLog, stLog, newActed, refused, egLog, rows>>
  /\ UNCHANGED termVars /\ UNCHANGED dataVars /\ UNCHANGED egVars

\* ---- data scenario --------------------------------------------------------
\* A provider charges a request; usage may arrive after the cutover.
Spend(r) ==
  /\ scenario = "data" /\ r \notin spent
  /\ (r = "r2" => phase = "live")
  /\ (r = "r3" => phase = "restored")
  /\ spent' = spent \cup {r} /\ ledger' = ledger \cup {r}
  /\ UNCHANGED <<scenario, phase>> /\ UNCHANGED epochVars
  /\ UNCHANGED <<sessOld, sessNew, revoked, sessAdmits, memOld, memNew, removed,
                 caughtUp, memAdmits, blob, refOld, windowClosed, blobReads>>

SignOut ==
  /\ scenario = "data" /\ phase = "live" /\ sessOld
  /\ sessOld' = FALSE /\ revoked' = TRUE
  /\ UNCHANGED <<scenario, phase>> /\ UNCHANGED epochVars
  /\ UNCHANGED <<ledger, spent, sessNew, sessAdmits, memOld, memNew, removed,
                 caughtUp, memAdmits, blob, refOld, windowClosed, blobReads>>

Remove ==
  /\ scenario = "data" /\ phase = "live" /\ memOld
  /\ memOld' = FALSE /\ removed' = TRUE
  /\ UNCHANGED <<scenario, phase>> /\ UNCHANGED epochVars
  /\ UNCHANGED <<ledger, spent, sessOld, sessNew, revoked, sessAdmits, memNew,
                 caughtUp, memAdmits, blob, refOld, windowClosed, blobReads>>

Unref ==
  /\ scenario = "data" /\ phase = "live" /\ refOld
  /\ refOld' = FALSE
  /\ UNCHANGED <<scenario, phase>> /\ UNCHANGED epochVars
  /\ UNCHANGED <<ledger, spent, sessOld, sessNew, revoked, sessAdmits, memOld, memNew,
                 removed, caughtUp, memAdmits, blob, windowClosed, blobReads>>

\* The PITR window passes T: a restore to T is no longer possible.
CloseWindow ==
  /\ scenario = "data" /\ phase = "live" /\ ~windowClosed
  /\ windowClosed' = TRUE
  /\ UNCHANGED <<scenario, phase>> /\ UNCHANGED epochVars
  /\ UNCHANGED <<ledger, spent, sessOld, sessNew, revoked, sessAdmits, memOld, memNew,
                 removed, caughtUp, memAdmits, blob, refOld, blobReads>>

Gc ==
  /\ scenario = "data" /\ ~refOld /\ blob
  /\ (GcGraceCoversWindow => windowClosed)
  /\ blob' = FALSE
  /\ UNCHANGED <<scenario, phase>> /\ UNCHANGED epochVars
  /\ UNCHANGED <<ledger, spent, sessOld, sessNew, revoked, sessAdmits, memOld, memNew,
                 removed, caughtUp, memAdmits, refOld, windowClosed, blobReads>>

RestoreData ==
  /\ scenario = "data" /\ phase = "frozen" /\ ~windowClosed
  /\ phase' = "restored"
  /\ ledger' = IF LedgerOwnScope THEN ledger ELSE {"r1"}
  /\ sessNew' = IF RevokeSessionsOnRestore THEN FALSE ELSE TRUE
  /\ memNew' = TRUE /\ caughtUp' = FALSE
  /\ UNCHANGED <<scenario>> /\ UNCHANGED epochVars
  /\ UNCHANGED <<spent, sessOld, revoked, sessAdmits, memOld, removed, memAdmits,
                 blob, refOld, windowClosed, blobReads>>

CatchUp ==
  /\ scenario = "data" /\ phase = "restored" /\ ~caughtUp
  /\ caughtUp' = TRUE /\ memNew' = ~removed
  /\ UNCHANGED <<scenario, phase>> /\ UNCHANGED epochVars
  /\ UNCHANGED <<ledger, spent, sessOld, sessNew, revoked, sessAdmits, memOld,
                 removed, memAdmits, blob, refOld, windowClosed, blobReads>>

AdmitSession ==
  /\ scenario = "data" /\ phase = "restored" /\ sessNew
  /\ sessAdmits' = sessAdmits \cup {revoked}
  /\ UNCHANGED <<scenario, phase>> /\ UNCHANGED epochVars
  /\ UNCHANGED <<ledger, spent, sessOld, sessNew, revoked, memOld, memNew, removed,
                 caughtUp, memAdmits, blob, refOld, windowClosed, blobReads>>

AdmitMember ==
  /\ scenario = "data" /\ phase = "restored" /\ memNew
  /\ (AdmitAfterCatchUp => caughtUp)
  /\ memAdmits' = memAdmits \cup {removed}
  /\ UNCHANGED <<scenario, phase>> /\ UNCHANGED epochVars
  /\ UNCHANGED <<ledger, spent, sessOld, sessNew, revoked, sessAdmits, memOld, memNew,
                 removed, caughtUp, blob, refOld, windowClosed, blobReads>>

\* The restored database references the blob as it did at T.
ReadBlob ==
  /\ scenario = "data" /\ phase = "restored"
  /\ blobReads' = blobReads \cup {blob}
  /\ UNCHANGED <<scenario, phase>> /\ UNCHANGED epochVars
  /\ UNCHANGED <<ledger, spent, sessOld, sessNew, revoked, sessAdmits, memOld, memNew,
                 removed, caughtUp, memAdmits, blob, refOld, windowClosed>>

\* ---- keys scenario --------------------------------------------------------
\* The sandbox record at T names generation 1. A wake writes the next
\* generation into the record of the database the cell names now and asks the
\* provider for that key. The restore destroys every instance (retiring its
\* key) and the record's counter is back at T's value.
Wake ==
  /\ scenario = "keys" /\ phase # "frozen" /\ kGen < 3
  /\ kGen' = kGen + 1
  /\ askLog' = askLog \cup {Key(CurInc, kGen + 1) \in retired}
  /\ UNCHANGED <<scenario, phase, retired>> /\ UNCHANGED epochVars /\ UNCHANGED dataVars

RestoreKeys ==
  /\ scenario = "keys" /\ phase = "frozen"
  /\ retired' = retired \cup {Key(1, g) : g \in 1..kGen}
  /\ kGen' = SnapGen
  /\ lease' = [lease EXCEPT !.inc = 2]
  /\ phase' = "restored"
  /\ UNCHANGED <<scenario, askLog, oldEpoch, fence, nE, rAdopt, rGen, rInc, sbLog, stLog, newActed, refused, egLog, rows, admLog>>
  /\ UNCHANGED dataVars /\ UNCHANGED egVars

Next ==
  \/ Wake \/ RestoreKeys
  \/ (/\ UNCHANGED keyVars
      /\ \/ OldAcquire \/ \E e \in 1..3 : OldAct(e) \/ OldWrite(e) \/ Freeze \/ Destroy \/ RestoreEpoch
         \/ EgressRefresh
         \/ NewAcquire \/ NewAct \/ NewWrite
         \/ \E k \in Kinds : WriteRow(k) \/ AdmitSuccessor
         \/ \E e \in 1..3 : Forward("old", 1, e)
         \/ Forward("new", 2, nE)
         \/ \E r \in {"r2", "r3"} : Spend(r)
         \/ SignOut \/ Remove \/ Unref \/ CloseWindow \/ Gc \/ RestoreData
         \/ CatchUp \/ AdmitSession \/ AdmitMember \/ ReadBlob)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ scenario \in Scenarios /\ phase \in {"live", "frozen", "restored"}
  /\ oldEpoch \in 1..3 /\ nE \in 0..5 /\ rAdopt \in 0..5 /\ rInc \in 1..2
  /\ lease.inc \in 1..2 /\ lease.epoch \in 1..5 /\ fence \in 1..5
  /\ rGen \in 1..2 /\ newActed \in BOOLEAN /\ refused \in BOOLEAN
  /\ spent \subseteq {"r1", "r2", "r3"} /\ ledger \subseteq {"r1", "r2", "r3"}
  /\ sessAdmits \subseteq BOOLEAN /\ memAdmits \subseteq BOOLEAN /\ blobReads \subseteq BOOLEAN
  /\ kGen \in 1..3 /\ askLog \subseteq BOOLEAN
  /\ destroyed \in BOOLEAN /\ eInc \in 1..2 /\ eEp \in 1..5

\* No two leaders ever command one sandbox, or write the stores, under one epoch.
OneControllerPerEpoch ==
  /\ \A x, y \in sbLog : (x[1] = y[1] /\ x[2] = y[2]) => x[3] = y[3]
  /\ \A x, y \in stLog : x[1] = y[1] => x[2] = y[2]
\* After the restore no pre-restore leader writes a store, and once the
\* restored leader commanded the sandbox no pre-restore leader does.
NoZombieAfterCutover ==
  /\ \A x \in sbLog : x[3] = "old" => ~x[4]
  /\ \A x \in stLog : x[2] = "old" => ~x[3]
\* No row written before the restore refuses the restored successor turn.
NoStaleRowApplies == \A a \in admLog : ~a.stale
\* After the cutover the egress proxy forwards no request of a pre-restore term.
NoZombieEgress ==
  \A x \in egLog : x[1] = "old" => ~x[2]
\* The restored leader is never locked out of its own sandbox.
RestoredLeaderServed == ~refused
\* Usage a provider charged is never lost by a restore.
LedgerKeepsSpend == spent \subseteq ledger
\* A browser session signed out before the restore is never admitted after it.
NoRevokedSession == TRUE \notin sessAdmits
\* A person the provider removed before the restore is never admitted after it.
NoRemovedMember == TRUE \notin memAdmits
\* Every blob the restored database references is still there.
BlobsResolve == FALSE \notin blobReads
\* No wake asks the provider for a key it destroyed: the chat can always wake.
NoRetiredKeyAsked == TRUE \notin askLog

\* Reachability: a zombie commanded the sandbox and the restored leader still took it over.
NoZombieThenNew == ~(newActed /\ \E x \in sbLog : x[3] = "old")
NoRefusalAfterRestore == \A a \in admLog : ~a.hit
NoNewForward == \A x \in egLog : x[1] # "new"
NoWakeAfterRestore == ~(scenario = "keys" /\ phase = "restored" /\ kGen > SnapGen)
Witness == TRUE
==============================================================================
