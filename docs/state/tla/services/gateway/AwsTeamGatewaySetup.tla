---- MODULE AwsTeamGatewaySetup ------------------------------------------------
\* One admin's app sets up a team gateway in the team's AWS account. The
\* setup is one CloudFormation stack named Nessa. The app looks for it,
\* shows the admin a change set, executes the change set the admin approved,
\* turns on termination protection, and answers "ready" only once the
\* gateway serves the release the app carries.
\*
\* CloudFormation is the authority for the stack. A change set is computed
\* against one state of the stack; CloudFormation refuses to execute it once
\* the stack has changed, and executes it at most once. Someone else (a
\* second admin, the console) may change the stack once. The admin may go
\* back and change the form while a plan is in flight, the app may restart
\* and forget what it was doing, an execute's answer may be lost, a stack
\* operation may fail and be undone, and the gateway may fail to boot the
\* new release.
\*
\* Rules:
\*   AppliedIsShown    every change the app applies is the change set the
\*                     admin was shown, computed against the stack as it is
\*                     and for the form as it is.
\*   OneExecute        a change set is applied at most once, however often
\*                     the execute is retried.
\*   ShownMatchesForm  the change set on screen was planned for the form on
\*                     screen.
\*   NeverDeleteHeld   the app never deletes a stack that was ever created.
\*   ForeignUntouched  the app plans nothing against a stack named Nessa
\*                     that Nessa did not make.
\*   ReadyIsReal       "ready" means termination protection is on and the
\*                     gateway serves the release.
EXTENDS Naturals

CONSTANTS
  MaxRun,  \* runs of the flow: each going back, restart or retry starts one
  MaxRev   \* changes a behaviour may apply to the stack

\* Design choices. Each is a definition so a negative control is one edit.
OwnershipChecked == TRUE       \* a stack named Nessa without the deployment tag is refused
ExecutesTheShownSet == TRUE    \* the app applies by ExecuteChangeSet on the set it showed
StaleDropped == TRUE           \* a plan answer from an earlier run is dropped
DeleteOnlyNeverCreated == TRUE \* the app deletes only a stack whose first creation failed
ProtectBeforeReady == TRUE     \* termination protection is turned on before "ready"
RepairOnLook == TRUE           \* a found stack without protection gets it when looked at
VerifyServed == TRUE           \* "ready" waits for the gateway to serve the release

Stacks == {"none", "foreign", "review", "working", "complete", "rolledback"}
Pcs == {"look", "offer", "plan", "shown", "execute", "follow", "protect",
        "verify", "remove", "ready", "failed", "refused"}
Sets == [state : {"none", "ready", "executing", "done", "obsolete"},
         base : 0..MaxRev, par : 0..MaxRun]
NoSet == [state |-> "none", base |-> 0, par |-> 0]

VARIABLES
  stack,     \* what CloudFormation holds under the name Nessa
  held,      \* the stack was created at some point and may hold a team's data
  rev,       \* changes applied to the stack so far
  last,      \* whose change the stack carries: "none", "app" or "rival"
  result,    \* how the last change ended: "none", "ok" or "undone"
  protect,   \* termination protection
  gateway,   \* "none", "old" (an earlier release), "new" (the app's release) or "stuck"
  cs,        \* the app's newest change set
  pc,        \* where the app's flow is
  run,       \* the current run of the flow
  pending,   \* the run a plan answer in flight was asked under (0: none)
  shown,     \* the run whose change set is on screen (0: none)
  mine,      \* the app remembers the change set it executed
  rival,     \* someone else may still change the stack
  applies,   \* times the newest change set's change was applied
  unshown,   \* the app applied something other than what the admin was shown
  deleted,   \* the app deleted a stack that had been created
  touched    \* the app planned against a foreign stack

vars == <<stack, held, rev, last, result, protect, gateway, cs, pc, run,
          pending, shown, mine, rival, applies, unshown, deleted, touched>>

TypeOK ==
  /\ stack \in Stacks
  /\ held \in BOOLEAN
  /\ rev \in 0..MaxRev
  /\ last \in {"none", "app", "rival"}
  /\ result \in {"none", "ok", "undone"}
  /\ protect \in BOOLEAN
  /\ gateway \in {"none", "old", "new", "stuck"}
  /\ cs \in Sets
  /\ pc \in Pcs
  /\ run \in 1..MaxRun
  /\ pending \in 0..MaxRun
  /\ shown \in 0..MaxRun
  /\ mine \in BOOLEAN
  /\ rival \in BOOLEAN
  /\ applies \in 0..2
  /\ unshown \in BOOLEAN
  /\ deleted \in BOOLEAN
  /\ touched \in BOOLEAN

Init ==
  /\ \/ stack \in {"none", "foreign", "review", "rolledback"}
        /\ held = FALSE /\ protect = FALSE /\ gateway = "none"
     \/ stack = "complete" /\ held = TRUE /\ protect \in BOOLEAN
        /\ gateway \in {"old", "new", "stuck"}
  /\ rev = 0 /\ last = "none" /\ result = "none"
  /\ cs = NoSet /\ pc = "look" /\ run = 1 /\ pending = 0 /\ shown = 0
  /\ mine = FALSE /\ rival = TRUE /\ applies = 0
  /\ unshown = FALSE /\ deleted = FALSE /\ touched = FALSE

\* The app reads the stack by name and reads its deployment tag.
Look ==
  /\ pc = "look"
  /\ pc' = CASE stack = "foreign" -> IF OwnershipChecked THEN "refused" ELSE "offer"
             [] stack = "working" -> "follow"
             [] stack = "rolledback" -> "remove"
             [] stack = "complete" /\ gateway = "new" -> "verify"
             [] OTHER -> "offer"
  /\ protect' = (protect \/ (stack = "complete" /\ RepairOnLook))
  /\ mine' = FALSE
  /\ UNCHANGED <<stack, held, rev, last, result, gateway, cs, run, pending,
                 shown, rival, applies, unshown, deleted, touched>>

\* The app asks CloudFormation for a change set for the form on screen. A
\* first one leaves an empty stack in review.
Plan ==
  /\ pc = "offer"
  /\ IF stack \in {"none", "review", "complete", "foreign"}
     THEN /\ stack' = IF stack = "none" THEN "review" ELSE stack
          /\ cs' = [state |-> "ready", base |-> rev, par |-> run]
          /\ applies' = 0
          /\ pending' = run
          /\ touched' = (touched \/ stack = "foreign")
          /\ pc' = "plan"
     ELSE /\ pc' = "look"
          /\ UNCHANGED <<stack, cs, applies, pending, touched>>
  /\ UNCHANGED <<held, rev, last, result, protect, gateway, run, shown, mine,
                 rival, unshown, deleted>>

\* The plan's answer arrives. It names the run it was asked under.
PlanAnswer ==
  /\ pending # 0
  /\ pending' = 0
  /\ IF pending = run /\ pc = "plan"
     THEN shown' = pending /\ pc' = "shown"
     ELSE IF StaleDropped \/ pc \notin {"look", "offer", "plan"}
     THEN UNCHANGED <<shown, pc>>
     ELSE shown' = pending /\ pc' = "shown"
  /\ UNCHANGED <<stack, held, rev, last, result, protect, gateway, cs, run,
                 mine, rival, applies, unshown, deleted, touched>>

\* The admin goes back, the app restarts, or the admin tries again after a
\* failure: a new run. Going back from a shown change set deletes it. The
\* empty stack a first change set left in review stays: it holds nothing, and
\* deleting it could race someone creating the stack.
Again ==
  /\ pc \in {"offer", "plan", "shown", "execute", "follow", "protect", "verify", "failed"}
  /\ run < MaxRun
  /\ run' = run + 1
  /\ pc' = "look"
  /\ shown' = 0
  /\ mine' = FALSE
  /\ IF pc = "shown" /\ cs.state = "ready"
     THEN cs' = NoSet
     ELSE UNCHANGED cs
  /\ UNCHANGED <<stack, held, rev, last, result, protect, gateway, pending, rival,
                 applies, unshown, deleted, touched>>

\* The admin approves what is on screen.
Approve ==
  /\ pc = "shown"
  /\ pc' = "execute"
  /\ UNCHANGED <<stack, held, rev, last, result, protect, gateway, cs, run,
                 pending, shown, mine, rival, applies, unshown, deleted, touched>>

Apply ==
  /\ stack' = "working"
  /\ rev' = rev + 1
  /\ last' = "app"
  /\ cs' = [cs EXCEPT !.state = "executing"]
  /\ applies' = applies + 1
  /\ unshown' = (unshown \/ cs.base # rev \/ cs.par # shown)
  /\ \E delivered \in BOOLEAN :
       /\ pc' = IF delivered THEN "follow" ELSE "execute"
       /\ mine' = TRUE

\* The app applies the approved change. The answer may be lost, and the app
\* then asks again.
Execute ==
  /\ pc = "execute"
  /\ rev < MaxRev
  /\ IF ExecutesTheShownSet
     THEN IF cs.state = "ready" /\ cs.base = rev /\ stack \in {"review", "complete"}
          THEN Apply /\ UNCHANGED shown
          ELSE IF cs.state \in {"executing", "done"} /\ mine
          THEN /\ pc' = "follow"
               /\ UNCHANGED <<stack, rev, last, cs, applies, unshown, mine, shown>>
          ELSE /\ pc' = "look"
               /\ shown' = 0
               /\ UNCHANGED <<stack, rev, last, cs, applies, unshown, mine>>
     ELSE IF stack \in {"review", "complete"} /\ applies < 2
          THEN Apply /\ UNCHANGED shown
          ELSE /\ pc' = "follow"
               /\ UNCHANGED <<stack, rev, last, cs, applies, unshown, mine, shown>>
  /\ UNCHANGED <<held, result, protect, gateway, run, pending, rival, deleted, touched>>

\* Someone else changes the stack. CloudFormation marks the app's waiting
\* change set obsolete.
Rival ==
  /\ rival
  /\ stack = "complete"
  /\ rev < MaxRev
  /\ rival' = FALSE
  /\ stack' = "working"
  /\ rev' = rev + 1
  /\ last' = "rival"
  /\ cs' = IF cs.state = "ready" THEN [cs EXCEPT !.state = "obsolete"] ELSE cs
  /\ UNCHANGED <<held, result, protect, gateway, pc, run, pending, shown, mine,
                 applies, unshown, deleted, touched>>

\* CloudFormation finishes the change, or fails and undoes it. A first
\* creation that fails leaves a stack that can only be deleted. After the
\* app's change the gateway boots the release, or fails to.
Settle ==
  /\ stack = "working"
  /\ cs' = IF cs.state = "executing" THEN [cs EXCEPT !.state = "done"] ELSE cs
  /\ \E ok \in BOOLEAN :
       IF ok
       THEN /\ stack' = "complete"
            /\ held' = TRUE
            /\ result' = "ok"
            /\ IF last = "app"
               THEN gateway' \in {"new", "stuck"}
               ELSE gateway' = IF gateway = "none" THEN "old" ELSE gateway
       ELSE /\ stack' = IF held THEN "complete" ELSE "rolledback"
            /\ result' = "undone"
            /\ UNCHANGED <<held, gateway>>
  /\ UNCHANGED <<rev, last, protect, pc, run, pending, shown, mine, rival,
                 applies, unshown, deleted, touched>>

\* The app watches the stack until its operation ends.
Follow ==
  /\ pc = "follow"
  /\ stack # "working"
  /\ pc' = IF mine /\ last = "app"
           THEN IF result = "ok" /\ stack = "complete"
                THEN IF ProtectBeforeReady THEN "protect" ELSE "verify"
                ELSE "failed"
           ELSE "look"
  /\ UNCHANGED <<stack, held, rev, last, result, protect, gateway, cs, run,
                 pending, shown, mine, rival, applies, unshown, deleted, touched>>

Protect ==
  /\ pc = "protect"
  /\ protect' = TRUE
  /\ pc' = "verify"
  /\ UNCHANGED <<stack, held, rev, last, result, gateway, cs, run, pending,
                 shown, mine, rival, applies, unshown, deleted, touched>>

\* The app asks the gateway which release it serves.
Verify ==
  /\ pc = "verify"
  /\ pc' = IF ~VerifyServed \/ gateway = "new" THEN "ready" ELSE "failed"
  /\ UNCHANGED <<stack, held, rev, last, result, protect, gateway, cs, run,
                 pending, shown, mine, rival, applies, unshown, deleted, touched>>

\* The admin removes a failed attempt.
Remove ==
  /\ \/ pc = "remove" /\ stack = "rolledback"
     \/ ~DeleteOnlyNeverCreated /\ pc = "failed" /\ stack \in {"rolledback", "complete"}
  /\ deleted' = (deleted \/ held)
  /\ stack' = "none"
  /\ pc' = "look"
  /\ UNCHANGED <<held, rev, last, result, protect, gateway, cs, run, pending,
                 shown, mine, rival, applies, unshown, touched>>

Next ==
  \/ Look \/ Plan \/ PlanAnswer \/ Again \/ Approve \/ Execute \/ Rival
  \/ Settle \/ Follow \/ Protect \/ Verify \/ Remove

Spec == Init /\ [][Next]_vars

AppliedIsShown == ~unshown
OneExecute == applies <= 1
ShownMatchesForm == pc \in {"shown", "execute"} => shown = run
NeverDeleteHeld == ~deleted
ForeignUntouched == ~touched
ReadyIsReal == pc = "ready" => (protect /\ gateway = "new")

\* Witnesses: claims the model must be able to break, so the rules above are
\* not vacuous.
NoReady == pc # "ready"
NoReadyAfterCreate == ~(pc = "ready" /\ last = "app")
NoFailed == pc # "failed"
NoRefused == pc # "refused"
NoObsolete == cs.state # "obsolete"
NoRetry == ~(pc = "execute" /\ cs.state \in {"executing", "done"})
NoRemoved == ~(pc = "look" /\ stack = "none" /\ result = "undone")

\* Witness slot. It holds in the design. A witness probe replaces it.
Witness == TRUE

\* Control scope. The design page leaves it TRUE; a negative control may
\* narrow it to the behaviour its counterexample needs.
ControlScope == TRUE
=============================================================================
