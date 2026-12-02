---
id: host-remote-remote-operation
title: One add or update run
kind: statechart
status: proposed
summary: One nessa host add or update run over ssh probes, waits for a call
  still holding the host's flock, repairs, uploads, stages and activates through
  nessa service, checks status, mints, checks the gateway's authenticated ready
  reply, and registers the gateway under its id. A dropped connection ends the
  run; running it again starts over and converges.
parent: host-remote
sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
sources:
  - docs/guides/headless-gateway/README.md
  - docs/guides/headless-gateway/nessa-gateway-bootstrap
diagramLinks:
  Activating: host-remote-host-install
diagramDetails:
  - diagram: 0
    node: Probing
    section: Every run starts from the probe
  - diagram: 0
    node: Waiting
    section: A call that outlived its connection
  - diagram: 0
    node: Activating
    section: Activating
  - diagram: 0
    node: StatusChecking
    section: Status before minting, the ready reply after
  - diagram: 0
    node: ReadyChecking
    section: Status before minting, the ready reply after
  - diagram: 0
    node: Registering
    section: One credential, from the gateway it names
  - diagram: 0
    node: Done
    section: What Done means
model:
  spec: tla/services/host/remote/RemoteOperation.tla
  config: tla/services/host/remote/RemoteOperation.cfg
  steps:
    Init: A fresh host and nothing registered, or v1 running and registered with its
      credential.
    Probe: nessa service status reads the host; the client pins the gateway id (from
      status on add, from the registry on update), then waits, repairs, skips to
      the status check, or goes on to fetch.
    Recheck: The flock is free again and the client probes again.
    Timeout: The client's wait for the flock runs out; the run answers locked.
    LockedAnswer: A call finds the flock held, answers locked, and the client waits.
    Repair: nessa service repair puts the committed current back.
    Fetch: The client downloads and verifies the bundle locally.
    Upload: The client uploads the bundle.
    Stage: nessa service stage stages and reserves the target.
    Activate: nessa service activate answers activated, busy, or rolled back.
    StatusCheck: nessa service status gives the running version and gateway id; the
      client checks both before any credential.
    Mint: nessa service credential, naming the pinned gateway, mints a credential
      for the client's key and revokes the key's earlier one, or refuses
      identity_changed.
    Keeps: An update keeps the credential it already holds.
    Ready: Through the listener, the gateway's authenticated ready reply names its
      id and version; the client checks both.
    Register: The client registers the gateway under the pinned id.
    Rerun: The command runs again after a drop or a wait that ran out.
    Drop: The connection drops during a call, which never started or keeps running
      under the flock.
    ReadDrop: The connection drops during the probe, the upload, the status check or
      the ready check.
    Finish: A call that lost its connection finishes, with its effect, and releases
      the flock.
    Other: Someone reinstalls the host with a new identity, or another client rolls
      it back to v1.
modelCheck:
  sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
  checker: tlc-1.7.4
  date: 2026-12-02T20:49:38.740Z
  config: tla/services/host/remote/RemoteOperation.cfg
  modelDigest: 030c0234a938873fcc4613ac9e9c1120f3f05ec7d10e00235bc98ff88610c982
  states: 900
  held:
    - TypeOK
    - CallsNeverCollide
    - RegisterAfterHealth
    - CredentialOfIdentity
    - MintOnPinned
    - IdentityKept
    - OncePerRun
    - RegisteredCredentialLive
    - OneLiveCredential
    - DoneAfterCommit
    - Converges
  broke: []
  unchecked: []
---
# One add or update run

`nessa host add <ssh-name>` installs a gateway on a host the person reaches
with ssh and registers it with the app. `nessa host update <ssh-name>` moves
it to a new version. Both are one run of this chart. Each remote step is one
call to [`nessa service`](host-install.md) on the host, which takes the host's
flock and has one effect.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Probing
    Probing --> Waiting: a call holds the flock
    Waiting --> Probing: flock free
    Waiting --> Refused: wait ran out / locked
    Probing --> Repairing: service not at committed current
    Repairing --> Probing: repaired
    Probing --> StatusChecking: target already current
    Probing --> Fetching: not current
    Fetching --> Uploading: bundle verified
    Uploading --> Staging
    Staging --> Activating: staged and reserved
    Activating --> StatusChecking: activated
    Activating --> RolledBack: health_failed_rolled_back
    Activating --> Refused: busy
    StatusChecking --> Registering: pinned id runs the target
    StatusChecking --> Refused: another id / identity_changed
    StatusChecking --> Refused: another version / health_mismatch
    Registering --> ReadyChecking: minted (add) or kept (update)
    Registering --> Refused: mint finds another gateway / identity_changed
    ReadyChecking --> Registering: pinned id at the target accepts the credential
    ReadyChecking --> Refused: credential not held / credential_rejected
    ReadyChecking --> Refused: another id / identity_changed, another version / health_mismatch
    Registering --> Done: registered under the pinned id
    Staging --> Refused: connection dropped / ssh_failed
    Activating --> Refused: connection dropped / ssh_failed
    Refused --> Probing: run again after ssh_failed or locked
    Done --> [*]
    RolledBack --> [*]
~~~

The plan's `Draining` state is not a client step: the drain happens inside
`activate`, under the host's flock (see
[the drain belongs to activate](host-install.md#the-drain-belongs-to-activate)).
A busy gateway is activate's `busy` answer.

## Every run starts from the probe

Any step can lose its connection. The run then ends with `ssh_failed`, and the
next run starts again at the probe, never at the step that dropped. The probe
is `nessa service status`, which only reads. It names the gateway id. On `add`
the client pins that id; on `update` it keeps the id its registry already
holds. The pin is that id in the registry, not a key. When the service is not
running the committed current (the machine rebooted during an activate), the run
calls `repair` and probes again.

When the probe finds the target already current, the run skips upload, stage
and activate and goes straight to the status check. So a re-run after an
activate whose answer was lost does not drain and restart the gateway again,
and `nessa host add` on a host already added only reports it. stage is also
idempotent.

## A call that outlived its connection

A dropped connection does not end a `nessa service` call: it finishes its
step under the flock and writes its receipt. So a re-run's probe can find the
flock still held. The client then waits, up to a bound, and probes again
once the flock is free; when the bound runs out first the run answers
`locked` and can be run again. A call sent while the flock is held anyway is
answered `locked` and the client waits the same way.

## Activating

One call: drain, back up the store, swap, restart, wait for the host's own
gateway, then commit or roll back code and data. The answer is `activated`,
`busy` (work running, nothing changed), or `health_failed_rolled_back` (the
old version runs again on its own store, exactly as before).

## Status before minting, the ready reply after

After activate, before any credential exists, the client runs `nessa service
status` over ssh (R30). It gives the running version and the gateway id.
Another id than the pin is `identity_changed` (a reinstalled host); another
version is `health_mismatch` (another client rolled the host back meanwhile).
Nothing is minted for a gateway that fails this.

Then, with the credential, the client opens the gateway's listener through
its forward and reads the authenticated ready reply, which again names the
gateway id and version. A credential the gateway does not hold is
`credential_rejected`; another id is `identity_changed`; another version is
`health_mismatch`. This reply replaces a health check over pinned TLS: the
credential proves the client to the gateway, and the reply shows the gateway
is the pinned one at the target at this moment, not only at the status check.

## One credential, from the gateway it names

`nessa host add` needs a desktop credential. `nessa service credential --key
<client> --gateway <id>` mints one for this client's key and revokes the
key's earlier one, so a credential minted on a connection that then dropped
never stays live. The call names the pinned id and the host checks it under
its flock, refusing `identity_changed`: the status check came earlier, and a
reinstall can fall in between. `nessa host update` mints nothing: it keeps
the credential the client already holds, so an update that drops cannot
revoke the credential the app uses.

Registering records the gateway under the pinned id, with the credential the
ready reply accepted. A host reinstalled meanwhile has a new id and none of
the old credentials, so it is never silently registered again.

On a desktop-managed host, `nessa host add` registers the desktop's gateway
the same way, and never edits the desktop's config.

### Example

The person runs `nessa host update box`. Activate is running when the
connection drops; the run says `ssh_failed`. Activate goes on and commits v2.
The person runs the command again while activate still waits for health: the
probe finds the flock held and waits. The flock frees, the probe finds v2
current, status shows the pinned id running v2, the run keeps its credential,
the gateway's ready reply through the listener names the pinned id at v2, the
run updates the registration to v2, and says Done.

## What Done means

Done is a receipt as of the ready reply: this run saw the target committed
as current, in activate's answer or in the probe, and then the pinned
gateway, holding the credential, answered ready at the target. It does not say the host is
still at that version now: another client can roll it back a moment later.

## Failures and what follows

| Failure | Answer | What follows |
| --- | --- | --- |
| Connection drops | `ssh_failed` | the call finishes on the host; run again |
| A call still holds the flock past the wait | `locked` | run again |
| Work running at the drain | `busy` | run again later, or `--wait` |
| New version unhealthy | `health_failed_rolled_back` | the old version runs as before |
| Another version in status or the ready reply | `health_mismatch` | nothing registered |
| Host reinstalled before the mint or the ready reply | `identity_changed` | remove the host and add it again |
| Host reinstalled after the mint | `credential_rejected` | remove the host and add it again |

## What the model checks

[RemoteOperation.tla](../../../tla/services/host/remote/RemoteOperation.tla)
models the host as an abstraction of
[HostInstall](../../../tla/services/host/remote/HostInstall.tla): one effect
per call under the flock, a dropped call that may finish later, a version
that may run uncommitted after a reboot, and a repair. It allows three runs,
two faults (drops or wait timeouts), and one act by someone else: a reinstall
or another client's rollback. Fetch and upload refusals that never touch the
host, `shared_home`, registering a desktop-managed gateway already on the
host (`desktop_gateway_present`), and the prerequisite refusals at add
(`forwarding_disabled`, `linger_disabled`, which come before any change) are
left out.

| Rule | What it means |
| --- | --- |
| `CallsNeverCollide` | A call is sent only when no earlier call holds the flock. |
| `RegisterAfterHealth` | A registration for the target follows a ready reply that answered exactly the target. |
| `CredentialOfIdentity` | The pinned id is the gateway whose ready reply was confirmed, and that gateway minted the registered credential. |
| `MintOnPinned` | Nothing is minted on a gateway other than the pinned one. |
| `IdentityKept` | A host registered for one gateway is never re-registered for another. |
| `OncePerRun` | A run registers at most once. |
| `RegisteredCredentialLive` | While the host keeps its identity, the credential the client holds stays live. |
| `OneLiveCredential` | A dropped mint leaves no second live credential for the client. |
| `DoneAfterCommit` | Done follows a committed current at the target and a ready reply from it. |
| `Converges` | The operation ends registered, rolled back, or refused for a cause the host or person owns. |

`Converges` holds with fewer faults than runs, when the client keeps going
and every running call finishes (weak fairness on both). Its bound is
precise: a run whose wait for the flock runs out is a fault, like a drop, so
the last run must outwait the call it finds. If the person's wait bound is
shorter than the longest step, every run can time out, and nothing converges
until a run outwaits it.

Several rules hold by construction, from a guard on one step. Each has a
control that removes the guard, except two, said below:

| Rule | Held by | Control |
| --- | --- | --- |
| `CallsNeverCollide` | the probe waits while the flock is held | a probe that goes on |
| `MintOnPinned` | the mint call names the pinned id and the host checks it | minting on the status check alone |
| `OncePerRun` | register ends the run | none: no other step registers |
| `IdentityKept` | the ready reply authenticates with the held credential | none: with the pin taken from status instead of the registry, a reinstalled gateway still rejects the update's credential, so this check alone holds it |

Eight negative controls each remove one guard and break their rule: a probe
that goes on while a call holds the flock, accepting a ready reply of any
version, minting on the status check alone (a reinstall between status and
the mint), checking the gateway id neither at the mint nor in the ready reply,
minting on update, minting without revoking, resuming a re-run at the status
check, and replacing `DoneAfterCommit` with "the host is current now", the
plan's first wording; another client's rollback breaks it, which is why Done
is a receipt. A control for `Converges` (a stage that refuses a version
already staged) breaks it when run with TLC directly; it is not registered,
because the checker service does not read TLC's counterexample for a
progress property.
