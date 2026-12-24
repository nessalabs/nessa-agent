---
id: host-remote-remote-operation
title: One add or update run
kind: statechart
status: implemented
summary: One nessa host add or update run over ssh probes, waits for a call
  still holding the host's flock, repairs, uploads, stages and activates through
  nessa service, checks status, mints, checks the gateway's authenticated ready
  reply, and registers the gateway under its id. A dropped connection ends the
  run; running it again starts over and converges.
parent: host-remote
sourceRevision: "6245508a39a74f03f86dae1a1765c01cb307ce5f"
sources:
  - crates/nessa-host-core/src/client/operation.rs
  - crates/nessa-gateway-desk/src/host_client/application/run.rs
  - crates/nessa-gateway-desk/src/host_client/application/commands.rs
  - crates/nessa-gateway-desk/src/host_client/infrastructure/ssh_link.rs
  - crates/nessa-gateway-machines/src/remote_gateways/application/service.rs
  - crates/nessa-ssh-forward/src/infrastructure/master.rs
  - crates/nessa-host-core/tests/client/operation.rs
  - verification/eval/desktop/stories/remote-host.ts
  - verification/eval/desktop/stories/remote-ssh-host.ts
diagramLinks:
  Activating: host-remote-host-install
diagramDetails:
  - diagram: 0
    node: Probing
    section: Every run starts from the probe
  - diagram: 0
    node: Claiming
    section: One host, many names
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
    Probe: nessa service status reads the host and the client pins its gateway id,
      refuses another than the registered one, then claims, waits, repairs,
      skips ahead, or fetches.
    Claim: The client takes the laptop's lock for the pinned id and reads its
      registrations; one for the same id under another name is alreadyAdded.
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
      wrong_gateway.
    Keeps: A run uses its registered or minted credential to check the current build.
    Ready: Through the CLI's forward to the host gateway's socket, the client sends
      its credential, then the gateway's ready reply names its id and version;
      the client checks both.
    Register: The client registers the gateway under the pinned id through the
      laptop gateway's remoteGateways.add.
    Rerun: The command runs again after a drop or a wait that ran out.
    Drop: The connection drops during a call, which never started or keeps running
      under the flock.
    ReadDrop: The connection drops during the probe, the upload, the status check or
      the ready check.
    Finish: A dropped call, reinstall, or rebuild takes effect and releases the flock.
    Other: Another actor takes the flock to reinstall or rebuild the host, or rolls
      it back to v1.
    OtherAlias: This laptop adds the same host under another ssh name, while this
      run does not hold the claim.
modelCheck:
  sourceRevision: "6245508a39a74f03f86dae1a1765c01cb307ce5f"
  checker: tlc-1.7.4
  date: 2026-12-06T09:06:59.809Z
  config: tla/services/host/remote/RemoteOperation.cfg
  modelDigest: 351ed973ae901ccc53a3359c423771aea4878aa478be65617e408de9c0e54586
  states: 1541
  held:
    - TypeOK
    - CallsNeverCollide
    - RegisterAfterHealth
    - CredentialOfIdentity
    - MintOnPinned
    - CredentialStaysHome
    - IdentityKept
    - OncePerRun
    - RegisteredCredentialLive
    - OneLiveCredential
    - OtherRegistrationLive
    - OneRegistrationPerGateway
    - ChangesOnlyRegistered
    - DoneAfterCommit
    - Converges
  broke: []
  unchecked: []
---
# One add or update run

`nessa host add <ssh-name>` installs a gateway on a host the person reaches
with ssh and registers it with the laptop's own gateway, which the app reads. `nessa host update <ssh-name>` moves
it to a new version. Both are one run of this chart. Each remote step is one
call to [`nessa service`](host-install.md) on the host, which takes the host's
flock and has one effect.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Probing
    Probing --> Claiming: a name not yet added, pinned id not claimed
    Claiming --> Refused: id already added under another name / alreadyAdded
    StatusChecking --> Claiming: a fresh host's id, first seen here
    Probing --> Waiting: a call holds the flock
    Registering --> Waiting: flock held / locked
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
    StatusChecking --> Refused: another id / wrong_gateway
    StatusChecking --> Refused: another version / health_mismatch
    Registering --> ReadyChecking: minted (add) or kept (update)
    Registering --> Refused: mint finds another gateway / wrong_gateway
    ReadyChecking --> Registering: pinned id at the target accepts the credential
    ReadyChecking --> Refused: credential not held / authRefused
    ReadyChecking --> Refused: another id / wrong_gateway, another version / health_mismatch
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
is `nessa service status`, which only reads. It names the gateway id, and the
client pins it. On `update` it must be the id the registry holds: another id,
or no install at all, is `wrong_gateway` before anything on the host is
repaired, uploaded, staged or activated. The pin is that id in the registry,
not a key. When the service is not
running the committed current (the machine rebooted during an activate), the run
calls `repair` and probes again.

When the probe finds the target already current, the run skips upload, stage
and activate and goes straight to the status check. So a re-run after an
activate whose answer was lost does not drain and restart the gateway again,
and `nessa host add` on a host already added only reports it. stage is also
idempotent.

## One host, many names

The laptop knows a host by its gateway id, never by the ssh name: two names
in `~/.ssh/config` can reach one machine. Every run on a laptop mints for the
laptop's one client key, and a mint revokes that key's earlier credential. So
`nessa host add box-alt` on a host already added as `box` would revoke the
credential `box` holds, and then `remoteGateways.add` would refuse the duplicate id,
leaving `box` with a dead credential.

A run of a name not yet added therefore claims the pinned id before it
changes anything: on the probe when the host already has a gateway, or at the
status check for a fresh install, whose id first exists after activate. The
claim takes the laptop's lock for that id (`~/.nessa/s/gateway-<id>.lock`),
held to the end of the run, and then reads the laptop's registrations. One
for the same id under another name is `already_added`, and nothing on the
host changed. Holding the lock means a second name's run cannot read the
registrations between this run's read and its register. A new probe that
finds another id claims again. An update needs no claim: its own
registration already holds the id, so any other name's claim finds it.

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
Another id than the pin is `wrong_gateway` (a reinstalled host); another
version is `health_mismatch` (another client rolled the host back meanwhile).
Nothing is minted for a gateway that fails this.

Then, with the credential, the CLI connects through its own forward (R38,
R44: a temporary ssh master it holds for the life of the command, from the
same `nessa-ssh-forward` module the app uses, with its own local socket name
and ready only after a test connect through it). The forward targets the
host gateway's unix socket in a 0700 directory (R34), at the path the
gateway published and `nessa service status` reported (R42), never a TCP
port on the host's loopback, which every user there shares. The client sends the credential first and only then reads
the ready reply, so the id check cannot protect the credential: only an
endpoint nobody else can bind does. The model has this as `Peers`, the one
peer the forward can reach.

The ready reply names the gateway id and version. Credential first, then id
(R37): a credential the gateway does not hold is `authRefused` (a reinstalled
host); another id is `wrong_gateway`; another version is `health_mismatch`.
This replaces a health check over pinned TLS, and shows the gateway is the
pinned one at the target at this moment, not only at the status check.

## One credential, from the gateway it names

`nessa host add` needs a desktop credential. `nessa service credential --client
<client> --gateway <id>` mints one through `credentials.issueForWindow` on the
host's catalogue-owner principal (`surface:nessa-panel` when provisioned, else
the owner) — the same principal `nessa host open` signs a browser in as, so both
list the same chats — with a credential id carrying the client key
(`host-client:<client>:<uuid>`), and revokes that client key's earlier
credentials (including any legacy `host-client:<client>` principal credential),
so a credential minted on a connection that then dropped never stays live. The
call names the pinned id and the host checks it under its flock, refusing
`wrong_gateway`: the status check came earlier, and a reinstall can fall in
between. `nessa host update` mints nothing: it keeps the credential the client
already holds, so an update that drops cannot revoke the credential the app
uses.

Registering writes the gateway, under the pinned id and with the credential
the ready reply accepted, through the laptop gateway's `remoteGateways.add` (R41).
The laptop gateway keeps remote gateways and their credentials in its vault,
as it does for Cloud Boxes; the app binds its listeners from `remoteGateways.list`,
and the CLI never writes to the app directly. A host reinstalled meanwhile has a new id and none of
the old credentials, so it is never silently registered again.

On a desktop-managed host `nessa host add` refuses `desktop_managed` for
now: `nessa service credential` mints only on a host it installed, and the
desktop app updates itself. A gateway that published no socket in its
`run/listen.json` is refused `desktop_gateway_no_socket`.

### Example

The person runs `nessa host update box`. Activate is running when the
connection drops; the run says `ssh_failed`. Activate goes on and commits v2.
The person runs the command again while activate still waits for health: the
probe finds the flock held and waits. The flock frees, the probe finds v2
current, status shows the pinned id running v2, the run keeps its credential,
the gateway's ready reply through the CLI's forward names the pinned id at v2, the
run updates the registration to v2, and says Done.

## As built

The reducer is `nessa_host_core::client::Operation`, in a crate with no I/O
dependencies: `next()` names the one step
to take and `apply(event)` moves the run, refusing an event its phase does not
expect. `host_client::application::install` takes each step through a port
(`HostLink`, `Bundles`, `GatewayCheck`, `Registry`, `Waits`), so the tests
replace every one. `crates/nessa-host-core/tests/client/operation.rs` replays the model's host
against the reducer with 20,000 seeded random runs (drops, locks, finishes
after a drop, reinstalls, rollbacks by another client) and checks the
invariants after every step, including another name of this laptop adding
the same host; its negative controls, a reducer that probes on while the
flock is held and one that never claims, break it.

What a gateway minted, the build it was expected to run and its ready reply
live inside that gateway's pin, and the ready reply inside the build it
confirmed, so a probe that pins another gateway, or a status read that names
another build, drops them. Without that, a host reinstalled while the run waited on
its flock to register got the old gateway's credential registered under the
new id. Both the model and the exhaustive reducer check now cover that sequence
([design/features/host/update-run.md](../../../../../design/features/host/update-run.md)).

- Before the run starts, `HostLink::platform` reads the host's `uname` and
  glibc with the same script, and `Platform::bundle_target` picks the bundle
  (`linux-x86_64` or `linux-aarch64`), a pure function the reducer never
  sees; an unknown machine refuses `unsupported_platform` with nothing
  uploaded. The fetch step checks the fresh probe against that bundle again.
  `Bundles` prefers the set the app carries (`../host-bundles/` beside the
  canonical executable) over the release download; both are checked against
  the updater key and the app's version.
- The probe is one `sh -s` script: it prints the host's `uname` and glibc, then
  runs the installed `nessa service status` (or any staged version's, when
  `current` is missing). `status` reports `locked`, read from `/proc/locks`
  without taking the flock, so the run waits instead of colliding.
- Stage and activate run on the installed `nessa` when there is one, so a new
  build that cannot start is caught by the old one's health check and rolled
  back. Only a first install runs the uploaded bundle's own `nessa`.
- A name not yet added claims the pinned gateway id (see
  [One host, many names](#one-host-many-names)); the claim is the laptop's
  lock `~/.nessa/s/gateway-<id>.lock` and a read of `remoteGateways.list`.
- One run per ssh name on a laptop: `nessa host add|update|remove` holds
  `~/.nessa/s/host-<alias>.lock` for the whole run and refuses `locked` when
  another holds it. Two runs from one laptop share its client key, so one's
  mint would revoke the credential the other is about to register. Runs from
  two laptops have their own keys and are kept apart by the host's flock.
- Each run uploads into its own directory under `~/.nessa/host/uploads` and
  removes it when it ends; `prune` removes only upload directories a day old,
  so it never takes one another run is still uploading or staging from.
- Every argument sent to the host is single-quoted inside an `sh -s` script on
  stdin; each `nessa service` call has a fresh nonce and its receipt is read
  only under that nonce.
- The forward is a private master (`nessa-ssh-forward`) with its sockets in
  `~/.nessa/s` (0700), a loopback listener this command holds, joined to the
  master's local socket, and proven with `GET /health` through it before the
  ready check. A refusal sshd reports per channel (`administratively
  prohibited`) is `forwarding_disabled`.
- One rule for every command: an ssh name is only a way to reach a host, and
  a registered host is the gateway id it was registered with. Before any
  command changes a registered host, or hands out a way into it, its probe must
  show that id; otherwise it refuses `wrong_gateway` and changes nothing. In
  `add` and `update` this is the reducer's probe (`ChangesOnlyRegistered`);
  `remove --uninstall` and `open` share one check (`reaches_registered`) before
  their first host call. Where the host can also check under its flock, the
  call names the id: `credential --gateway` and `uninstall --gateway`. Stage,
  activate and repair run on the host's installed `nessa`, which may be an
  older build than the CLI, so they take no new flag and rely on the probe.
- `nessa host open` uses the same forward, mints a login code with `nessa
  service login-code`, hands the browser a 0600 redirect page (never the code
  on a command line), and on Ctrl-C closes the forward before `nessa service
  revoke` revokes the browser credential the code would issue.

## Module map

~~~text
nessa-server composition/host_command.rs   (one `nessa host` command)
   |  owns: ~/.nessa/s (0700), the host-<alias>.lock run lock, the SshHostLink,
   |        and the laptop gateway connection, all dropped when the command ends;
   |        LaptopRegistry in host_registry.rs makes the remoteGateways.* calls
   v
nessa-gateway-desk host_client
   (the gateway's cli/entrypoint/host.rs reads the arguments -> HostInvocation)
   application    install / host_status / remove_host / open_host, ports only
   domain         Operation (this chart), Cause, Platform, GatewayId
   infrastructure SshHostLink (sh -s steps, nonces, uploads, discard),
                  GatewayClaims (gateway-<id>.lock, held by the run until it
                  ends), bundles, ready, browser
   |
   |-- ssh ------> nessa-ssh-forward   Master (the private ssh master: started by
   |                                   open, ended by close or drop, which also
   |                                   ends its forwards) and JoinedListener (the
   |                                   loopback port; each connection is dropped
   |                                   when its copy ends, all on close)
   |
   '-- remoteGateways.* -> nessa-gateway-machines remote_gateways
                    domain RemoteList: the one owner of registrations, keyed
                    by gateway id; the vault store maps it to its stored shape;
                    every change has an audit record; the list never carries a
                    credential
~~~

Arrows are calls. The registry is published only through `remoteGateways.add` and
`remoteGateways.remove`, after the ready check (add) or the uninstall (remove).
Source files carry no prose comments (CODING_STANDARDS, Source comments), so
this map is the module map for `host_client`, `remote_gateways` and
`nessa-ssh-forward`.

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
| Host reinstalled before the mint or the ready reply | `wrong_gateway` | remove the host and add it again |
| Host reinstalled after the mint | `authRefused` | remove the host and add it again |
| ssh would ask for a password, passphrase or host key | `needs_interactive_auth` | run `ssh <host>` once in a terminal; nothing retries |
| sshd refuses socket forwarding | `forwarding_disabled` | allow `AllowStreamLocalForwarding` on the host |
| The host is not Linux x86_64 or aarch64, or its glibc is older than the bundle's | `unsupported_platform` | nothing is uploaded |
| The host runs a newer version than the one asked for, without `--version` | `downgrade` | name the version to go back |
| The host is already added under another ssh name | `already_added` | use that name; nothing on the host changed |
| `remove --uninstall` or `open` reaches a host with another gateway id | `wrong_gateway` | nothing on the host changed and the registration is kept |
| Another run on this laptop holds the host's gateway claim | `locked` | run again when it ends |

## What the model checks

[RemoteOperation.tla](../../../tla/services/host/remote/RemoteOperation.tla)
models the host as an abstraction of
[HostInstall](../../../tla/services/host/remote/HostInstall.tla): one effect
per call under the flock, a dropped call that may finish later, a version
that may run uncommitted after a reboot, and a repair. The catalog check allows two runs,
one fault (a drop or wait timeout), and one act by someone else: a reinstall,
a same-gateway rebuild,
another client's rollback, or this laptop adding the same host under another
ssh name. Fetch and upload refusals that never touch the
host, `shared_home`, registering a desktop-managed gateway already on the
host (`desktop_gateway_present`), and the prerequisite refusals at add
(`forwarding_disabled`, which also covers `AllowStreamLocalForwarding no`
since the forward targets a unix socket, and `linger_disabled`, which come
before any change) are left out. The catalog bounds keep the model below the
checker’s 2,000-state limit. TLC can also run the same rules directly with
`MaxRuns = 3` and `Faults = 2` to check two successive interruptions.

| Rule | What it means |
| --- | --- |
| `CallsNeverCollide` | A client call never overlaps a call that survived that client's dropped connection. |
| `RegisterAfterHealth` | A registration for the target follows a ready reply that answered exactly the target. |
| `CredentialOfIdentity` | The pinned id is the gateway whose ready reply was confirmed, and that gateway minted the registered credential. |
| `MintOnPinned` | The client never holds a credential minted by a gateway other than the one it pinned. |
| `CredentialStaysHome` | The credential is only ever sent to the gateway that owns the namespace. |
| `IdentityKept` | A host registered for one gateway is never re-registered for another. |
| `OncePerRun` | A run registers at most once. |
| `RegisteredCredentialLive` | While the host keeps its identity, the credential the client holds stays live. |
| `OneLiveCredential` | A dropped mint leaves no second live credential for the client. |
| `OtherRegistrationLive` | A run never revokes the credential the laptop holds for the same host under another name. |
| `OneRegistrationPerGateway` | The laptop holds at most one registration for a gateway id. |
| `ChangesOnlyRegistered` | A registered host is changed only after this run's probe saw the registered gateway on it. |
| `DoneAfterCommit` | Done follows a committed current at the target and a ready reply for the build named by the last status check. |
| `Converges` | The operation ends registered, rolled back, or refused for a cause the host or person owns. |

`Converges` holds with fewer faults than runs, when the client keeps going
and every running call finishes (weak fairness on both). Its bound is
precise: a run whose wait for the flock runs out is a fault, like a drop, so
the last run must outwait the call it finds. If the person's wait bound is
shorter than the longest step, every run can time out, and nothing converges
until a run outwaits it.

Several rules hold by construction, from a guard on one step or a fixed
endpoint. Each has a control that removes it, except two, said below:

| Rule | Held by | Control |
| --- | --- | --- |
| `CallsNeverCollide` | the probe waits while the flock is held | a probe that goes on |
| `MintOnPinned` | the mint call names the pinned id and the host checks it | minting on the status check alone |
| `CredentialStaysHome` | the forward targets the owned socket | forwarding to a port on the host's shared loopback |
| `OtherRegistrationLive` | the claim reads the laptop's registrations while it holds the gateway's lock | minting without the read; reading without the lock |
| `OncePerRun` | register ends the run | none: no other step registers |
| `IdentityKept` | the ready reply authenticates with the held credential | none: with the pin taken from status instead of the registry, a reinstalled gateway still rejects the update's credential, so this check alone holds it |

Two controls preserve a stale ready reply across a changed identity or build.
The first breaks `CredentialOfIdentity` and the second breaks `DoneAfterCommit`.
Twelve further controls break their rules: a probe
that goes on while a call holds the flock, accepting a ready reply of any
version, minting on the status check alone (a reinstall between status and
the mint), checking the gateway id neither at the mint nor in the ready reply,
forwarding the ready check to a loopback port, minting on update, minting without revoking, resuming a re-run at the status
check, minting for a name not yet added without reading the laptop's other
registrations, reading them without holding the gateway's lock to the end of
the run, updating a registered host without checking the probe's gateway
id, and replacing `DoneAfterCommit` with "the host is current now", the
plan's first wording; another client's rollback breaks it, which is why Done
is a receipt. A control for `Converges` (a stage that refuses a version
already staged) breaks it when run with TLC directly; it is not registered,
because the checker service does not read TLC's counterexample for a
progress property.
