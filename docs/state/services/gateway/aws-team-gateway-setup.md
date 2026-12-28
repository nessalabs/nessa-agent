---
id: gateway-aws-team-gateway-setup
title: "Set up a team gateway in the team's AWS account: find the stack, show
  the change, apply what was shown"
kind: statechart
status: proposed
parent: gateway
summary: "The app looks for the CloudFormation stack named Nessa with the
  profile the admin picked, shows a change set, executes exactly that change
  set, turns on termination protection and answers ready only once the gateway
  serves the app's release. CloudFormation decides whether a change set still
  fits the stack; the app never deletes a stack that was created."
sources:
  - docs/state/tla/services/gateway/AwsTeamGatewaySetup.tla
  - design/features/gateway/aws-team-gateway.md
  - deploy/aws/cdk/README.md
  - deploy/aws/cdk/lib/nessa-stack.ts
  - crates/nessa-aws-setup/src/domain/setup.rs
  - crates/nessa-aws-setup/src/domain/desk.rs
  - crates/nessa-aws-setup/src/domain/progress.rs
  - crates/nessa-aws-setup/src/domain/sign_in.rs
  - crates/nessa-aws-setup/src/infrastructure/cloudformation.rs
  - crates/nessa-aws-setup/src/infrastructure/gateway_release.rs
  - deploy/aws/cdk/lib/boot/gateway-boot.sh
  - deploy/aws/cdk/lib/boot/gateway-setup.sh
diagramLinks: {}
model:
  spec: tla/services/gateway/AwsTeamGatewaySetup.tla
  config: tla/services/gateway/AwsTeamGatewaySetup.cfg
  steps:
    Look: "The app reads the stack named Nessa and its deployment tag with the
      admin's profile, and turns termination protection on if a created stack
      lacks it."
    Plan: "The app asks CloudFormation for a change set for the form on screen; a
      first one leaves an empty stack in review."
    PlanAnswer: "The plan's answer arrives, named by the run that asked; an answer
      for an earlier run is dropped."
    Again: "The admin goes back, the app restarts, or the admin tries again: a new
      run. Going back from a shown change set deletes it; the empty stack in
      review stays."
    Approve: "The admin approves the change set on screen."
    Execute: "The app executes that change set; CloudFormation refuses one that no
      longer fits the stack or that already ran. A lost answer is asked again."
    Rival: "Someone else changes the stack, and CloudFormation marks the app's
      waiting change set obsolete."
    Settle: "CloudFormation finishes the change or undoes it, and the gateway boots
      the release or fails to."
    Follow: "The app watches the stack until its own change ends."
    Protect: "The app turns on termination protection."
    Verify: "The app asks the gateway which release it serves."
    Remove: "The admin removes a stack whose first creation failed."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T11:01:42.153Z
  config: tla/services/gateway/AwsTeamGatewaySetup.cfg
  modelDigest: 99833c5591651132b53a59f7c6e23b01fd69439a07184a67b7d83339d9944edb
  states: 972
  held:
    - TypeOK
    - AppliedIsShown
    - OneExecute
    - ShownMatchesForm
    - NeverDeleteHeld
    - ForeignUntouched
    - ReadyIsReal
    - Witness
  broke: []
  unchecked: []
---
# Set up a team gateway in the team's AWS account

An admin adds AWS as a cloud in the app, picks an AWS profile, and the app
puts one CloudFormation stack named `Nessa` in that account
([the stack](../../../../deploy/aws/cdk/README.md)). This page follows one
admin's setup flow against one account and region, from looking for the stack
to a gateway people can sign in to.

CloudFormation owns the stack. The app owns only the flow: which screen the
admin is on and which change set that screen shows. The gateway owns which
release it serves. The app keeps no copy of the stack's state between looks.

```mermaid
stateDiagram-v2
    [*] --> Look: profile picked
    Look --> Refused: a stack named Nessa without the deployment tag
    Look --> Offer: no stack, an empty one in review, or one to update
    Look --> Follow: the stack is changing
    Look --> Remove: the first creation failed
    Look --> Verify: created and on this release
    Offer --> Plan: Create or Update pressed / make a change set
    Plan --> Shown: the answer for this run
    Shown --> Look: Back / delete the change set
    Shown --> Execute: the admin approves
    Execute --> Follow: CloudFormation started it, or had already
    Execute --> Execute: the answer was lost
    Execute --> Look: the change set no longer fits the stack
    Follow --> Protect: this app's change finished
    Follow --> Failed: this app's change was undone
    Follow --> Look: someone else's change finished
    Protect --> Verify: termination protection on
    Verify --> Ready: the gateway serves this release
    Verify --> Failed: it serves something else
    Remove --> Look: the failed stack is deleted
    Failed --> Look: Try again
    Ready --> [*]
    Refused --> [*]
```

## The event contract

| Question | Answer |
| --- | --- |
| Owner and identity | One flow per window, account and region. Each time the admin goes back, the app restarts or the admin tries again, the flow starts a new run with a fresh run id. The change set is named after the run. |
| Where events come from | The admin's presses, CloudFormation's answers, the stack's status as the app reads it, and the gateway's answer to "which release". |
| Stale answers | Every answer carries the run that asked. An answer for another run changes nothing. |
| Lost answers | A lost plan answer is asked again under the same run and names the same change set. A lost execute answer is asked again; CloudFormation refuses the second one, and the app then follows the stack. |
| After a restart | The app remembers nothing. It looks again. A stack that is changing is followed until it settles and then looked at again, since the app cannot tell the change was its own. |

## The open setup

The gateway on the admin's computer holds at most one flow at a time, and the
window drives it through `awsSetup.*`. That holder is its own small machine
(`crates/nessa-aws-setup/src/domain/desk.rs`), outside the model above:

| Event | What happens |
| --- | --- |
| Begin | A new setup gets the next name, from a range this start of the gateway drew at random, so a name from before a restart is not given again unless two starts draw the same number out of four billion. The earlier one, if any, is left: it takes no more presses, and its calls stop, including one that is under way. |
| Press | Taken only when it names the open setup and that setup's current run. Otherwise it is refused and nothing is called. The answer is the setup as it stands right after the press; the calls run behind it. |
| Close | Leaves the setup it names, when that is the open one. |

AWS keeps doing whatever a left setup had started, and a change set it was
about to delete stays. The next setup looks again and follows the stack, as
after a restart. The run a press names is compared inside the flow, under
the same lock that takes the press. A gateway that is hosted or serves a
public origin does not offer these methods. An exhaustive walk of
Begin and Close six deep checks that a name is never used twice, that every
setup that is over was left exactly once, and that a left setup never takes
a press.

Every call that changes something in AWS is recorded around the call itself:
once before it with who asked, once with what AWS answered, and for an applied
change set once more when the stack settles. The flow owns when a call is
made, so the flow writes the records, through one ledger
(`crates/nessa-aws-setup/src/application/ledger.rs`) that holds who asked for
each call under way and for the applied change set that has not settled.
Starting over is allowed while a call is still out, so two calls can be under
way at once. Each asking hands back its own handle, and the answer is recorded
through that handle, so an answer is always written under the attempt and the
person of its own asking, in whatever order the answers come back. The
ledger's tests walk every order of asking, answering, settling, resting and
leaving for calls that overlap, and hold that each asking gets exactly one
ending and each applied change set one ending for each time it was followed. A
record names the person who asked, whoever presses or leaves afterwards. A call whose
asking cannot be recorded is skipped, and that setup then shows the trouble
and asks AWS for nothing more. Leaving a setup records, under the flow's own
lock, that the outcome of each such change is not known; an answer that
arrives later finds nothing to record over.

Two rules keep the records and the calls from drifting apart. Each call in
the flow's port that changes AWS makes exactly one changing call in AWS:
making a change set and reading its changes are two calls, so when a change
set cannot be read, the flow deletes it with its own recorded call instead of
the client doing it unseen, and the first trouble of a step is the one shown.
A test runs a whole setup against the stand-in and holds that the changing
calls CloudFormation received are, one for one and in order, the askings that
were recorded. And a record is only moved on by an answer the flow accepts:
how an applied change set ended is written in the same step that takes the
stack's answer for the current attempt, so a late answer from an earlier
attempt ends no record. In the same way an apply is followed only when the
flow takes its answer for the current attempt; one answered after the admin
started over is recorded as not followed.

## The file and the progress

A setup also gives the stack the address and sha256 of its release's signed
sandbox archive, from which the stack builds the sandbox image
([rules](../../../../design/features/gateway/aws-sandbox-image.md)).

A first setup sends the released CloudFormation file with the sizes the admin
picked written in as defaults. One function makes that text for the window and
for the upload, so the page describes the file AWS gets
([AWSDEP-020](../../../../design/features/gateway/aws-team-gateway.md)). The
sizes travel with the form, so a change set is always planned for the sizes on
screen (`ShownMatchesForm`).

In Follow, the app also reads the stack's events and keeps, for each resource,
where it stands and since when (`crates/nessa-aws-setup/src/domain/progress.rs`).
Why one could not be made stays with it while AWS takes it back, apart from why
it could not be taken back.
Only events of the change being followed count. They are for the page alone:
no step of the flow waits for them, and one that cannot be read changes
nothing. A change the app finds under way was planned by an earlier run, so the
app reads what it changes from the change set the stack names.

Each step from Offer to its end carries whether it creates or updates. Follow
of a change found under way takes that from the stack's status, and carries
nothing when the status does not say.

## Signing in first

An admin without a usable profile signs in with the browser before the flow
begins ([the rules](../../../../design/features/gateway/aws-browser-sign-in.md)).
The gateway holds one sign-in at a time, outside the model above
(`crates/nessa-aws-setup/src/domain/sign_in.rs`). It leaves a profile, and the
flow then starts from that profile like from any other.

```mermaid
stateDiagram-v2
    [*] --> Opening: sign in, or sign in again
    Opening --> Waiting: a port is open on this machine and AWS's page is known
    Waiting --> Finishing: the browser came back
    Finishing --> Account: a company sign-in reaches more than one account
    Account --> Finishing: an account is chosen
    Finishing --> Role: the account has more than one role
    Role --> Finishing: a role is chosen
    Finishing --> Saving: recorded, nothing left to choose
    Saving --> Done: saved as a profile
    Opening --> Failed: AWS refused or did not answer
    Waiting --> Failed: refused, left, replaced, or ten minutes passed
    Account --> Failed: left, replaced, or ten minutes passed
    Role --> Failed: left, replaced, or ten minutes passed
    Finishing --> Failed: left, replaced, no key, or no account or role to use
    Saving --> Failed: not recorded, or not saved
    Done --> [*]
    Failed --> [*]
```

Every press names the attempt the window saw. A press for another attempt, or
for one that is over, is refused. Saving cannot be left; another sign-in may
begin meanwhile, and how the save ended is still recorded.

## Why each step is there

- **A stack named Nessa is ours only with the deployment tag.** The app finds
  the stack by name and reads the tag `nessa_deployment`. Without the tag the
  flow ends at Refused and the app plans nothing against it.
- **An empty stack in review is not a setup.** A first change set makes
  CloudFormation create the stack in `REVIEW_IN_PROGRESS` with nothing in it.
  The app reads that as "not created" and offers Create, whether or not the
  stack carries the tag yet. Going back from the change screen deletes the
  change set and leaves the empty stack: it holds nothing and costs nothing,
  and CloudFormation has no "delete only if still empty", so deleting it could
  take down a stack someone else began creating a moment before.
- **The app applies by executing the change set it showed.** It never sends
  the template a second time to apply it. CloudFormation computed the change
  set against one state of the stack, marks it obsolete if the stack changes,
  and runs it once. So what was approved is what is applied, even when a
  second admin updates the stack between the two screens, and even when the
  execute is retried.
- **A change set that no longer fits sends the flow back to Look.** The admin
  sees a fresh change set before anything is applied.
- **Termination protection is turned on after the first execute, and again
  on every look.** It is not a template property. If the app stops between
  the execute and the call, the next look repairs it.
- **Ready waits for the gateway.** CloudFormation finishes an update when the
  instance has restarted. It does not see the boot script fail. The app asks
  the gateway which release it serves and reports an update that did not
  take.
- **Only a stack whose first creation failed is deleted.** That is the status
  `ROLLBACK_COMPLETE`, which CloudFormation gives only to a stack that was
  never created and which allows nothing but a delete. An update that fails
  is undone by CloudFormation and leaves the stack as it was; the app offers
  Try again and nothing else.

## Rules

| Rule | What it means |
| --- | --- |
| `AppliedIsShown` | Every change the app applies is the change set the admin was shown, computed against the stack as it is and for the form as it is. |
| `OneExecute` | A change set is applied at most once, however often the execute is retried. |
| `ShownMatchesForm` | The change set on screen was planned for the form on screen. |
| `NeverDeleteHeld` | The app never deletes a stack that was ever created. |
| `ForeignUntouched` | The app plans nothing against a stack named Nessa that Nessa did not make. |
| `ReadyIsReal` | Ready means termination protection is on and the gateway serves the release. In a stack that names an enterprise, the gateway says so only once the enterprise server runs that release too. |

## What the model leaves out

- **A flow that ends.** The model makes no claim that a flow ends. CloudFormation may
  take as long as it takes, and the admin may leave.
- **The contents of a change.** A change set is one opaque thing. Which
  resources it replaces is CloudFormation's answer, shown to the admin as
  given.
- **Credentials.** A profile that stops working is a failed call, and the
  flow stays where it is until the admin tries again.
- **Two apps racing through the same account** are covered as "someone
  else": each app's change set is its own, and CloudFormation marks the
  loser's obsolete.
- **CloudFormation's own rules** (obsolete change sets, one execution, the
  delete-only state after a failed creation) are assumed from its
  documentation. The first live run checks them, along with whether
  termination protection can be set while a first creation is still running.

## Negative controls

Each design choice in the model is one definition. Turning one off breaks the
rule it is there for:

| Turned off | Breaks |
| --- | --- |
| The deployment tag is read | `ForeignUntouched` |
| The app executes the shown change set (it sends the template again instead) | `AppliedIsShown`, `OneExecute` |
| Answers for an earlier run are dropped | `ShownMatchesForm` |
| Only a never-created stack is deleted | `NeverDeleteHeld` |
| Protection before ready | `ReadyIsReal` |
| Protection repaired on look | `ReadyIsReal` |
| Ready waits for the gateway | `ReadyIsReal` |
