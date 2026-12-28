---
id: desktop-gateway-entry
title: Keep one owner for a remote gateway's status
kind: statechart
status: implemented
summary: One reducer per remote gateway entry decides its status. Each mount of
  its connection carries a version, and an event from an older mount, or any
  event after a refusal, changes nothing.
parent: desktop-workspace
sourceRevision: "440bfa355ddd6aaf7c6c18f427e9296169914fb9"
sources:
  - src/desktop/workspace/model/gateway-entry.ts
  - src/desktop/workspace/model/gateway-entry.test.ts
  - src/desktop/workspace/adapters/gateway/gateway-registry-adapter.ts
  - src/desktop/workspace/adapters/gateway/gateway-registry-adapter.test.ts
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
diagramLinks:
  CloudBox: desktop-gateway-entry-cloud-box
diagramDetails:
  - diagram: 0
    node: Connecting
    section: One version per mount
  - diagram: 0
    node: Lost
    section: One version per mount
  - diagram: 0
    node: Refused
    section: Refusals
  - diagram: 0
    node: WrongGateway
    section: Refusals
model:
  spec: tla/services/desktop/workspace/GatewayEntry.tla
  config: tla/services/desktop/workspace/GatewayEntry.cfg
  steps:
    Init: The entry mounts its first connection, version 0, or starts refused when
      its credential is missing.
    MountSays: A mount reports that its connection opened, is reconnecting by
      itself, closed, or was refused. Any mount the entry ever made may speak,
      at any time.
    CloudStarts: The cloud half takes a lost connection and starts a wake or sleep,
      or parks the entry.
    CloudEnds: A wake that answered, or a sleep that failed, makes a new mount; a
      failed wake goes back to trying; a sleep parks.
    PressWake: The person presses Wake.
    PressSleep: The person presses Sleep.
    PressReconnect: The person presses Reconnect, or a new address is saved; a new mount.
work:
  - id: reducer
    title: Write the entry reducer with its mount version and lookup ticket
    anchor: { diagram: 0, node: Connecting }
  - id: connection-events
    title: Route every client and source event through the reducer, tagged with its
      mount
    anchor:
      {
        diagram: 0,
        edge: { from: Connected, to: Connecting, label: Reconnecting by itself }
      }
    dependsOn: [ reducer ]
  - id: cloud-jobs
    title: Route the lookup, auto-wake, Wake, Sleep and Delete through the reducer
    anchor: { diagram: 0, node: CloudBox }
    dependsOn: [ reducer ]
  - id: person-actions
    title: Route Reconnect, a new address and Remove through the reducer
    anchor:
      {
        diagram: 0,
        edge: { from: Lost, to: Connecting, label: Reconnect pressed / new mount }
      }
    dependsOn: [ reducer ]
  - id: refusal-final
    title: Keep refused credentials and a wrong gateway where they are for every
      late event
    anchor: { diagram: 0, node: Refused }
    dependsOn: [ reducer ]
  - id: property-test
    title: Check the reducer against both models' rules in a random-order test
    anchor: { diagram: 0, node: Lost }
    dependsOn: [ connection-events, cloud-jobs, person-actions, refusal-final ]
modelCheck:
  sourceRevision: "440bfa355ddd6aaf7c6c18f427e9296169914fb9"
  checker: tlc-1.7.4
  date: 2026-11-29T14:22:20.478Z
  config: tla/services/desktop/workspace/GatewayEntry.cfg
  modelDigest: 0b3974949a85aaf7de3189ef0a6a35f4ac022c82763133cba2be5831c40b4bb7
  states: 60
  held:
    - TypeOK
    - RefusalHolds
    - ShowsNewest
  broke: []
  unchecked: []
---
# Keep one owner for a remote gateway's status

The Desktop window keeps one entry for each remote gateway it connects to, such as a Cloud Box. The entry's status is what its row shows: connecting, connected, sleeping, waking, refused. Today several pieces of code write that status, each guarding against the others with its own map or flag. This page is the design that replaces them with one reducer per entry: `stepGatewayEntry` in `src/desktop/workspace/model/gateway-entry.ts`, a pure function the registry adapter calls for every event and whose effects it runs.

The reducer has two fences. Every connection event carries the version of the mount it came from, and only the current mount's events apply. Every lookup the entry sends goes stale as soon as a wake or sleep starts, and a stale lookup's answer changes nothing. A wake or sleep also holds the entry in Waking or Stopping until the cloud answers it, because no fence can undo what the cloud already did. The cloud half is on its own page: [Find a Cloud Box that stopped answering](gateway-entry-cloud-box.md).

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Connecting
    [*] --> Refused: No credential saved
    Connecting --> Connected: Connection opens
    Connected --> Connecting: Reconnecting by itself
    Connecting --> Lost: Connection fails
    Connected --> Lost: Connection closes
    Lost --> Connected: Connection opens
    Lost --> CloudBox: Ask the cloud where the box is
    CloudBox --> Connecting: Box woken, or a sleep failed and the mount dropped / new mount
    CloudBox --> Connected: A sleep failed and the mount stayed connected
    Lost --> Connecting: Reconnect pressed / new mount
    Connected --> Connecting: Reconnect pressed / new mount
    Connecting --> Refused: Credentials refused
    Connected --> Refused: Credentials refused
    Lost --> Refused: Credentials refused
    Connecting --> WrongGateway: A different gateway answers
    Connected --> WrongGateway: A different gateway answers
    Lost --> WrongGateway: A different gateway answers
    WrongGateway --> CloudBox: Wake pressed
    WrongGateway --> Connecting: Reconnect pressed / new mount
~~~

## One version per mount

A mount is one connection source for the entry: the gateway source made by `mountRemote`, with the clients it makes as it retries. A mount gets a new version, and the version moves the entry past everything the old one may still say. A new mount is made when a wake answers (the box may be at a new address), when a sleep fails, when the person presses Reconnect, and when a new address is saved. Nothing else makes one: the source's own retries and the client's own reconnects stay inside the mount, where the source unsubscribes each client when it binds the next. So a lookup sent while the mount is lost is not dropped by the next retry five seconds later.

A blip that the client recovers from by itself shows Reconnecting and asks the cloud nothing. Only a connection that closes or cannot open makes the entry Lost.

## Refusals

Refused credentials are final for the entry. An organization's sign-in that only expired is not refused: when the gateway closes the connection with `credential_expired` and the saved sign-in holds a refresh token, the entry is Lost, and the mount's next retry refreshes the token before it connects. A laptop that slept past the refresh meets this. Without a refresh token, or when the provider refuses the refresh, the entry ends Refused. If they are refused while a wake or sleep is carried out, the mount stops at once and the hold waits for the cloud's answer; whatever it says, the entry ends Refused, never in a new mount that would retry them. No late event moves it, and Wake and Reconnect are not offered; pairing again replaces the entry with a new one. A different gateway answering at the saved address (WrongGateway) holds the same way against every event, but the person can press Wake or Reconnect: for a Cloud Box, a wake answers the box's current address. Today both are written by different code and a failed wake also writes `refused`. In the reducer a failed wake is its own state, WakeFailed, on the cloud page.

## What the models check

[GatewayEntry.tla](../../../tla/services/desktop/workspace/GatewayEntry.tla) lets every mount the entry ever made speak at any time, in any order, and checks:

| Rule | What it means |
| --- | --- |
| `ShowsNewest` | The row says Connected only for the current mount's connection, never for an older one that opened again by itself. |
| `RefusalHolds` | No event moves refused credentials (a wake or sleep under way only finishes, into Refused), and only Wake or Reconnect moves a wrong gateway. |

It allows two new mounts. The cloud half is abstract here: it can start a wake or sleep from Lost, and end in a new mount, back in Lost, or parked. Its own rules are checked by [CloudBoxFind.tla](../../../tla/services/desktop/workspace/CloudBoxFind.tla) on the [cloud page](gateway-entry-cloud-box.md). The two models meet like this:

| This model | Cloud page | What the row shows |
| --- | --- | --- |
| Connecting | Connecting | connecting, or reconnecting after a new mount |
| Connected | Connected | connected |
| Lost | Lost, Silent, WakeFailed (the mount keeps trying) | disconnected, with why |
| Busy | Waking, Stopping (and Deleting) | waking, or the last connection state while it stops |
| Parked | Asleep, Gone (the mount is closed) | disconnected: Sleeping, or the box is gone |
| Refused | (none) | auth-refused |
| WrongGateway | (none) | refused |

A Wake from WrongGateway is a wake like any other on the cloud page: it makes every lookup still out stale.

Six negative controls in `scripts/state-docs/probes/desktop.mjs` each remove one guard of this model: the version check on a mount's events, the new version on a new mount, two refusal guards, the rule that a failed stop keeps only a mount whose own last word was that it is connected, and the rule that a wake or sleep under way ends in Refused when the credentials were refused meanwhile. Each breaks its rule. Remove is left out of both models: it disposes the reducer, and nothing reaches it after.

## Review

An independent adversarial review of the first model found five material gaps: Reconnect could let a sleep race a wake started under the old mount, a blip that reconnects by itself had no event, lookups that find no box or fail had no state, Silent and WakeFailed ignored a connection that opened, and the page said a version per connection where the code makes one per mount. All five are fixed in these two models. A second review of the split found two more, both fixed: pairing again or removing during a wake or sleep made a reducer with no hold, and a Lost entry never asked again after an unknown answer. A review of the code then found that a refused Sleep dropped a connection that never failed, and that a cloud call with no answer held the entry forever; both are fixed and modelled. Codex then found that credentials refused during a wake or sleep were retried once it answered; that is fixed and modelled too. The findings and how each was resolved are on the cloud page.
