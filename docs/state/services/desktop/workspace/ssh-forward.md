---
id: desktop-ssh-forward
title: Keep an SSH forward for an SSH gateway
kind: statechart
status: proposed
summary: The desktop app, or one nessa host open, runs one ssh process that
  forwards to an SSH gateway's pinned-TLS port and its web port. Each spawn has
  a generation, only the current one's ready gives out a URL, the credential
  crosses only inside pinned TLS, and a forward stops when it needs the person.
parent: desktop-workspace
sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
sources:
  - src/desktop/workspace/application/gateway-registry.ts
  - src/desktop/workspace/adapters/gateway/gateway-registry-adapter.ts
  - src/desktop/workspace/model/gateway-entry.ts
  - src-tauri/src/preview_forward.rs
  - crates/nessa-gateway/src/product/socket.rs
  - docs/design/auth/tunnel.md
diagramLinks:
  Entry: desktop-gateway-entry
diagramDetails:
  - diagram: 0
    node: Starting
    section: Starting and ready
  - diagram: 0
    node: Up
    section: Handing out the URL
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
    section: The credential crosses only inside pinned TLS
model:
  spec: tla/services/desktop/workspace/SshForward.tla
  config: tla/services/desktop/workspace/SshForward.cfg
  steps:
    Init: The gateway is registered and has no forward yet; its last port is
      remembered.
    Start: The first connect of the gateway's entry starts its forward.
    Respawn: The backoff wait ends and the next generation is spawned.
    StartTimeout: A start that did not report ready in time is asked to stop.
    Remove: The person removes the gateway; a live forward is asked to stop.
    PersonRetries: The person fixed what stopped the forward and presses Retry.
    Handle: A ready notice, or an exit read as needing interactive auth or as
      anything else, reaches the owner.
    World: A forward binds its ports or fails to, a forward exits, or another
      program takes the remembered port.
    Resolve: The entry's connect asks the owner for the current URL.
    Dial: The entry's connection reaches whatever holds the port now, which may
      relay to the real gateway.
    Drop: The path under a connection is gone and the connection closes.
modelCheck:
  sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
  checker: tlc-1.7.4
  date: 2026-12-02T20:13:33.382Z
  config: tla/services/desktop/workspace/SshForward.cfg
  modelDigest: a1694ea758f169b0d9b3794cdfd583a83e8a85c1f54a04c3be52368012921a05
  states: 780
  held:
    - TypeOK
    - OneLive
    - DownMeansDown
    - UpIsCurrent
    - HandedIsCurrent
    - RemovedStaysDown
    - RefusalIsReal
    - CredentialStaysHome
    - NoRetryWhileStopped
  broke: []
  unchecked: []
---
# Keep an SSH forward for an SSH gateway

A gateway added with `nessa host add <ssh-name>` runs on another machine and listens only on that machine's loopback. Its native endpoint is the same pinned-TLS listener phones and the tunnel use (`NativeIdentity`, an Ed25519 key). `nessa host add` reads that key over SSH (`nessa service identity`) and pins it. The laptop reaches the gateway through one `ssh` process with two forwards: `127.0.0.1:<pN>` to the native port, for the app, and `127.0.0.1:<pW>` to the loopback http port, for the browser. The target ports come from `nessa service status`, never guessed. This page is the design for the owner of that process: it starts it, says when it is ready and at which ports, starts it again after a wait when it ends, stops when the person has to act, and ends it when the gateway is removed. The gateway entry ([one owner for a remote gateway's status](gateway-entry.md)) asks it for the URL on every connect, the way a Cloud Box entry asks where its box is now.

The desktop app keeps one forward per SSH gateway. `nessa host open` uses the app's forward when the app has one, and otherwise keeps its own while it runs. Two forwards to the same gateway are harmless, so they share nothing. Nothing here is built yet. The closest existing pieces are the preview forward in `src-tauri/src/preview_forward.rs`, which publishes a bound listener only if its generation is still current, and shepherd's `ServiceSupervisor`, which keeps `cloudflared` running with a ready wait and a doubling backoff ([tunnel design](../../../../design/auth/tunnel.md#running-cloudflared)).

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Idle
    Idle --> Starting: First connect / spawn next generation on the last ports if free
    Starting --> Up: Ready from the current generation
    Starting --> Backoff: Exited, not an auth failure, under K in a row
    Starting --> Unreachable: K fast failures in a row
    Starting --> NeedsAuth: Exited needing interactive auth
    Starting --> Lost: No ready in time / ask it to stop
    Up --> Backoff: Current generation exited
    Lost --> Backoff: Exited, not an auth failure, under K in a row
    Lost --> Unreachable: K fast failures in a row
    Lost --> NeedsAuth: Exited needing interactive auth
    Backoff --> Starting: Wait ends / spawn next generation
    NeedsAuth --> Idle: Person signed in once and pressed Retry
    Unreachable --> Idle: Person pressed Retry
    Idle --> Removed: Remove
    Backoff --> Removed: Remove / cancel the wait
    NeedsAuth --> Removed: Remove
    Unreachable --> Removed: Remove
    Starting --> Removing: Remove / ask it to stop
    Up --> Removing: Remove / ask it to stop
    Lost --> Removing: Remove
    Removing --> Removed: Current generation exited
    Up --> Entry: URL of the current generation
~~~

## Starting and ready

The owner picks the local ports: the gateway's last ones when they are free, so the browser's origin and its session usually survive a restart, and new ones otherwise. It runs `ssh` with `-S none -o ControlMaster=no -o ControlPath=none -o BatchMode=yes -o ExitOnForwardFailure=yes -o ServerAliveInterval=15 -o ServerAliveCountMax=3 -o LogLevel=ERROR`, and `--` before the alias. With no shared connection, the forwards belong to this process: they end when it ends, and its ready is its own. Both forwards are bound, lost and freed together, so the model treats them as one port. A port taken between the owner's look and `ssh`'s bind makes `ssh` exit. Ready comes from `ssh` itself once its forwards are bound (a `LocalCommand` marker; phase E must confirm that OpenSSH runs it only after the forwards are bound), never from probing the port. A start with no ready within 60 seconds is asked to stop.

Each spawn gets the next generation, and every notice the process sends carries it. A ready from an older generation can arrive after the owner moved on, because notices reach the owner in any order. The owner applies a ready only from the current generation while Starting.

## How an exit is read

`ssh` exits with 255 both when it cannot authenticate and when the network fails, so the owner reads its stderr:

- `Permission denied`, `Host key verification failed`, or a prompt that `BatchMode` refused is `needs_interactive_auth`. The owner stops in NeedsAuth at once: each retry would prompt again on the person's server and could lock their account. The row says to run `ssh <ssh-name>` once in a terminal, then press Retry.
- Anything else backs off: 1 second, doubling to 60. An exit before ready is a fast failure. Five in a row (K in the model, which uses 2) stop the forward in Unreachable until the person presses Retry. A forward that reached Up and then dropped starts the count again.

The model takes the classification as input: any exit while starting may be read either way. Only Retry, or Remove, leaves NeedsAuth or Unreachable.

## Handing out the URL

Only Up answers a URL: `wss://127.0.0.1:<pN>/` of the current generation. Starting, Lost, Backoff and the stop states answer "not yet" with their reason, and the entry stays lost. The entry never keeps the URL across connects: its mount asks again for each one, so a retry after a restart uses the new port.

## Waiting for an exit before spawning again

The owner never spawns while one of its processes may still be alive. A process that exits on its own is gone. A start that timed out has been asked to stop but may still be running, so the owner waits in Lost for that exit first.

## Remove

Removing the gateway cancels the backoff wait and asks a live forward to stop. The owner stays in Removing until that exit is in, so adding the same gateway back cannot start a second forward beside one still running. A gateway added back continues the generations from where they were, so no notice from before can name a new process; the model covers one registration.

## The credential crosses only inside pinned TLS

When a forward ends, its local port is free, and any program on the laptop may take it. The owner learns of the exit a moment after the kernel does, so even the URL the owner still calls current can reach that program. The program can relay bytes to the real gateway through a forward that still listens, or answer with a key of its own. A signed challenge does not help: a relay passes the gateway's signature through and then reads the bearer credential that follows (`session.authenticate` in `crates/nessa-gateway/src/product/socket.rs`). So:

- The app's channel to an SSH gateway is TLS that verifies the gateway's key against the one pinned at add (`verify_server_cert`, as for phones). The credential is sent only inside it. A relay carries ciphertext it cannot read, and a program with its own key fails the handshake.
- On an SSH entry, a key that does not match, or nobody at the port, is a lost connection: the entry asks for the current URL again. It is never WrongGateway or Refused, which the [entry reducer](gateway-entry.md#refusals) holds until the person acts. Checking with the owner first does not help: the model finds the run where the owner still says Up after the process died and another program took the port.

The browser forward `<pW>` is plain http and has no such protection: see [the browser login page](../../host/startup/browser-login-claim.md#known-risk-the-laptops-loopback).

## Example

The forward of gateway `g1` is generation 3 on ports 51234 (native) and 51334 (web). The laptop sleeps, the SSH connection times out, and `ssh` exits. Before the owner reads that exit, another program takes 51234. The entry's source retries and dials 51234; no forward listens, so the program can only present its own key, the handshake fails, and the entry reports a lost connection. The owner reads the exit, waits a second, sees 51234 taken, and spawns generation 4 on new ports. It reports ready, and the entry's next connect gets the new port. Later the host's admin turns on a second factor for SSH. Generation 5 exits with `Permission denied`, and the row says to sign in once in a terminal; nothing retries until the person presses Retry.

## Failures

| What happens | Outcome |
| --- | --- |
| The last ports are taken | New ports; the browser's origin changes and it signs in again |
| A port is taken between the look and the bind | `ssh` exits; backoff; the next generation tries again |
| `Permission denied`, host key failure, or a prompt | NeedsAuth; no retries until the person signs in once and presses Retry |
| Any other exit before ready | Backoff; after five in a row, Unreachable until Retry |
| No ready within 60 s | Asked to stop; Lost until its exit; then backoff |
| The SSH connection drops while Up | `ssh` exits; backoff; the entry asks for the URL again |
| A late ready from an older generation | Ignored |
| Another program at the port, relaying or not | No credential readable; a failed handshake is a lost connection |
| The gateway on the host is down while the forward is Up | Connections fail as lost; the forward stays; the entry retries |
| The gateway is removed | The wait is cancelled; a live forward is asked to stop; nothing restarts it |
| The app quits | Its forwards are stopped |

## What the model checks

[SshForward.tla](../../../tla/services/desktop/workspace/SshForward.tla) lets each process bind, fail to bind or exit at any time, reads each exit before ready either way, lets another program take the remembered port and relay through any forward still listening, and delivers every notice in any order. It checks:

| Rule | What it means |
| --- | --- |
| `OneLive` | At most one forward process of this owner is alive. |
| `DownMeansDown` | When the owner says nothing runs (Idle, Backoff, a stop state, Removed), nothing does, so a spawn never makes a second one. |
| `UpIsCurrent` | Up is the current generation's own ready, at its port. |
| `HandedIsCurrent` | Every URL the entry gets is the current generation's while Up. |
| `RemovedStaysDown` | After Remove nothing restarts the forward. |
| `RefusalIsReal` | The entry is never refused because of a stale port or a program on it. |
| `CredentialStaysHome` | The credential is never readable by a program between the app and the gateway, even one that relays to the real gateway. |
| `NoRetryWhileStopped` | After an auth failure, or K fast failures in a row, nothing retries or restarts until the person acts. |

The entry is abstract here: it shows only its connects and their outcomes. Its mounts, versions and refusal holds are checked by [GatewayEntry.tla](../../../tla/services/desktop/workspace/GatewayEntry.tla). Composing the two would multiply both state spaces past the checker's bound without checking anything new: they meet only at "ask for the URL" and "report lost". The gateway's own refusal of the credential is the entry's. The canonical run uses two generations, two ports and K = 2, and has 780 states.

Eight negative controls in `scripts/state-docs/probes/ssh-web.mjs` each remove one guard, and each breaks its rule:

- the generation check on ready;
- the wait for a timed-out start's exit;
- cancelling the wait on Remove;
- asking the owner instead of reusing the last URL;
- TLS on the app's channel, replaced by plain `ws` through the forward;
- stopping after an auth failure;
- stopping after K fast failures;
- treating a key mismatch at the owner's current URL as a wrong gateway.

## Decisions from modeling and review

- The app reaches an SSH gateway through its native pinned-TLS endpoint, with the key pinned at add (R16, replacing R1's unix socket and signed challenge).
- Forwards never share a connection and never prompt; exits are classified from stderr, and an auth failure or five fast failures stop until Retry (R2, R21).
- One ssh process carries the app's and the browser's forwards (R17); `nessa host open` uses the app's forward when there is one (R23).
- The owner chooses the ports and reuses the last ones when free (C2).
