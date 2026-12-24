---
id: "gateway-cloud-box-sleep"
title: "Put a persistent cloud gateway to sleep"
kind: "operation"
status: "implemented"
summary: "Sleep drains the box's gateway, records Stopping, asks the cloud to
  stop the VM, and calls the box asleep only once the VM reads at rest. A wake
  settles an unsettled stop first."
parent: "gateway"
sourceRevision: "88e77dfac41fa6ff8fd7f4ac79947c37929aa8ca"
sources:
  - "crates/nessa-gateway-machines/src/workspaces/application/cloud_boxes/sleep\
    .rs"
  - "crates/nessa-gateway-machines/src/workspaces/application/cloud_boxes/bring\
    _up.rs"
  - "crates/nessa-gateway-machines/src/workspaces/infrastructure/box_setup.rs"
  - "crates/nessa-gateway-machines/src/workspaces/infrastructure/agent37.rs"
  - "crates/nessa-gateway-machines/src/workspaces/infrastructure/boat.rs"
  - "crates/nessa-gateway-machines/src/workspaces/infrastructure/local_box_host\
    .rs"
  - "docs/guides/headless-gateway/nessa-gateway-bootstrap"
  - "crates/nessa-conversation/src/application/service/reading/activity.rs"
  - "crates/nessa-gateway-desk/src/terminal/hub.rs"
  - "crates/nessa-gateway-desk/src/gateway_methods/work.rs"
  - "crates/nessa-server/src/composition/desk_area.rs"
  - "Cargo.lock"
diagramLinks: {}
model:
  spec: tla/services/gateway/CloudBoxSleep.tla
  config: tla/services/gateway/CloudBoxSleep.cfg
  steps:
    Init: Start with a running gateway.
    StartWork: A turn, command or terminal starts on an open gateway.
    EndWork: Running work finishes.
    Drain: The gateway closes admission if idle, or refuses while busy.
    DrainLost: The drain closed admission but its answer was lost.
    Record: Save the Stopping receipt.
    RecordFails: Saving the Stopping receipt fails.
    Request: Ask the cloud to stop the VM.
    Apply: The stop takes effect and the VM stops.
    Die: The stop request passes its deadline without effect.
    Exit: The box gateway's process ends while its VM runs.
    Settle: Read the VM and settle the stop.
    Reopen: The gateway admits work again.
    ReopenLost: The reopen is lost and the gateway stays drained.
    Crash: The box service restarts mid-operation.
    Resume: A Stopping receipt is settled first.
    Wake: A wake saves that the VM may run.
    AskStart: Ask the cloud to start the VM.
    Start: The start takes effect, during the wake or after it.
    Woken: The gateway answers and admits work.
    WakeFails: The wake fails, whether or not the VM started.
    WakeAgain: The person wakes the box again after a wake that failed.
    StartDies: The start passes its deadline without effect.
    FoundAtRest: The sweep reads the VM at rest once no start can take effect.
modelCheck:
  sourceRevision: "88e77dfac41fa6ff8fd7f4ac79947c37929aa8ca"
  checker: tlc-1.7.4
  date: 2026-12-23T18:07:21.416Z
  config: tla/services/gateway/CloudBoxSleep.cfg
  modelDigest: 2205e5d87fc07383025f042f610fb3e77f022aad280ca22f500c365a9208d3d8
  states: 69
  held:
    - TypeOK
    - NoWorkAtStop
    - StopOnlyWhileDrained
    - PhysicalStopBeforeReceipt
    - NoEarlierStopAfterWake
  broke: []
  unchecked: []
---
# Put a persistent cloud gateway to sleep

A cloud box sleeps only once nothing can be cut off by its stop. The box service first drains the gateway inside the box: `server.drain` joins admitted commands, then closes admission and terminal opening only if nothing runs, in the same step that counts. It then saves a Stopping receipt, asks the cloud to stop the VM, and reads the VM's own state until the stop settles. A stop answers once it is asked, not once it is done, so only the VM's state says whether it took effect.

## Current behavior

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Running
    Running --> Running: Drain refused, work runs
    Running --> Drained: Drain closes an idle gateway
    Drained --> Running: Receipt save fails, gateway reopened
    Drained --> Stopping: Stopping receipt saved, stop asked
    Stopping --> Sleeping: VM reads resting or gone
    Stopping --> Running: VM still runs past the deadline, gateway reopened
    Stopping --> Stopping: Anything else, cloud_box_stopping
    Sleeping --> Running: Wake saves that the VM may run, then starts it
    Running --> Sleeping: The sweep reads it at rest, past the deadline of a start
    Sleeping --> Running: The sweep reads it running
~~~

| Step | What happens |
| --- | --- |
| Drain | The box's helper runs `server.drain`. Busy, or any failure to ask, is not drained and nothing changes. A drain whose answer is lost is followed by a reopen. The gateway runs one `server.drain` or `server.reopen` at a time, so that reopen waits for the drain still under way and then undoes it. |
| Stopping receipt | Saved before the stop is asked for, so a restart of the box service finds the stop and settles it before anything wakes the box. |
| Stop | Boat archives the VM and Agent37 stops its instance. An error from the stop call is not trusted either way. |
| Settle | The service reads the VM every 2 seconds. Resting or gone records Sleeping. A VM that carries another key, or none, isn't gone: it counts as running. A VM that is gone is found out by the next wake, which says so. Running past the 3-minute deadline, measured on the monotonic clock from when the stop was asked, records Running and reopens the gateway. Anything else past the deadline leaves Stopping and answers `cloud_box_stopping`. |
| Wake | "May run" is saved, with a fresh time, before the cloud is asked to start the VM, also when an earlier wake already saved it. So a wake that fails halfway leaves a box that says it may run, and that can be put to sleep again. A start whose answer was lost may still take effect, so a failed wake leaves the box recorded as one that may run, even if its VM reads at rest just then. A wake of a Stopping box settles it first, waiting a whole deadline again because a restored receipt has no monotonic start. It never starts a VM whose earlier stop could still take effect. The helper's `status` starts a stopped gateway, or reopens a drained one that kept running. |
| Sweep | The sweep compares each listed box with its VM. A VM that rests is recorded asleep only once the record is older than the 3-minute deadline, so no start is still on its way. A VM that runs while its box says it sleeps, for example one started on the cloud's own site, is recorded as running. Pressing Sleep on a resting VM within that deadline answers `cloud_box_stopping`. |

Only the helper starts the box's gateway, and only when the box service asks it to under the box's lock. So the drain lives in the gateway's memory. A gateway whose process ends while drained stays down until the next wake starts it. The negative control "Start the box gateway again outside the box service" shows what would break if anything else, such as an init system, restarted it.

## Model coverage

The model covers one box, one sleep, and the wakes until one works, through one box service at a time. It includes:

- work starting and ending while the gateway is open
- lost drain answers and lost reopens
- receipt failures
- a stop that takes effect or dies past its deadline
- the gateway process ending
- a wake that fails, and a start that takes effect after that or never
- the sweep recording a box asleep whose VM never started
- box-service restarts mid-operation, resumed from the Stopping receipt

It assumes that a stop or start request does not take effect after its deadline. The deadline is set well past how long Boat and Agent37 take to stop or start a VM. A VM started outside Nessa is not in the model: the next sweep finds it. Deadlock checking is disabled so a run may end after its last event. The rules are safety rules within those bounds.

| Invariant | Holds that |
| --- | --- |
| `NoWorkAtStop` | No work is running when the VM stops. |
| `StopOnlyWhileDrained` | While a stop can still take effect, the gateway admits nothing. |
| `PhysicalStopBeforeReceipt` | The box is recorded asleep only when its VM has stopped. |
| `NoEarlierStopAfterWake` | No earlier stop takes effect after a wake. |

Negative controls (`scripts/state-docs/probes/gateway-host.mjs`) each break the expected rule:

- drain while work runs
- start the box gateway again outside the box service
- wake a box whose stop has not settled
- record sleep when the provider answers
- settle a stop before its deadline
- say that the VM runs only once the wake is over
- record sleep while a start may still take effect

The code is tested in three places:

- the `sleep` tests of `cloud_boxes` cover asleep-only-at-rest, busy refusal, the reopen past the deadline, a wake waiting on an unsettled stop, a lost stop answer, a wake that failed halfway, a VM that never started, and one that started late.
- `drain.rs` covers admission held while drained, a busy refusal, and retirement releasing a drain.
- The terminal hub and `server.drain` socket tests cover terminals and the administrator-only grant.
