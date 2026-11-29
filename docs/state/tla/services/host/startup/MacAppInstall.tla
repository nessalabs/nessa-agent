---- MODULE MacAppInstall ----
EXTENDS Naturals

CONSTANT MaxAttempts
VARIABLES gate, count, attempt, destination, overwritten

vars == <<gate, count, attempt, destination, overwritten>>
Origins == {"MainInstall", "NoOffer", "OtherWindow", "OtherStartup"}
Settled == {"Installed", "Existing", "Failed", "Uncertain"}
Idle(epoch) == [phase |-> "Idle", revision |-> 0, attempt |-> 0, epoch |-> epoch]
EmptyAttempt == [origin |-> "None", requested |-> 0, previousRev |-> 0,
                 previousPhase |-> "None", epoch |-> 0, step |-> "None",
                 intent |-> "None", copy |-> "None", cleanup |-> "None",
                 audit |-> "None"]
Current == attempt
Advance(phase) == [gate EXCEPT !.phase = phase, !.revision = @ + 1]
ReceiptResults == {"NotPublished", "RenamedUnacknowledged", "Acknowledged"}
Clean == {"NotNeeded", "Removed"}

Init ==
    /\ gate = Idle(0)
    /\ count = 0
    /\ attempt = EmptyAttempt
    /\ destination \in {"Vacant", "Foreign"}
    /\ overwritten = FALSE

Admit(origin, expected) ==
    /\ origin = "MainInstall"
    /\ gate.phase \in {"Idle", "Failed"}
    /\ expected = gate.revision
    /\ count < MaxAttempts
    /\ count' = count + 1
    /\ gate' = [Advance("Queued") EXCEPT !.attempt = count']
    /\ attempt' = [EmptyAttempt EXCEPT !.origin = origin, !.requested = expected,
                   !.previousRev = gate.revision, !.previousPhase = gate.phase,
                   !.epoch = gate.epoch, !.step = "Queued"]
    /\ UNCHANGED <<destination, overwritten>>

WorkerSteps == {"Queued", "BeforeCopy", "Preparing", "Staged",
                 "VerifyPublication", "Cleanup", "AfterCleanup", "AfterAudit"}
Copying == gate.phase \in WorkerSteps
At(step) == gate.phase = step
Progress(step, report) ==
    /\ gate' = [gate EXCEPT !.phase = step]
    /\ attempt' = [report EXCEPT !.step = step]
    /\ UNCHANGED count
KeepDestination == UNCHANGED <<destination, overwritten>>

Close ==
    /\ ~Copying
    /\ gate.phase # "Closing"
    /\ gate.phase # "Interrupted"
    /\ gate' = Advance("Closing")
    /\ attempt' = [EmptyAttempt EXCEPT !.step = Current.step, !.epoch = Current.epoch]
    /\ UNCHANGED <<count, destination, overwritten>>

LoseReservation ==
    /\ At("Queued")
    /\ gate' = Advance("Uncertain")
    /\ attempt' = [Current EXCEPT !.step = "Done"]
    /\ UNCHANGED count
    /\ KeepDestination

RecordIntent ==
    /\ At("Queued")
    /\ \E result \in ReceiptResults :
        Progress("BeforeCopy", [Current EXCEPT !.intent = result])
    /\ KeepDestination

FinishWithoutIntent ==
    /\ At("BeforeCopy")
    /\ Current.intent # "Acknowledged"
    /\ gate' = Advance("Failed")
    /\ attempt' = [Current EXCEPT !.step = "Done"]
    /\ UNCHANGED count
    /\ KeepDestination

StartCopy ==
    /\ At("BeforeCopy")
    /\ Current.intent = "Acknowledged"
    /\ Progress("Preparing", [Current EXCEPT !.copy = "Pending"])
    /\ KeepDestination

PrepareRefusal ==
    /\ At("Preparing")
    /\ \E cleanup \in {"NotNeeded", "Unknown"} :
        Progress("AfterCleanup", [Current EXCEPT !.copy = "Failed", !.cleanup = cleanup])
    /\ KeepDestination

PreflightOccupied ==
    /\ At("Preparing")
    /\ destination # "Vacant"
    /\ Progress("AfterCleanup", [Current EXCEPT !.copy = "Existing", !.cleanup = "NotNeeded"])
    /\ KeepDestination

StageCopy ==
    /\ At("Preparing")
    /\ destination = "Vacant"
    /\ Progress("Staged", [Current EXCEPT !.cleanup = "Pending"])
    /\ KeepDestination

OccupyDestination ==
    /\ destination = "Vacant"
    /\ destination' = "Foreign"
    /\ UNCHANGED <<gate, count, attempt, overwritten>>

PublishExclusively ==
    /\ At("Staged")
    /\ destination = "Vacant"
    /\ Progress("VerifyPublication", Current)
    /\ destination' = "Ours"
    /\ overwritten' = (overwritten \/ destination # "Vacant")

PublishAmbiguously ==
    /\ At("Staged")
    /\ destination = "Vacant"
    /\ Progress("Cleanup", [Current EXCEPT !.copy = "Uncertain"])
    /\ \E published \in BOOLEAN :
        /\ destination' = IF published THEN "Ours" ELSE destination
        /\ overwritten' = (overwritten \/ (published /\ destination # "Vacant"))

StagedCopyRefused ==
    /\ At("Staged")
    /\ \E result \in (IF destination # "Vacant" THEN {"Existing", "Failed"} ELSE {"Failed"}) :
        Progress("Cleanup", [Current EXCEPT !.copy = result])
    /\ KeepDestination

VerifyPublication ==
    /\ At("VerifyPublication")
    /\ \E result \in {"Published", "Uncertain"} :
        Progress("Cleanup", [Current EXCEPT !.copy = result])
    /\ KeepDestination

LoseCopyReport ==
    /\ gate.phase \in {"Preparing", "Staged", "VerifyPublication", "Cleanup"}
    /\ Progress("AfterCleanup", [Current EXCEPT !.copy = "Uncertain", !.cleanup = "Unknown"])
    /\ KeepDestination

CleanupStaging ==
    /\ At("Cleanup")
    /\ \E result \in {"Removed", "NotConfirmed"} :
        Progress("AfterCleanup", [Current EXCEPT !.cleanup = result])
    /\ KeepDestination

RecordOutcome ==
    /\ At("AfterCleanup")
    /\ \E result \in ReceiptResults :
        Progress("AfterAudit", [Current EXCEPT !.audit = result])
    /\ KeepDestination

Reported(report) ==
    IF report.audit # "Acknowledged" \/ report.cleanup \notin Clean THEN "Uncertain"
    ELSE IF report.copy = "Published" THEN "Installed"
    ELSE report.copy

SettleAfterAudit ==
    /\ At("AfterAudit")
    /\ gate' = Advance(Reported(Current))
    /\ attempt' = [Current EXCEPT !.step = "Done"]
    /\ UNCHANGED count
    /\ KeepDestination

OSInterrupt ==
    /\ Copying
    /\ gate' = [gate EXCEPT !.phase = "Interrupted"]
    /\ attempt' = [EmptyAttempt EXCEPT !.epoch = Current.epoch]
    /\ UNCHANGED <<count, destination, overwritten>>

Relaunch ==
    /\ gate.phase \in {"Interrupted", "Closing"}
    /\ gate.epoch = 0
    /\ gate' = Idle(gate.epoch + 1)
    /\ attempt' = EmptyAttempt
    /\ UNCHANGED <<count, destination, overwritten>>

Next ==
    \/ \E origin \in Origins, expected \in 0..(2 * MaxAttempts + 1) : Admit(origin, expected)
    \/ Close \/ LoseReservation \/ RecordIntent \/ FinishWithoutIntent \/ StartCopy
    \/ PrepareRefusal \/ PreflightOccupied \/ StageCopy \/ OccupyDestination
    \/ PublishExclusively \/ PublishAmbiguously \/ StagedCopyRefused \/ VerifyPublication
    \/ LoseCopyReport \/ CleanupStaging \/ RecordOutcome \/ SettleAfterAudit
    \/ OSInterrupt \/ Relaunch

Spec == Init /\ [][Next]_vars

AdmissionIsRevisionBound ==
    Current.origin # "None" =>
        /\ Current.origin = "MainInstall"
        /\ Current.requested = Current.previousRev
        /\ Current.previousPhase \in {"Idle", "Failed"}

CloseDoesNotAbandonWorker ==
    At("Closing") => gate.attempt = 0 \/ Current.step = "Done"

IntentPrecedesCopy ==
    Current.copy # "None" => Current.intent = "Acknowledged"

NoReplacement == ~overwritten

CleanupPrecedesOutcomeAudit ==
    Current.audit # "None" =>
        /\ Current.copy \notin {"None", "Pending"}
        /\ Current.cleanup \notin {"None", "Pending"}

OutcomeAuditPrecedesSettlement ==
    (Current.step = "Done" /\ Current.copy # "None") => Current.audit # "None"

SettlementDescribesEvidence ==
    gate.phase \in Settled =>
        /\ Current.step = "Done"
        /\ CASE gate.phase = "Installed" ->
                    /\ destination = "Ours"
                    /\ Current.copy = "Published" /\ Current.cleanup = "Removed"
                    /\ Current.audit = "Acknowledged"
             [] gate.phase = "Existing" ->
                    /\ Current.copy = "Existing" /\ Current.cleanup \in Clean
                    /\ Current.audit = "Acknowledged"
             [] gate.phase = "Failed" ->
                    \/ /\ Current.copy = "None"
                       /\ Current.intent \in ReceiptResults \ {"Acknowledged"}
                    \/ /\ Current.copy = "Failed" /\ Current.cleanup \in Clean
                       /\ Current.audit = "Acknowledged"
             [] OTHER ->
                    \/ /\ Current.copy = "None" /\ Current.intent = "None"
                    \/ /\ Current.copy # "None"
                       /\ (Current.copy = "Uncertain" \/ Current.cleanup \notin Clean
                           \/ Current.audit # "Acknowledged")

NoReplayAcrossProcesses ==
    gate.attempt # 0 => Current.epoch = gate.epoch
====
