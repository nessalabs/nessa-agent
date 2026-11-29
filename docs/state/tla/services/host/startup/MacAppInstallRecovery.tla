-------------------- MODULE MacAppInstallRecovery --------------------
EXTENDS Integers

VARIABLES host, view, transport, requested, wire, sample, worker, violations

vars == <<host, view, transport, requested, wire, sample, worker, violations>>
Snapshot(state, revision) == [state |-> state, revision |-> revision]
None == Snapshot("None", -1)
Advance(state) == Snapshot(state, host.revision + 1)
Actionable(snapshot) == snapshot.state \in {"Idle", "Failed"}
Terminal(snapshot) == snapshot.state \in {"Installed", "Uncertain", "Existing"}
Waiting == requested # -1 /\ requested = view.revision
WireRevision == IF wire = "StaleQueued" THEN 0 ELSE requested
MayMove == transport = "Connected" /\ Actionable(view) /\ ~Waiting
MayCancel == view.state \notin {"Copying", "Closing"}
ConfirmedFailure == view.state = "Failed" /\ ~Waiting
MayCheck == ~Terminal(view) /\ view.state # "Closing" /\
            (Waiting \/ transport = "Disconnected" \/
             view.state = "Copying" \/ transport = "Checking")
Authoritative == Terminal(view) \/ ConfirmedFailure \/ view.state = "Closing"
Surface == IF Authoritative THEN view.state ELSE transport
Accept(snapshot) == IF snapshot.revision > view.revision THEN snapshot ELSE view
FailureMessage == IF ConfirmedFailure
                  THEN IF MayMove THEN "Retry" ELSE "Finder"
                  ELSE "Other"
RetryAnnounced == FailureMessage' = "Retry" /\ FailureMessage # "Retry"
RetainedFailureReconnect ==
    ConfirmedFailure /\ transport # "Connected" /\ transport' = "Connected" /\
    sample.revision = view.revision

Init ==
    /\ host \in {Snapshot("Idle", 0), Snapshot("Failed", 2)}
    /\ view = None
    /\ transport = "Checking"
    /\ requested = -1
    /\ wire = "None"
    /\ sample = None
    /\ worker = "None"
    /\ violations = {}

ClickMove ==
    /\ MayMove
    /\ wire = "None" /\ worker = "None" /\ requested = -1
    /\ requested' = view.revision
    /\ wire' = "Queued"
    /\ UNCHANGED <<host, view, transport, sample, worker>>

DelayedPriorMove ==
    /\ host = Snapshot("Failed", 2) /\ worker = "None"
    /\ requested = -1 /\ wire = "None"
    /\ wire' = "StaleQueued"
    /\ UNCHANGED <<host, view, transport, requested, sample, worker>>

ReceiveMove ==
    /\ wire \in {"Queued", "StaleQueued"}
    /\ IF Actionable(host) /\ WireRevision = host.revision
          THEN /\ host' = Advance("Copying")
               /\ worker' = "Admitted"
          ELSE UNCHANGED <<host, worker>>
    /\ wire' = "Answered"
    /\ UNCHANGED <<view, transport, requested, sample>>

DeliverMove ==
    /\ wire = "Answered"
    /\ view' = Accept(host)
    /\ wire' = "None"
    /\ UNCHANGED <<host, transport, requested, sample, worker>>

LoseMove ==
    /\ wire = "Answered"
    /\ wire' = "None"
    /\ UNCHANGED <<host, view, transport, requested, sample, worker>>

ControlledCancel ==
    /\ MayCancel /\ host.state \notin {"Copying", "Closing"}
    /\ host' = Advance("Closing")
    /\ UNCHANGED <<view, transport, requested, wire, sample, worker>>

StartObservation ==
    /\ sample = None
    /\ transport = "Connected" \/ transport = "Checking"
    /\ sample' = host
    /\ UNCHANGED <<host, view, transport, requested, wire, worker>>

DeliverObservation ==
    /\ sample # None
    /\ view' = Accept(sample)
    /\ transport' = IF sample.revision >= view.revision THEN "Connected" ELSE transport
    /\ sample' = None
    /\ UNCHANGED <<host, requested, wire, worker>>

LoseObservation ==
    /\ sample # None
    /\ transport' = "Disconnected"
    /\ sample' = None
    /\ UNCHANGED <<host, view, requested, wire, worker>>

CheckStatus ==
    /\ MayCheck
    /\ transport' = "Checking"
    /\ sample' = None
    /\ UNCHANGED <<host, view, requested, wire, worker>>

IntentAcknowledged ==
    /\ worker = "Admitted"
    /\ worker' = "Intent"
    /\ UNCHANGED <<host, view, transport, requested, wire, sample>>

IntentUnavailable ==
    /\ worker = "Admitted"
    /\ worker' = "NoCopy"
    /\ host' = Advance("Failed")
    /\ UNCHANGED <<view, transport, requested, wire, sample>>

Copy ==
    /\ worker = "Intent"
    /\ worker' = "Copied"
    /\ UNCHANGED <<host, view, transport, requested, wire, sample>>

OutcomeAcknowledged ==
    /\ worker = "Copied"
    /\ worker' = "Acknowledged"
    /\ \E outcome \in {"Installed", "Existing", "Failed", "Uncertain"}:
         host' = Advance(outcome)
    /\ UNCHANGED <<view, transport, requested, wire, sample>>

OutcomeUnavailable ==
    /\ worker = "Copied"
    /\ worker' = "Unacknowledged"
    /\ host' = Advance("Uncertain")
    /\ UNCHANGED <<view, transport, requested, wire, sample>>

DropWorker ==
    /\ worker \in {"Admitted", "Copied"}
    /\ worker' = "Dropped"
    /\ host' = Advance("Uncertain")
    /\ UNCHANGED <<view, transport, requested, wire, sample>>

Next == ClickMove \/ DelayedPriorMove \/ ReceiveMove \/ DeliverMove \/ LoseMove \/
        ControlledCancel \/ StartObservation \/ LoseObservation \/
        IntentAcknowledged \/ IntentUnavailable \/ Copy \/
        OutcomeAcknowledged \/ OutcomeUnavailable \/ DropWorker

Violations(event) ==
    {
        rule \in {"admission", "intent", "active-close", "closed-delivery", "check", "projection",
                 "stale-reconnect", "retry-repeat", "retry-silent"}:
          CASE rule = "admission" ->
                 worker = "None" /\ worker' = "Admitted" /\
                 Actionable(host) /\ WireRevision # host.revision
            [] rule = "intent" ->
                 worker' = "Copied" /\ worker # "Copied" /\
                 ~(worker = "Intent" /\ host.state = "Copying")
            [] rule = "active-close" -> host.state = "Copying" /\ host'.state = "Closing"
            [] rule = "closed-delivery" -> host.state = "Closing" /\ host' # host
            [] rule = "check" ->
                 event = "Check" /\ <<host', requested', wire', worker'>> # <<host, requested, wire, worker>>
            [] rule = "projection" -> view'.revision < view.revision
            [] rule = "stale-reconnect" ->
                 event = "Observation" /\ ConfirmedFailure /\ sample.revision < view.revision /\
                 transport # "Connected" /\ transport' = "Connected"
            [] rule = "retry-repeat" ->
                 event = "Observation" /\ sample.revision = view.revision /\
                 FailureMessage = "Retry" /\ RetryAnnounced
            [] rule = "retry-silent" ->
                 event = "Observation" /\ RetainedFailureReconnect /\ ~RetryAnnounced
       }

Step ==
    /\ violations = {}
    /\ \/ /\ CheckStatus
          /\ violations' = Violations("Check")
       \/ /\ DeliverObservation
          /\ violations' = Violations("Observation")
       \/ /\ Next
          /\ violations' = Violations("Other")

Spec == Init /\ [][Step]_vars

ReleaseDispatches(pressed, shown) == pressed = "Move" /\ shown = "Move"
Control == IF MayMove THEN "Move" ELSE IF MayCheck THEN "Check" ELSE "None"
CheckReleaseCannotMove == ~ReleaseDispatches("Check", Control)

FirstReadCanRecover ==
    (view = None /\ transport = "Checking") => (~MayMove /\ MayCheck /\ MayCancel)

UnansweredCanRecover ==
    (Waiting /\ Actionable(view)) => (~MayMove /\ MayCheck /\ MayCancel)

TerminalRemainsVisible == Authoritative => Surface = view.state
FailureRetainsExit == ConfirmedFailure => Surface = "Failed" /\ MayCancel
FailedRetryCueMatchesMove == (FailureMessage = "Retry") = (ConfirmedFailure /\ MayMove)
StaleObservationCannotReconnect == "stale-reconnect" \notin violations
ReadyCueDoesNotRepeat == "retry-repeat" \notin violations
RetainedFailureReconnectAnnounces == "retry-silent" \notin violations
AdmittedWorkCanRecheck == view.state = "Copying" => MayCheck /\ ~MayMove /\ ~MayCancel

InstalledRequiresAcknowledgement == host.state = "Installed" => worker = "Acknowledged"
NoUnreceiptedCopy == worker = "Copied" => host.state = "Copying"
UnacknowledgedIsUncertain == worker \in {"Unacknowledged", "Dropped"} =>
    host.state \in {"Uncertain", "Closing"}

AdmissionAlwaysFresh == "admission" \notin violations
CopyFollowsIntent == "intent" \notin violations
CancelCannotInterrupt == "active-close" \notin violations
CancelFencesDelivery == "closed-delivery" \notin violations
CheckNeverDispatches == "check" \notin violations
ProjectionNeverRegresses == "projection" \notin violations

=============================================================================
