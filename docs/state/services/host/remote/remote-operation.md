---
id: host-remote-remote-operation
title: One add or update run
kind: statechart
status: proposed
summary: One nessa host add or update run over ssh probes, waits for a call
  still holding the host's flock, repairs, uploads, stages and activates through
  nessa service, checks health itself, and registers the gateway. A dropped
  connection ends the run; running it again starts over and converges.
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
    node: HealthChecking
    section: Health for the exact version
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
    Probe: nessa service status and identity read the host; the client pins the
      gateway's key, then waits, repairs, skips to health, or goes on to fetch.
    Recheck: The flock is free again and the client probes again.
    Timeout: The client's wait for the flock runs out; the run answers locked.
    LockedAnswer: A call finds the flock held, answers locked, and the client waits.
    Repair: nessa service repair puts the committed current back.
    Fetch: The client downloads and verifies the bundle locally.
    Upload: The client uploads the bundle.
    Stage: nessa service stage stages and reserves the target.
    Activate: nessa service activate answers activated, busy, or rolled back.
    Health: The client checks health inside TLS that verifies the pinned key, and
      the version.
    Mint: nessa service credential mints a credential for the client's key, revoking
      the key's earlier one.
    Register: The client registers the gateway, or refuses identity_changed.
    Rerun: The command runs again after a drop or a wait that ran out.
    Drop: The connection drops during a call, which never started or keeps running
      under the flock.
    ReadDrop: The connection drops during the probe, the upload or the health check.
    Finish: A call that lost its connection finishes, with its effect, and releases
      the flock.
    Other: Someone reinstalls the host with a new identity, or another client rolls
      it back to v1.
modelCheck:
  sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
  checker: tlc-1.7.4
  date: 2026-12-02T20:22:21.348Z
  config: tla/services/host/remote/RemoteOperation.cfg
  modelDigest: 3fb8127d8d923138f861e51c286fe420593980b389b3964e856ebc5783ea9960
  states: 853
  held:
    - TypeOK
    - CallsNeverCollide
    - RegisterAfterHealth
    - CredentialOfIdentity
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
    Probing --> HealthChecking: target already current
    Probing --> Fetching: not current
    Fetching --> Uploading: bundle verified
    Uploading --> Staging
    Staging --> Activating: staged and reserved
    Activating --> HealthChecking: activated
    Activating --> RolledBack: health_failed_rolled_back
    Activating --> Refused: busy
    HealthChecking --> Registering: target answers over TLS with the pinned key
    HealthChecking --> Refused: another key / identity_changed
    HealthChecking --> Refused: another version answers / health_mismatch
    Registering --> Done: credential from the confirmed gateway / register
    Registering --> Refused: credential from another gateway / identity_changed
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
is `nessa service status`, which only reads, with `nessa service identity`,
which reads the gateway's identity key. On `add` the client pins that key; on
`update` it keeps the key it pinned before. When the service is not running
the committed current (the machine rebooted during an activate), the run
calls `repair` and probes again.

When the probe finds the target already current, the run skips upload, stage
and activate and goes straight to its own health check. So a re-run after an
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

## Health for the exact version

After activate, the client checks the gateway itself over its forward, inside
the native pinned TLS that the app always uses for a remote gateway: the
handshake succeeds only against the pinned key, so a gateway with another key
(a reinstalled host) is `identity_changed`, and nothing the client sends
reaches anyone else. The gateway then names its version. Only the target
version counts. Any other version (another client rolled the host back
meanwhile) is `health_mismatch`, and nothing is registered.

## One credential, from the gateway it names

`nessa host add` needs a desktop credential. `nessa service credential --key
<client>` mints one for this client's key and revokes the key's earlier one,
so a credential minted on a connection that then dropped never stays live.
`nessa host update` mints nothing: it keeps the credential the client already
holds, so an update that drops cannot revoke the credential the app uses.

Registering records the pinned key with the credential, and checks that the
credential, newly minted or already held, was minted by the gateway whose
health was just confirmed. A host reinstalled meanwhile has a new key, so the
health check or this one answers `identity_changed`. It is never silently
registered again.

### Example

The person runs `nessa host update box`. Activate is running when the
connection drops; the run says `ssh_failed`. Activate goes on and commits v2.
The person runs the command again while activate still waits for health: the
probe finds the flock held and waits. The flock frees, the probe finds v2
current, the run checks health (v2, inside TLS with the pinned key), keeps its
credential, updates the registration to v2, and says Done.

## What Done means

Done is a receipt as of the health check: this run saw the target committed
as current, in activate's answer or in the probe, and then saw the target
running behind the key it pinned and registered. It does not say the host is
still at that version now: another client can roll it back a moment later.

## Failures and what follows

| Failure | Answer | What follows |
| --- | --- | --- |
| Connection drops | `ssh_failed` | the call finishes on the host; run again |
| A call still holds the flock past the wait | `locked` | run again |
| Work running at the drain | `busy` | run again later, or `--wait` |
| New version unhealthy | `health_failed_rolled_back` | the old version runs as before |
| Another version answers health | `health_mismatch` | nothing registered |
| Host reinstalled | `identity_changed` | remove the host and add it again |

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
| `RegisterAfterHealth` | A registration for the target follows a health check that answered exactly the target. |
| `CredentialOfIdentity` | The pinned key is the identity of the gateway whose health was confirmed, and that gateway minted the registered credential. |
| `IdentityKept` | A host registered for one gateway is never re-registered for another. |
| `OncePerRun` | A run registers at most once. |
| `RegisteredCredentialLive` | While the host keeps its identity, the credential the client holds stays live. |
| `OneLiveCredential` | A dropped mint leaves no second live credential for the client. |
| `DoneAfterCommit` | Done follows a committed current at the target and a health check of it. |
| `Converges` | The operation ends registered, rolled back, or refused for a cause the host or person owns. |

`Converges` holds with fewer faults than runs, when the client keeps going
and every running call finishes (weak fairness on both). Its bound is
precise: a run whose wait for the flock runs out is a fault, like a drop, so
the last run must outwait the call it finds. If the person's wait bound is
shorter than the longest step, every run can time out, and nothing converges
until a run outwaits it.

Seven negative controls each remove one guard and break their rule: a probe
that goes on while a call holds the flock, accepting health from any version,
a health check that does not verify the pinned key, registering without
checking which gateway minted the credential, minting on update, minting
without revoking, and resuming a re-run at the health check. `IdentityKept`
has no control of its own: the pinned-key check and the credential check each
hold it alone.
One more replaces `DoneAfterCommit` with "the host is current now", the
plan's first wording; another client's rollback breaks it, which is why Done
is a receipt. A control for `Converges` (a stage that refuses a version
already staged) breaks it when run with TLC directly; it is not registered,
because the checker service does not read TLC's counterexample for a
progress property.
