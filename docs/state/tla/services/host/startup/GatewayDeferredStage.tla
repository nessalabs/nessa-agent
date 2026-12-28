---- MODULE GatewayDeferredStage ----
EXTENDS Naturals

VARIABLES identity, owner, candidate, phase, stage

vars == <<identity, owner, candidate, phase, stage>>
inputs == <<identity, owner, candidate>>

Init ==
    /\ identity \in {"Match", "NoMatch"}
    /\ owner \in {"Current", "Unavailable"}
    /\ candidate \in {"Correlated", "WrongFingerprint", "NoAcknowledgedIntent"}
    /\ phase = "Starting"
    /\ stage = [revision |-> 0, revisionAtSettlement |-> 0,
               early |-> "Undecided", earlyAtLaunch |-> "NotInvoked",
               plan |-> "Pending", launches |-> 0, labelLock |-> TRUE,
               worker |-> "NotLaunched", progress |-> "None", result |-> "None",
               completion |-> "None", observation |-> "None", outcome |-> "None",
               prune |-> "None", recovery |-> "None", launchesAtInterrupt |-> 0,
               settled |-> FALSE]

Live == stage.recovery = "None"
Unsettled == Live /\ ~stage.settled
NoStartupChange == UNCHANGED <<inputs, phase>>
Working == Unsettled /\ NoStartupChange

DropUnmatchedLaunch ==
    /\ Working
    /\ identity = "NoMatch"
    /\ stage.plan = "Pending"
    /\ stage' = [stage EXCEPT !.plan = "NotAsked", !.early = "Skipped", !.labelLock = FALSE]

AcceptPlan ==
    /\ Working
    /\ identity = "Match"
    /\ stage.plan = "Pending"
    /\ candidate = "Correlated"
    /\ stage' = [stage EXCEPT !.plan = "Accepted"]

RefusePlan ==
    /\ Working
    /\ identity = "Match"
    /\ stage.plan = "Pending"
    /\ stage' = [stage EXCEPT !.plan = "Refused", !.early = "Skipped", !.labelLock = FALSE]

PublishEarlyReady ==
    /\ Unsettled
    /\ UNCHANGED inputs
    /\ stage.early = "Undecided"
    /\ stage.plan = "Accepted"
    /\ owner = "Current"
    /\ phase' = "Ready"
    /\ stage' = [stage EXCEPT !.early = "Published", !.revision = 1]

SkipEarlyReady ==
    /\ Working
    /\ stage.early = "Undecided"
    /\ stage.plan = "Accepted"
    /\ owner = "Unavailable"
    /\ stage' = [stage EXCEPT !.early = "Skipped"]

LaunchCopy ==
    /\ Working
    /\ stage.early # "Undecided"
    /\ stage.launches = 0
    /\ stage.plan = "Accepted"
    /\ \/ stage' = [stage EXCEPT !.launches = 1, !.worker = "Running",
                                 !.earlyAtLaunch = stage.early]
       \/ stage' = [stage EXCEPT !.launches = 1, !.worker = "SpawnFailed",
                                 !.labelLock = FALSE, !.result = "Missing",
                                 !.earlyAtLaunch = stage.early]

ForwardProgress ==
    /\ Working
    /\ stage.worker = "Running"
    /\ stage.progress = "None"
    /\ stage' = [stage EXCEPT !.progress = "Settled"]

ReceiveWorkerResult ==
    /\ Working
    /\ stage.worker = "Running"
    /\ stage.progress = "Settled"
    /\ \E result \in {"Succeeded", "Failed"}:
        stage' = [stage EXCEPT !.worker = "Reported", !.result = result]

LoseWorkerResult ==
    /\ Working
    /\ stage.worker = "Running"
    /\ stage' = [stage EXCEPT !.worker = "Disconnected", !.result = "Missing",
                              !.labelLock = FALSE]

ReleaseLabelLock ==
    /\ Live
    /\ NoStartupChange
    /\ stage.worker = "Reported"
    /\ stage.labelLock
    /\ stage' = [stage EXCEPT !.labelLock = FALSE]

PruneUnderLabelLock ==
    /\ Live
    /\ NoStartupChange
    /\ stage.worker \in {"Running", "Reported"}
    /\ stage.prune = "None"
    /\ ~stage.labelLock
    /\ stage' = [stage EXCEPT !.prune = IF stage.worker = "Running" THEN "DuringCopy" ELSE "AfterCopy"]

RecordCompletion ==
    /\ Working
    /\ stage.completion = "None"
    /\ stage.result # "None"
    /\ \/ stage' = [stage EXCEPT !.completion = IF stage.result = "Succeeded" THEN "Accepted" ELSE "Failed"]
       \/ stage' = [stage EXCEPT !.completion = "Rejected"]

RecordObservation ==
    /\ Working
    /\ stage.completion \in {"Accepted", "Failed"}
    /\ stage.observation = "None"
    /\ \E observed \in {"Recorded", "Rejected"}:
        stage' = [stage EXCEPT !.observation = observed]

RecordOutcome ==
    /\ Working
    /\ stage.observation = "Recorded"
    /\ stage.outcome = "None"
    /\ \E delivered \in {"Acknowledged", "Rejected"}:
        stage' = [stage EXCEPT !.outcome = delivered]

AuditFailed ==
    \/ stage.plan = "Refused"
    \/ stage.completion = "Rejected"
    \/ stage.observation = "Rejected"
    \/ stage.outcome = "Rejected"

SettleAttempt ==
    /\ Unsettled
    /\ UNCHANGED inputs
    /\ (stage.plan = "NotAsked" \/ AuditFailed \/ stage.outcome = "Acknowledged")
    /\ phase' = IF owner = "Unavailable" THEN phase
                ELSE IF identity = "Match" /\ ~AuditFailed THEN "Ready" ELSE "Failed"
    /\ stage' = [stage EXCEPT !.settled = TRUE,
                              !.revisionAtSettlement = stage.revision,
                              !.revision = IF phase' = phase THEN @ ELSE @ + 1]

InterruptStage ==
    /\ Unsettled
    /\ UNCHANGED inputs
    /\ stage.plan = "Accepted"
    /\ stage.observation # "Recorded"
    /\ phase' = "Starting"
    /\ stage' = [stage EXCEPT !.recovery = "Interrupted", !.labelLock = FALSE,
                              !.worker = IF @ = "Running" THEN "Interrupted" ELSE @,
                              !.launchesAtInterrupt = stage.launches]

RecoverStage ==
    /\ stage.recovery = "Interrupted"
    /\ NoStartupChange
    /\ stage' = [stage EXCEPT !.recovery = "Observed"]

Next ==
    \/ DropUnmatchedLaunch \/ AcceptPlan \/ RefusePlan \/ PublishEarlyReady \/ SkipEarlyReady \/ LaunchCopy
    \/ ForwardProgress \/ ReceiveWorkerResult \/ LoseWorkerResult \/ ReleaseLabelLock
    \/ PruneUnderLabelLock \/ RecordCompletion \/ RecordObservation
    \/ RecordOutcome \/ SettleAttempt \/ InterruptStage \/ RecoverStage

Spec == Init /\ [][Next]_vars

AcceptedPlanIsCorrelated == stage.plan = "Accepted" => candidate = "Correlated"
ReadyNeedsPlan == stage.early = "Published" => stage.plan = "Accepted"
ReadyNeedsIdentity == phase = "Ready" => identity = "Match" /\ owner = "Current"
CopyNeedsIdentity == stage.launches > 0 => identity = "Match"
PlanBeforeCopy == stage.launches > 0 => stage.plan = "Accepted"
EarlyDecisionBeforeLaunch == stage.earlyAtLaunch # "Undecided"
CompletionNeedsResult == stage.completion # "None" => stage.result # "None"
EarlyReadySurvivesProgress ==
    Unsettled /\ stage.early = "Published" => phase = "Ready" /\ stage.revision = 1
FailedAuditReplacesEarlyReady ==
    stage.settled /\ owner = "Current" /\ stage.early = "Published" /\ AuditFailed =>
        phase = "Failed" /\ stage.revision > 1
AcknowledgedWorkerFailureKeepsReady ==
    stage.settled /\ owner = "Current" /\ identity = "Match"
        /\ stage.early = "Published" /\ stage.result = "Failed"
        /\ stage.completion = "Failed" /\ stage.observation = "Recorded"
        /\ stage.outcome = "Acknowledged" =>
            phase = "Ready" /\ stage.revision = stage.revisionAtSettlement
NoPruneDuringCopy == stage.prune # "DuringCopy"
RecoveryDoesNotReplay ==
    stage.recovery = "Observed" => stage.launches = stage.launchesAtInterrupt
RecoveryDoesNotPrune == stage.prune # "Recovery"
====
