---- MODULE MacAppInstallRenderer ----
EXTENDS Integers

VARIABLES host, ui, watermark
vars == <<host, ui, watermark>>
NoSnapshot == [phase |-> "None", revision |-> -1]
Inactive == [phase |-> "Inactive", revision |-> -1]
Pending == [phase |-> "Pending", revision |-> -1]
Installed(view) == view.phase = "Installed"
Fresh(current, next) == IF next.revision > current.revision THEN next ELSE current
MaxSeen(next) == IF next.revision > watermark THEN next.revision ELSE watermark

Init ==
    /\ host = [phase |-> "Idle", revision |-> 0]
    /\ ui = [snapshot |-> NoSnapshot, observation |-> "Checking", after |-> -1,
              poll |-> Pending, move |-> "None", reply |-> NoSnapshot,
              requestedAt |-> -1, rejoinedIdle |-> FALSE,
              installedFromMove |-> FALSE, lostAfterInstalled |-> FALSE]
    /\ watermark = -1

Status ==
    IF ui.observation # "Connected" THEN ui.observation
    ELSE IF ui.snapshot = NoSnapshot THEN "Checking"
    ELSE IF ui.requestedAt >= ui.snapshot.revision THEN "Copying"
    ELSE ui.snapshot.phase

CheckStatusOffered == Status = "Disconnected"
QuitEnabled == Status \notin {"Checking", "Copying", "Closing"}
DoneOffered == Status = "Installed"
CancelEnabled == QuitEnabled /\ ~DoneOffered
MoveEnabled == Status = "Idle"

SampleObservation ==
    /\ ui.poll = Pending
    /\ ui' = [ui EXCEPT !.poll = host]
    /\ UNCHANGED <<host, watermark>>

DeliverObservation ==
    /\ ui.poll # Pending /\ ui.poll # Inactive
    /\ LET next == ui.poll IN
        /\ ui' = [ui EXCEPT !.snapshot = Fresh(@, next),
                     !.observation = "Connected", !.after = next.revision,
                     !.poll = IF next.phase \in {"Installed", "Closing"} THEN Inactive ELSE Pending,
                     !.rejoinedIdle = @ \/ (ui.observation = "Checking" /\ ui.move = "Held"
                                            /\ next.phase = "Idle" /\ ui.requestedAt = next.revision)]
        /\ watermark' = MaxSeen(next)
    /\ UNCHANGED host

LoseObservation ==
    /\ ui.poll # Inactive
    /\ ui' = [ui EXCEPT !.observation = "Disconnected", !.poll = Inactive,
                 !.lostAfterInstalled = @ \/ (ui.observation = "Connected" /\ ui.installedFromMove
                                              /\ ui.after < ui.snapshot.revision)]
    /\ UNCHANGED <<host, watermark>>

CheckStatus ==
    /\ CheckStatusOffered
    /\ ui' = [ui EXCEPT !.observation = "Checking", !.after = -1, !.poll = Pending]
    /\ UNCHANGED <<host, watermark>>

RequestMove ==
    /\ MoveEnabled
    /\ ui.move = "None"
    /\ ui' = [ui EXCEPT !.move = "Held", !.requestedAt = ui.snapshot.revision,
                 !.rejoinedIdle = FALSE]
    /\ UNCHANGED <<host, watermark>>

AdmitMove ==
    /\ ui.move = "Held"
    /\ host.phase = "Idle" /\ ui.requestedAt = host.revision
    /\ host' = [phase |-> "Copying", revision |-> 1]
    /\ ui' = [ui EXCEPT !.move = "Admitted"]
    /\ UNCHANGED watermark

FinishInstall ==
    /\ host.phase = "Copying"
    /\ host' = [phase |-> "Installed", revision |-> 2]
    /\ UNCHANGED <<ui, watermark>>

SampleMoveReply ==
    /\ ui.move = "Admitted" \/ (ui.move = "Held" /\ host.phase = "Closing")
    /\ ui.reply = NoSnapshot
    /\ ui' = [ui EXCEPT !.reply = host]
    /\ UNCHANGED <<host, watermark>>

DeliverMoveReply ==
    /\ ui.reply # NoSnapshot
    /\ ui' = [ui EXCEPT !.snapshot = Fresh(@, ui.reply), !.requestedAt = -1,
                 !.move = "None", !.reply = NoSnapshot, !.rejoinedIdle = FALSE,
                 !.installedFromMove = @ \/ (Installed(ui.reply) /\ ui.reply.revision > ui.snapshot.revision)]
    /\ watermark' = MaxSeen(ui.reply)
    /\ UNCHANGED host

LoseMoveReply ==
    /\ ui.move # "None"
    /\ ui' = [ui EXCEPT !.move = "None", !.reply = NoSnapshot, !.requestedAt = -1,
                 !.observation = "Checking", !.after = -1, !.poll = Pending,
                 !.rejoinedIdle = FALSE]
    /\ UNCHANGED <<host, watermark>>

ControlledClose ==
    /\ host.phase \in {"Idle", "Installed"}
    /\ host' = [phase |-> "Closing", revision |-> host.revision + 1]
    /\ UNCHANGED <<ui, watermark>>

Next ==
    \/ SampleObservation \/ DeliverObservation \/ LoseObservation \/ CheckStatus
    \/ RequestMove \/ AdmitMove \/ FinishInstall \/ SampleMoveReply \/ DeliverMoveReply
    \/ LoseMoveReply \/ ControlledClose

Spec == Init /\ [][Next]_vars

DisplayedEvidenceNeverRegresses == ui.snapshot.revision = watermark
LocalDuplicateGuard == (ui.move # "None" /\ ui.requestedAt = ui.snapshot.revision) => ~MoveEnabled
PendingCopyDisablesQuit == Status = "Copying" => ~QuitEnabled
DisconnectedOffersCheck == Status = "Disconnected" => CheckStatusOffered
CloseDoesNotInterruptAdmittedCopy == host.phase = "Closing" => host.revision \in {1, 3}

RecoveryAvailableWhileAdmissionUnknown ==
    (ui.rejoinedIdle /\ ui.move = "Held" /\ host.phase = "Idle") =>
        (CheckStatusOffered \/ CancelEnabled)

InstalledSurvivesObservationLoss == ui.lostAfterInstalled => DoneOffered
====
