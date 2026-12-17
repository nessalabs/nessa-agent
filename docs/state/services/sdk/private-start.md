---
id: sdk-private-start
title: Start an agent in a private home
kind: statechart
status: implemented
summary: "A local agent that runs in a private home of its own is started in
  three steps: the home is made, the vendor finishes the command in it, and only
  a finished command is spawned. A vendor can refuse to finish; Kiro does when
  the person's login folder it was handed cannot be linked into the home, so the
  start fails with that named cause instead of Kiro starting signed out."
sourceRevision: "968794ba0f5a4dd145a1bb812fc24468c7b57238"
parent: sdk
sources:
  - crates/nessa-sdk/src/infrastructure/process.rs
  - crates/nessa-sdk/src/infrastructure/harness_process.rs
  - crates/nessa-sdk/src/infrastructure/acp/binding.rs
  - crates/nessa-sdk/src/infrastructure/acp/vendors/kiro/sessions/launch.rs
  - crates/nessa-sdk/tests/infrastructure/process.rs
  - crates/nessa-sdk/tests/infrastructure/acp/vendors/kiro/sessions/launch.rs
  - design/features/agents/kiro-sign-in.md
diagramLinks: {}
model:
  spec: tla/services/sdk/PrivateStart.tla
  config: tla/services/sdk/PrivateStart.cfg
  steps:
    Init: Nothing is made yet; the binding has or has not handed a login folder.
    MakeHome: A fresh private home is made and held by the start.
    FinishPlain: The vendor finishes the command; there is no folder to link.
    Link: The handed login folder is linked into the home; the command is finished.
    LinkFails: The link cannot be made; the build refuses with the cause
      login_folder and the home goes to the failure's recovery.
    Spawn: The finished command is spawned; the process scope holds the home.
    SpawnFails: The spawn fails; the home goes to the failure's recovery.
modelCheck:
  sourceRevision: "968794ba0f5a4dd145a1bb812fc24468c7b57238"
  checker: tlc-1.7.4
  date: 2026-12-17T06:03:00.241Z
  config: tla/services/sdk/PrivateStart.cfg
  modelDigest: e99f726ba4b302aac2a942d479789029d0ec094a7fa2d60a98c91a0ec178d8a6
  states: 11
  held:
    - TypeOK
    - FailedStartsNothing
    - RefusalNamesCause
    - RunsOnlyLinked
    - HomeAlwaysOwned
  broke: []
  unchecked: []
---
Agents that run in a private home of their own (Kiro, OpenCode, and any agent
whose binding sets `PRIVATE_HOME`) are started by
`ProcessScope::spawn_with_private_directory`. This page owns the order of that
start and what a refused or failed start leaves behind.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Building: make private home / held by the start
    Building --> Finished: finish command [no folder handed]
    Building --> Finished: finish command [login folder linked]
    Building --> Refused: finish command [link cannot be made] / cause login_folder
    Finished --> Running: spawn / process scope holds the home
    Finished --> Failed: spawn fails
    Refused --> [*]: recovery releases the home
    Failed --> [*]: recovery releases the home
    Running --> [*]: cleanup confirmed / home released
    class Building working
    class Finished working
    class Running done
    class Refused failed
    class Failed failed
~~~

## What happens

The start makes a fresh directory and keeps it as a retained directory, so
it is released even if the start goes wrong. It then calls the build closure
with the directory. For an ACP binding that closure is `launch_command`, which
lets the vendor finish the command (`VendorWire::finish_command`): set the
home variables, and for Kiro link the login folder the host handed.

`finish_command` answers `Result<(), AgentError>`, and the build closure
answers `Result<Command, AgentError>`. A refusal from the build is handled
like a spawn failure: nothing is spawned, and the refusal comes back as a
`ProcessStartFailure` that carries the retained directory, so the caller's
recovery releases it. A harness started for a host (`SupervisedHarness::start_private`)
gets the same failure as a harness whose output fails with the cause. No
vendor refuses a start without a private home today; if one did, the refusal
would come back before admission, with no directory to release.

Kiro refuses when it was handed the person's login folder and the link into
its private home cannot be made. The refusal is
`AgentError::Configuration` with the text "Kiro's login folder could not be
linked into its private home" and the operating system's reason. Before
this change the failure was only logged, and Kiro started with no sign-in and
refused as signed out, although readiness had said it was signed in
(nessa-agent#2050). A Kiro handed no folder, and every other vendor, never
refuses here.

| Outcome | Process | Home | What the caller sees |
| --- | --- | --- | --- |
| Finished and spawned | runs | held by the process scope until cleanup is confirmed | a started agent |
| Link refused | none | released by the failure's recovery | `Configuration`: the login folder could not be linked |
| Spawn failed | none | released by the failure's recovery | `Transport`, or `Configuration` when the admission lease refuses the process group, as before |

A refused start is not retried by itself: `Configuration` leaves no work owed
([`AgentError::leaves_work_owed`](../../../../crates/nessa-sdk/src/application/agent_execution/agents/error.rs)).
The next message starts again from a fresh home.

## Rules

| Rule | Invariant |
| --- | --- |
| KIROSI-003 A Kiro handed a login folder runs only with it linked | `RunsOnlyLinked` |
| KIROSI-003 A refused start names its cause and started nothing | `RefusalNamesCause` |
| A start that failed, by refusal or at the spawn, runs no process | `FailedStartsNothing` |
| The private home always has an owner that will release it | `HomeAlwaysOwned` |

Negative controls (in `scripts/state-docs/probes/sdk-private-start.mjs`):
logging the link failure and carrying on (`RefuseOnLinkFailure` off) breaks
`RunsOnlyLinked`; dropping the home on refusal (`KeepHomeOnRefusal` off)
breaks `HomeAlwaysOwned`; spawning after a refusal breaks
`FailedStartsNothing`; a refusal that reports a spawn failure breaks
`RefusalNamesCause`.

## Model coverage

Disposition: direct model. The model follows one start; it leaves out the
release itself (owned by
[stop and cleanup](runtime/stop-cancels-owned-work-and-confirms-process-cleanup.md))
and the admission lease, which the start holds around the same steps. A
harness started on another host never builds a local command, so it never
reaches this machine. It checks the design, not the implementation; the tests
named in the feature file are the implementation evidence.
