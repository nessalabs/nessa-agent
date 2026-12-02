---
id: desktop-ssh-forward
title: Keep an SSH forward for an SSH gateway
kind: statechart
status: proposed
summary: The desktop host binds one loopback listener per SSH gateway and holds
  it until the gateway is removed. A private ssh master per host carries each
  connection with ssh -W. Master generations, a bounded wait for connections
  while it is down, an identity check on the gateway's ready reply, and stops
  that wait for the person keep the path honest.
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
    section: The master
  - diagram: 0
    node: Up
    section: Connections through the listener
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
    section: The gateway names itself
model:
  spec: tla/services/desktop/workspace/SshForward.tla
  config: tla/services/desktop/workspace/SshForward.cfg
  steps:
    Init: The gateway is registered; the host holds its listener and no master runs
      yet.
    Start: A connection waits on the listener, or the gateway was just added, and
      the first master generation is spawned.
    Respawn: The backoff wait ends and the next generation is spawned.
    StartTimeout: A master that did not report ready in time is asked to stop.
    Remove: The person removes the gateway; the listener is unbound, the connection
      closes, and a live master is asked to stop.
    PersonRetries: The person fixed what stopped the master and presses Retry.
    Handle: A ready notice, or an exit read as needing interactive auth or as
      anything else, reaches the owner.
    World: A master reports ready or exits, another program takes the port if
      nothing of ours holds it, or the host is reinstalled with a new gateway.
    Connect: The app connects to the gateway's listener.
    Pipe: An accepted connection is piped through the master once it is up.
    WaitEnds: An accepted connection's bounded wait ends and it closes.
    Answer: The gateway's ready reply names its id, checked against the one pinned
      at add.
    Drop: The master under a connection is gone and the connection closes.
modelCheck:
  sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
  checker: tlc-1.7.4
  date: 2026-12-02T20:39:15.097Z
  config: tla/services/desktop/workspace/SshForward.cfg
  modelDigest: f06196b15b2652e2db5562c3038be89b04adc3c02453211385f0b047990f59cd
  states: 669
  held:
    - TypeOK
    - PortHeld
    - OneMaster
    - DownMeansDown
    - UpIsCurrent
    - RemoveEndsAll
    - NoRetryWhileStopped
    - RefusalIsReal
    - IdentityChangedHolds
  broke: []
  unchecked: []
---
# Keep an SSH forward for an SSH gateway

A gateway added with `nessa host add <ssh-name>` runs on another machine and listens only on that machine's loopback. The desktop host reaches it over SSH. This page is the design for that path: a loopback listener on the laptop that the desktop host owns, and a private ssh master per host that carries each connection. The gateway entry ([one owner for a remote gateway's status](gateway-entry.md)) connects to the listener's fixed URL; it never asks where the gateway is now, because the answer never changes while the gateway is registered.

Nothing here is built yet. The closest existing pieces are the preview forward in `src-tauri/src/preview_forward.rs`, which publishes a bound listener only if its generation is still current, and shepherd's `ServiceSupervisor`, which keeps `cloudflared` running with a ready wait and a doubling backoff ([tunnel design](../../../../design/auth/tunnel.md#running-cloudflared)).

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Idle: Gateway added / bind the listener
    Idle --> Starting: A connection waits / spawn next generation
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
    Idle --> Removed: Remove / unbind
    Backoff --> Removed: Remove / unbind, cancel the wait
    NeedsAuth --> Removed: Remove / unbind
    Unreachable --> Removed: Remove / unbind
    Starting --> Removing: Remove / unbind, ask it to stop
    Up --> Removing: Remove / unbind, ask it to stop
    Lost --> Removing: Remove / unbind
    Removing --> Removed: Current generation exited
    Up --> Entry: Connections piped with ssh -W
~~~

## The listener stays bound

When the gateway is added, the desktop host binds `127.0.0.1:<p>` (the gateway's last port when it is free, a new one otherwise) and holds it until the gateway is removed. The listener does not follow the master: it stays bound in every state above, Starting, Backoff, NeedsAuth and Unreachable included. So there is no moment while the gateway is registered when the port is free and another program on the laptop could take it and answer in the gateway's place. The model checks this as `PortHeld`; its control unbinds the listener while the master is down, as a forward owned by `ssh -L` would, and the checker finds another program at the port answering the app.

The app's URL is `ws://127.0.0.1:<p>/session`, the same for the life of the registration. Its bearer credential travels as it does to a local gateway: the bytes leave the laptop only inside the SSH channel.

The browser has a second listener, for the gateway's http port. It exists only after `nessa host open` asks for it, and from then on it is bound, held and carried in the same way, through the same master, until the gateway is removed. The model checks the app's listener only; the browser's follows the same rules.

## The master

The host runs one private master per host: `ssh -M -N -S <ctl> -o ControlPersist=no -o BatchMode=yes -o ServerAliveInterval=15 -o ServerAliveCountMax=3 -o LogLevel=ERROR -- <alias>`, with `<ctl>` in a 0700 directory the host process owns and a new path for each generation. It never shares the person's own control socket, and it never prompts. It is ready when `ssh -S <ctl> -O check` answers for that generation's path. A master with no ready within 60 seconds is asked to stop.

Each spawn gets the next generation. Notices (ready, exit) reach the owner later, in any order. The owner applies a ready only from the current generation while Starting, and an exit from an older generation changes nothing.

## Connections through the listener

Each accepted connection is piped through `ssh -S <ctl> -W 127.0.0.1:<hostPort> <alias>`, where `<hostPort>` comes from `nessa service status`, never guessed. A connection accepted while the master is not Up waits, at most 10 seconds, for it to come up; otherwise it closes, and the entry reports a lost connection and connects again to the same URL. When the master goes away, its piped connections end the same way.

## How an exit is read

`ssh` exits with 255 both when it cannot authenticate and when the network fails, so the owner reads its stderr:

- `Permission denied`, `Host key verification failed`, or a prompt that `BatchMode` refused is `needs_interactive_auth`. The owner stops in NeedsAuth at once: each retry would prompt again on the person's server and could lock their account. The row says to run `ssh <ssh-name>` once in a terminal, then press Retry.
- Anything else backs off: 1 second, doubling to 60. An exit before ready is a fast failure. Five in a row (K in the model, which uses 2) stop the master in Unreachable until the person presses Retry. A master that reached Up and then dropped starts the count again.

The model takes the classification as input: any exit while starting may be read either way. Only Retry, or Remove, leaves NeedsAuth or Unreachable. Connections accepted meanwhile wait out their bound and close.

## Waiting for an exit before spawning again

The owner never spawns while one of its masters may still be alive. A master that exits on its own is gone. A start that timed out has been asked to stop but may still be running, so the owner waits in Lost for that exit first.

## The gateway names itself

`nessa host add` records the gateway's id. The gateway's ready reply on `/session` names its id (`gatewayId`). Because the listener is ours and is never unbound while registered, the only thing that can answer through it is the gateway on the host, so a different id means the host now runs another gateway, for example after a reinstall. The entry reports `identity_changed` and refuses, with no retry, until the person re-adds or removes the gateway ([refusals](gateway-entry.md#refusals)). The model reaches this case (`Reinstall`) and checks both that the refusal is real (`RefusalIsReal`) and that it holds (`IdentityChangedHolds`).

## Remove

Removing the gateway unbinds its listeners, closes their connections, cancels the backoff wait and asks a live master to stop. The owner stays in Removing until that exit is in, so adding the same gateway back cannot start a second master beside one still running. A gateway added back continues the generations from where they were; the model covers one registration.

## Example

Gateway `g1` was added on port 51234; the host holds that port. The laptop sleeps, the SSH connection times out, and generation 3 of the master exits. The app's entry reconnects to `ws://127.0.0.1:51234/session`: the host accepts it and holds it while the owner backs off one second and spawns generation 4. The master reports ready within the 10-second wait, the connection is piped with `ssh -W`, and the gateway's ready reply names `g1`. No other program could take 51234 meanwhile. Later the host's admin turns on a second factor for SSH. Generation 5 exits with `Permission denied`, and the row says to sign in once in a terminal; connections wait out their bound and close, and nothing retries until the person presses Retry. A month later the host is reinstalled; the ready reply names another id, and the entry shows `identity_changed` until the person re-adds the gateway.

## Failures

| What happens | Outcome |
| --- | --- |
| The last port is taken at add | A new port |
| `Permission denied`, host key failure, or a prompt | NeedsAuth; no retries until the person signs in once and presses Retry |
| Any other exit before ready | Backoff; after five in a row, Unreachable until Retry |
| No ready within 60 s | Asked to stop; Lost until its exit; then backoff |
| The SSH connection drops while Up | The master exits; its connections close; backoff; the entry reconnects to the same URL |
| A connection arrives while the master is down | It waits up to 10 s, then closes as lost |
| A late ready or exit from an older generation | Ignored |
| The gateway on the host has another id | `identity_changed`; refused, no retry, until re-added |
| The gateway on the host is down while the master is Up | `-W` fails; the connection closes as lost; the entry retries |
| The gateway is removed | Listeners unbound; connections closed; a live master asked to stop; nothing restarts it |
| The app quits | Its listeners and masters are closed with it |

## What the model checks

[SshForward.tla](../../../tla/services/desktop/workspace/SshForward.tla) lets each master report ready or exit at any time, reads each exit before ready either way, delivers every notice in any order, lets another program take the port whenever nothing of ours holds it, and lets the host be reinstalled. It checks:

| Rule | What it means |
| --- | --- |
| `PortHeld` | While the gateway is registered, our listener holds its port and no other program does. |
| `OneMaster` | At most one master for the host is alive. |
| `DownMeansDown` | When the owner says no master runs (Idle, Backoff, a stop state, Removed), none does, so a spawn never makes a second one. |
| `UpIsCurrent` | Up is the current generation's own ready; a late ready or exit of an older one changes nothing. |
| `RemoveEndsAll` | Remove unbinds the listener, closes the connection and cancels the wait, and leaves no master once its exit is in. |
| `NoRetryWhileStopped` | After an auth failure, or K fast failures in a row, nothing retries or restarts until the person acts. |
| `RefusalIsReal` | `identity_changed` comes only from the gateway on the host, through our listener, when its id really changed. |
| `IdentityChangedHolds` | `identity_changed` holds until the person re-adds or removes the gateway. |

The entry is abstract here: it shows only its connects and their outcomes. Its mounts, versions and refusal holds are checked by [GatewayEntry.tla](../../../tla/services/desktop/workspace/GatewayEntry.tla). The canonical run uses two generations and K = 2.

Eight negative controls in `scripts/state-docs/probes/ssh-web.mjs` each remove one guard, and each breaks its rule:

- the listener follows the master, as an `ssh -L` forward does (`PortHeld`, and `RefusalIsReal` through another program at the port);
- the generation check on ready;
- the wait for a timed-out start's exit;
- unbinding on Remove;
- stopping after an auth failure;
- stopping after K fast failures;
- holding `identity_changed`;
- a witness that replaces `RefusalIsReal` with its negation, so the checker must reach a real `identity_changed`.

## Decisions from modeling and review

- The desktop host owns one loopback listener per gateway for as long as the gateway is registered; a private ssh master per host carries each connection with `ssh -S <ctl> -W` (R26, replacing the pinned-TLS channel and `ssh -L` forwards of R16).
- An id mismatch through our own listener is a real `identity_changed`, refused with no retry (R27).
- The browser listener exists only after `nessa host open` (R28).
- Masters never share the person's connection and never prompt; exits are classified from stderr, and an auth failure or five fast failures stop until Retry (R2, R21).
- The listener reuses the gateway's last port when it is free (C2).
