---
id: desktop-ssh-forward
title: Keep an SSH forward for an SSH gateway
kind: statechart
status: implemented
summary: The app holds a loopback listener per SSH gateway until the gateway is
  removed and joins each connection to a socket that one private ssh master
  forwards to the gateway's unix socket on the host. Both ends are sockets only
  we or the gateway can bind, so the credential, sent before the ready reply,
  reaches only the gateway.
parent: desktop-workspace
sourceRevision: "8d5c482a3809644a51729d2e1d67fbd02d8590d2"
sources:
  - crates/nessa-ssh-forward/src/domain/owner.rs
  - crates/nessa-ssh-forward/tests/domain/owner.rs
  - crates/nessa-ssh-forward/src/infrastructure/forward.rs
  - crates/nessa-ssh-forward/src/infrastructure/join.rs
  - crates/nessa-ssh-forward/src/infrastructure/master.rs
  - src-tauri/src/ssh_hosts/mod.rs
  - src-tauri/src/ssh_hosts/infrastructure/process.rs
  - src/desktop/workspace/application/ssh-hosts.ts
  - src/desktop/workspace/model/ssh-hosts.ts
  - src/desktop/workspace/application/gateway-registry.ts
  - src/desktop/workspace/adapters/gateway/gateway-registry-adapter.ts
  - src/desktop/workspace/model/gateway-entry.ts
  - src/desktop/devices/ui/ssh-hosts.tsx
  - verification/eval/desktop/stories/remote-host.ts
  - verification/eval/desktop/stories/remote-ssh-host.ts
  - crates/nessa-gateway/src/product/socket.rs
  - docs/design/auth/tunnel.md
diagramLinks:
  Entry: desktop-gateway-entry
diagramDetails:
  - diagram: 0
    node: Starting
    section: The master
  - diagram: 0
    node: Up
    section: Connections
  - diagram: 0
    node: Lost
    section: Waiting for an exit before spawning again
  - diagram: 0
    node: Backoff
    section: How an exit is read
  - diagram: 0
    node: NeedsAuth
    section: How an exit is read
  - diagram: 0
    node: Unreachable
    section: How an exit is read
  - diagram: 0
    node: Removing
    section: Remove
  - diagram: 0
    node: Entry
    section: Credential first, then the id
model:
  spec: tla/services/desktop/workspace/SshForward.tla
  config: tla/services/desktop/workspace/SshForward.cfg
  steps:
    Init: The gateway is registered and running on the host; the app holds its
      listener and no master runs yet.
    Start: The gateway was just added, or a connection waits, and the first master
      generation is spawned.
    Respawn: The backoff wait ends and the next generation is spawned.
    StartTimeout: A master that did not report ready in time is asked to stop.
    Remove: The person removes the gateway; the listener is unbound, every
      connection closes, and a live master is asked to stop.
    PersonRetries: The person fixed what stopped the master and presses Retry.
    Handle: A ready notice, or an exit read as needing interactive auth or as
      anything else, reaches the owner.
    World: A master is ready after a test connect or exits, another owner binds a
      socket, a laptop program takes a free port, or the host's gateway stops,
      loses its port, or restarts.
    Connect: The app opens a connection; it is joined through the master to the
      target on the host and sends the credential.
    Reply: The peer answers the credential, then the ready reply names its id.
modelCheck:
  sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
  checker: tlc-1.7.4
  date: 2026-12-02T21:26:15.377Z
  config: tla/services/desktop/workspace/SshForward.cfg
  modelDigest: e4c2020f3fac4592d4bf5fc93a24ff2e87ffcce09aefeeb0922f6fd6d6438f58
  states: 699
  held:
    - TypeOK
    - CredentialStaysHome
    - PortHeld
    - UpMeansReachable
    - OneMaster
    - DownMeansDown
    - UpIsCurrent
    - RemoveEndsAll
    - NoRetryWhileStopped
    - RefusalIsReal
    - RefusalHolds
  broke: []
  unchecked: []
---
# Keep an SSH forward for an SSH gateway

A gateway added with `nessa host add <ssh-name>` runs on another machine. This page is the design for the path from the app to it. Trust in that path depends on who can bind the socket at **each** end, because the app sends its bearer credential (`connection.authenticate`) before the gateway's ready reply arrives (`serve_session` in `crates/nessa-gateway/src/product/socket.rs`). By the time the app reads the gateway's id, the secret is already wherever the bytes went. So every hop must end at a socket only the app or the gateway can bind.

The path is: the app → the app's TCP listener, held while the gateway is registered → `local.sock`, in a 0700 directory the app owns → one ssh master → `gateway.sock`, in a 0700 directory on the host → the gateway.

- **Laptop end.** The laptop's own gateway owns the registered remote gateways and their credentials, in its vault, as it does for Cloud Boxes (`remoteGateways.list`, `remoteGateways.add`, `remoteGateways.remove`, `remoteGateways.getCredential`). The Tauri host reads that list and binds one listener per SSH gateway: `127.0.0.1:<p>` (its last port when free), held until the gateway is removed. The app's connections carry the bearer like any client. It joins each accepted connection to `<local.sock>` with `copy_bidirectional`, as `src-tauri/src/preview_forward.rs` does. `<local.sock>` and the master's `<ctl>` sit in a short 0700 directory the app made (`~/.nessa/s/`, under macOS's 104-byte limit for socket paths). Their names hash the owner kind, pid, gateway id and generation, so the CLI's master, whose `StreamLocalBindUnlink` would otherwise unlink the app's socket, never shares a name with it.
- **Host end.** The gateway listens on `<namespace>/gateway.sock` under `NESSA_SOCKET_DIR` (`%t/nessa`), in a 0700 directory, beside its loopback TCP listeners, which stay for `nessa mcp`, agents and other host-local clients. It publishes the socket path and port it bound, and `nessa service status` reports them. The forward targets only the socket. Every user on the host shares its loopback, so while the gateway is down, for example during `host update`, another user could bind its TCP port. Nobody else can bind the socket.
- **One ssh per host.** One private master carries every connection: `ssh -M -N -S <ctl> -o ControlPersist=no -o BatchMode=yes -o ExitOnForwardFailure=yes -o StreamLocalBindUnlink=yes -L <local.sock>:<gateway.sock> -- <alias>`, spawned with the login shell's `PATH`. No ssh runs per connection.

One Rust module, the `nessa-ssh-forward` crate, owns all this and is used by both the Tauri host and the CLI. The CLI starts its own temporary master for the life of a command; `host add` checks the ready reply through it. `nessa host add` opens a real channel: sshd refuses a stream-local forward per channel, not at bind, so `administratively prohibited` there is `forwarding_disabled`, not a lost connection. The webview's CSP `connect-src` gains `ws://127.0.0.1:*` and `http://127.0.0.1:*`.

The browser's listener is not the app's: `nessa host open` owns it for as long as it runs, through the same module ([browser login](../../host/startup/browser-login-claim.md#known-risk-the-laptops-loopback)).

Shepherd's `ServiceSupervisor` keeps `cloudflared` running with a ready wait and a doubling backoff ([tunnel design](../../../../design/auth/tunnel.md#running-cloudflared)); the master's owner is built the same way.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Idle: Gateway added / bind the listener
    Idle --> Starting: Spawn next generation
    Starting --> Up: Ready from the current generation
    Starting --> Backoff: Exited, not an auth failure, under K in a row
    Starting --> Unreachable: K fast failures in a row
    Starting --> NeedsAuth: Exited needing interactive auth
    Starting --> Lost: No ready in time / ask it to stop
    Up --> Backoff: Current generation exited
    Up --> NeedsAuth: Exited needing interactive auth
    Lost --> Backoff: Exited, not an auth failure, under K in a row
    Lost --> Unreachable: K fast failures in a row
    Lost --> NeedsAuth: Exited needing interactive auth
    Backoff --> Starting: Wait ends / spawn next generation
    NeedsAuth --> Idle: Person signed in once and pressed Retry
    Unreachable --> Idle: Person pressed Retry
    Idle --> Removed: Remove / unbind
    Backoff --> Removed: Remove / unbind, cancel the wait
    NeedsAuth --> Removed: Remove / unbind
    Unreachable --> Removed: Remove / unbind
    Starting --> Removing: Remove / unbind, ask it to stop
    Up --> Removing: Remove / unbind, ask it to stop
    Lost --> Removing: Remove / unbind
    Removing --> Removed: Current generation exited
    Up --> Entry: Connections joined through the master
~~~

## The master

The diagram above is the master's owner. The master counts as ready only after a test connect through `<local.sock>` reached the gateway's socket; `-O check` alone is not enough, since a master whose socket was unlinked still answers it; with `ExitOnForwardFailure`, a forward that cannot be set up makes it exit. A master with no ready within 60 seconds is asked to stop. Each spawn gets the next generation and a new `<ctl>` path. Notices (ready, exit) reach the owner later, in any order. The owner applies a ready only from the current generation while Starting, and an exit from an older generation changes nothing.

## Connections

The app opens connections to `ws://127.0.0.1:<p>/connection`, several at a time. Each one the listener accepts is joined to `<local.sock>` once the master is Up, and the master opens a channel to `gateway.sock`. A connection that arrives while the master is not Up waits, at most 10 seconds, then closes; one that finds the gateway down closes. The entry reports a lost connection and connects again to the same URL. When a master exits, every connection through it closes.

## Credential first, then the id

The client sends its credential, then reads the ready reply, which names the gateway (`gatewayId`). The registry adapter already handles both answers, and nothing new is added:

- A reinstalled host does not know the old bearer and refuses it: `authRefused`.
- A ready reply naming another id than the one recorded at add: `wrong_gateway`.

Both are final: the row offers Re-add, and nothing connects again until the person re-adds or removes the gateway ([refusals](gateway-entry.md#refusals)). Neither check protects the credential, since it has already gone out; the two owned sockets do that.

## How an exit is read

`ssh` exits with 255 both when it cannot authenticate and when the network fails, so the owner reads its stderr:

- `Permission denied`, `Host key verification failed`, or a prompt that `BatchMode` refused is `needs_interactive_auth`. The owner stops in NeedsAuth at once: each retry would prompt again on the person's server and could lock their account. The row says to run `ssh <ssh-name>` once in a terminal, then press Retry.
- Anything else backs off: 1 second, doubling to 60. An exit before ready is a fast failure. Five in a row (K in the model, which uses 2) stop the master in Unreachable until the person presses Retry. A master that reached Up and then dropped starts the count again.

The model takes the classification as input: any exit while starting may be read either way. Only Retry, or Remove, leaves NeedsAuth or Unreachable.

## Waiting for an exit before spawning again

The owner never spawns while one of its masters may still be alive. A master that exits on its own is gone. A start that timed out has been asked to stop but may still be running, so the owner waits in Lost for that exit first.

## Remove

Removing the gateway unbinds its listener, closes every connection, cancels the backoff wait and asks a live master to stop. The owner stays in Removing until that exit is in, so adding the same gateway back cannot start a second master beside one still running. Quitting the app ends its listeners and masters the same way.

## Rules that hold by construction

Some rules hold because nothing in the design can break them. A rule like that means something only next to a control that removes the construction and shows the rule then breaks:

| Rule | Why it holds | The control that breaks it |
| --- | --- | --- |
| `PortHeld` | The listener is unbound only on Remove. | The listener follows the master, as an `ssh -L` TCP forward does: a program on the laptop takes the port and reads the credential. |
| `CredentialStaysHome` | Every hop ends at a socket only the app or the gateway can bind. | The same control at the laptop end; at the host end, forwarding to the gateway's TCP port, which another user binds while the gateway is down. |
| `RefusalHolds` | Nothing opens a connection while the entry is refused. | Connecting again after a refusal. |
| `UpMeansReachable` | Each owner's socket names are unique. | Giving the app's and the CLI's masters the same name: the CLI's master unlinks the app's socket, and the app stays Up with every connection lost and no exit to trigger a respawn. |

## Example

Gateway `g1` was added on port 51234 with id `g1`. The person runs `nessa host update lab`, which stops the gateway; another user on the host binds its old TCP port in that window. The app's connections reach the master, whose channels to `gateway.sock` find nothing and close; the entry reports a lost connection. The gateway cannot start while its TCP port is taken, so `host update` reports that and the entry stays lost; the other user never sees a byte. Once the port is free the gateway starts, and the next connection sends the credential to it and gets a ready reply naming `g1`. Later the laptop sleeps, the master exits, and connections wait while the owner backs off and spawns the next generation. A month later the host is reinstalled: the new gateway refuses the old bearer, and the row shows `authRefused` with Re-add.

## Failures

| What happens | Outcome |
| --- | --- |
| The last port is taken at add | A new port |
| sshd answers `administratively prohibited` | `host add` reports `forwarding_disabled` |
| `Permission denied`, host key failure, or a prompt | NeedsAuth; no retries until the person signs in once and presses Retry |
| Any other exit before ready | Backoff; after five in a row, Unreachable until Retry |
| No ready within 60 s | Asked to stop; Lost until its exit; then backoff |
| The SSH connection drops while Up | The master exits; its connections close; backoff; the entry reconnects to the same URL |
| A connection arrives while the master is down | It waits up to 10 s, then closes as lost |
| A late ready or exit from an older generation | Ignored |
| The gateway on the host is down | Channels to its socket fail; connections close as lost; the entry retries |
| Another user binds the gateway's TCP port while it is down | The gateway cannot start until the port is free; the forward, which targets the socket, never reaches that user |
| The host's gateway refuses the credential | `authRefused`, final, Re-add |
| The ready reply names another id | `wrong_gateway`, final, Re-add |
| The gateway is removed, or the app quits | Listener unbound; connections closed; a live master asked to stop |

## What the model checks

[SshForward.tla](../../../tla/services/desktop/workspace/SshForward.tla) models both ends and two connections. Each master may report ready or exit at any time, each exit before ready is read either way, and notices arrive in any order. On the laptop, a program may take the app's port whenever the app does not hold it, and another owner (the CLI) runs a master of its own. A master is ready only after a test connect reached the gateway. On the host, the gateway may stop; while it is down another user may bind its TCP port, and when it starts again it may be a reinstall that does not know the credential, or another gateway that took over the credentials with its own id. A connection sends the credential first and reads the id after. It checks:

| Rule | What it means |
| --- | --- |
| `CredentialStaysHome` | The credential reaches only the gateway on the host. |
| `PortHeld` | While the gateway is registered, the app's listener holds its port and no program on the laptop does. |
| `UpMeansReachable` | While the owner says Up, the current generation's `local.sock` leads to its master. |
| `OneMaster` | At most one master for the host is alive. |
| `DownMeansDown` | When the owner says no master runs (Idle, Backoff, a stop state, Removed), none does, so a spawn never makes a second one. |
| `UpIsCurrent` | Up is the current generation's own ready; a late ready or exit of an older one changes nothing. |
| `RemoveEndsAll` | Remove unbinds the listener, closes every connection and cancels the wait, and leaves no master once its exit is in. |
| `NoRetryWhileStopped` | After an auth failure, or K fast failures in a row, nothing retries or restarts until the person acts. |
| `RefusalIsReal` | `authRefused` comes only from a gateway that no longer knows the credential, and `wrong_gateway` only from one with another id. |
| `RefusalHolds` | After a refusal, no connection opens until the person re-adds or removes the gateway. |

The entry is abstract here: it shows only its connections and their outcomes. Its mounts, versions and refusal holds are checked by [GatewayEntry.tla](../../../tla/services/desktop/workspace/GatewayEntry.tla). The canonical run uses two generations, two interchangeable connections (checked with symmetry) and K = 2.

Twelve negative controls in `scripts/state-docs/probes/ssh-web.mjs` each remove one guard, and each breaks its rule:

- the listener follows the master, as an `ssh -L` TCP forward does (`PortHeld`, `CredentialStaysHome`);
- the forward targets the gateway's TCP port on the host, which another user binds while the gateway is down (`CredentialStaysHome`);
- the generation check on ready;
- the wait for a timed-out start's exit;
- unbinding on Remove;
- stopping after an auth failure;
- stopping after K fast failures;
- holding a refusal;
- reading the id before the credential, so a reinstalled host shows as `wrong_gateway`;
- the app's and the CLI's masters with the same socket name (`UpMeansReachable`);
- two witnesses that replace each half of `RefusalIsReal` with its negation, so the checker must reach a real `authRefused` and a real `wrong_gateway`.

## Decisions from modeling and review

- Both ends of the path are sockets only the app or the gateway can bind: the app's held listener and its 0700 `local.sock` on the laptop, the gateway's 0700 `gateway.sock` on the host (R26, R34).
- One private master per host forwards `local.sock` to `gateway.sock`; the app joins connections with `copy_bidirectional`; the `nessa-ssh-forward` crate serves the app and the CLI (R35, R38).
- A ready reply with another id is the existing final `wrong_gateway`; a reinstalled host's refusal is `authRefused`; no new `identity_changed` (R37).
- The laptop's own gateway owns the list of remote gateways and their credentials (R41); socket names are unique per owner and ready needs a test connect (R44).
- The webview CSP allows `ws://127.0.0.1:*` and `http://127.0.0.1:*` (R36).
- Masters never share the person's connection and never prompt; exits are classified from stderr, and an auth failure or five fast failures stop until Retry (R2, R21).
- The listener reuses the gateway's last port when it is free (C2).

## As built

The owner is `nessa_ssh_forward::domain::Owner`, a reducer with the model's
phases: `step(event)` returns effects (`Spawn`, `StopMaster`, `TimeStart`,
`Wait`, `Unbind`) and drops any notice whose generation is not the current
one. `tests/domain/owner.rs` replays 4,000 seeded random runs of 300 events
each against it, with notices out of order, and checks `OneMaster`,
`DownMeansDown`, `UpIsCurrent`, `RemoveEndsAll` and `NoRetryWhileStopped`
after every step; two negative controls (an owner that takes any generation's
ready, and one that spawns without waiting for the exit) each break a rule.

- `infrastructure::HeldForward` runs the owner on one thread fed by a channel.
  Each generation's `run_master` starts the master, asks the host's installed
  `nessa service status` for the gateway's socket, forwards a socket named
  for this owner and generation to it, and proves the path with `GET /health`
  before it reports ready. Everything it learns is one notice with its
  generation.
- `infrastructure::HeldListener` binds the loopback port once (the last port
  when free) and keeps it until Remove. A connection waits up to 10 seconds
  for the current generation's socket, is joined to it by two copying threads,
  and closes when that generation ends. The model's `copy_bidirectional` is
  this pair of copies; the CLI's `JoinedListener` is the same listener with
  one fixed target.
- Each generation's master sits in a `MasterSlot` shared with the owner, and
  stays there until it is reaped. `StopMaster` sends the live master SIGTERM
  through it, so a start stuck in `nessa service status` or the health proof
  ends at once rather than at its own timeout, and a slot already stopped
  refuses the master it is handed. Every `-O` request is killed after five
  seconds. An exit is read only after waiting up to a second for ssh's stderr
  to end, so a password prompt is not read as a lost connection. Socket names
  carry a per-process forward number besides the generation, so two forwards
  for one gateway never share a path.
- A forward ends itself. `remove()` only sends Remove; on entering Removing
  the forward sets its own deadline (`stop_within`, ten seconds), and at the
  deadline kills every master it still has. A start that timed out (Lost)
  gets the same deadline for its own generation's master. Reaching Removed is reported like
  any other change and wakes anyone in `wait_removed`. No caller waits on a
  removal to make progress.
- The Tauri host (`src-tauri/src/ssh_hosts/`) holds one forward per host the
  window names (`ssh_forwards_hold`), sends each change as
  `ssh-forward-changed` with its forward number and a sequence number, and
  runs the bundled `nessa host list|add|update|remove` and `open` for the
  window with the app's own stage, data directory and instance. It accepts
  only those words and only an ssh name. Holds run one at a time on the
  blocking pool. One lock owns every forward: those held, and those stopping,
  which stay listed until their own Removed report takes them off. A host let
  go or changed moves to stopping, is sent Remove and has its browser sign-in
  ended once; a gateway still stopping gets no new forward in that hold, so a
  gateway never has two masters, and the hold answers at once with what is
  held. Quitting closes the set (a hold in flight puts what it made into
  stopping instead of holding it), sends Remove to every forward, waits for
  the hold in flight and then for Removed, and kills what is left. All of it
  fits the limit that quitting gives it (HOSTQUIT-001). The processes live in the adapter
  `ssh_hosts/infrastructure/process.rs`; the ssh program and home are read
  once at composition.
- The window's `createSshHosts` reads `remoteGateways.list` (R41), holds the forwards,
  reads each credential with `remoteGateways.getCredential`, and hands the registry one
  entry per host at `ws://127.0.0.1:<port>` (`syncSshHosts`). Those entries are
  never written to the window's store or credential store: the laptop gateway
  is their one owner, read again on each start. Reports are ordered by forward
  number, then sequence: a later forward wins over an earlier one for the same
  gateway, and a hold answer never overrides a report at least as new. A
  report is kept even when it arrives before the sync that asked for it ends.
  A `removed` report for a host still in `remoteGateways.list` syncs again, which is
  how a changed host gets its new forward once the old one has ended. A host gone from `remoteGateways.list` leaves the
  registry before its forward is let go, so the window never dials a port
  nobody holds.
- Settings › Devices shows the added hosts, and its Add device page lists the
  others: the ssh config's names from `nessa host list`, then any host
  added but gone from the config. A row says Connected only when the forward
  is up and the entry connected; `needsAuth` asks for `ssh <alias>` in a
  terminal and Retry; `unreachable` offers Retry; `authRefused` and
  `wrong_gateway` offer Add again. Update shows when the host's build is older
  than this Mac's gateway's (D11).
- `verification/eval/desktop/stories/remote-host.ts` runs the real forward (the
  `hold` example) against fake ssh: up on the kept port, a dead master backed
  off and replaced on the same port, `needsAuth` holding until Retry, a start
  stuck in `nessa service status` ended by Remove with no master left, and the
  port let go on Remove. The stress step `remoteHost` drives the window's row
  through the same forward, then its Remove.
