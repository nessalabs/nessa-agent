---
id: desktop-workspace-catalog-follow
title: Follow each gateway's model list in the composer
kind: statechart
status: implemented
parent: desktop-workspace
summary: The composer's model picker lists exactly the models the chat's own
  gateway lists in agents.list, with their effort levels, fast mode and access
  modes. The window follows each gateway's listing through agents.follow, so a new catalog
  snapshot or a restarted gateway shows without a reload. A listing is kept only
  from the current subscription or from a read nothing overtook, and never one
  older than the one held.
sources:
  - docs/state/tla/services/desktop/workspace/DesktopCatalogFollow.tla
  - src/desktop/model/model-catalog.ts
  - src/desktop/model/composer-options.ts
  - src/desktop/workspace/adapters/listed-catalog.ts
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
  - src/desktop/workspace/adapters/gateway/multi-gateway-source.ts
  - src/desktop/workspace/adapters/in-memory/in-memory-source.ts
  - src/desktop/workspace/application/usecases/updates.ts
  - src/desktop/workspace/application/workspace-state.ts
  - src/desktop/ui/catalogue-model-picker.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/DesktopCatalogFollow.tla
  config: tla/services/desktop/workspace/DesktopCatalogFollow.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T11:42:23.691Z
  config: tla/services/desktop/workspace/DesktopCatalogFollow.cfg
  modelDigest: 66d2297cc50c7c48433f66b1bcebd914d42440e31ea579bf3c9f406e65cd27d1
  states: 1924
  held:
    - TypeOK
    - NeverBackward
    - NeverAhead
    - Converges
    - PickerFollowsChatGateway
  broke: []
  unchecked: []
---
# Follow each gateway's model list in the composer

A chat runs on one gateway, and that gateway decides which models its agents
can run: its compiled catalog, plus any override written beside it
([catalog snapshot](../../gateway/agent-runtimes/catalog-snapshot.md) owns that). The window
compiles in no list of models. Every picker, chip and model name in the window
reads the listing of the gateway the chat is on. A model the listing marks
`unlisted` keeps its name and levels everywhere, and a picker shows it only
while it is the one in use (`pickerModels`).

## Who owns what

| Fact | Owner | How the window learns it |
| --- | --- | --- |
| The models each agent runs, their effort levels and fast mode | the gateway's catalog snapshot | `agents.list`, then each change of `agents.follow` |
| The order of two listings | the gateway, as `(gatewayEpoch, snapshotId)` | carried on every listing |
| The listing a gateway source holds | `gateway-source.ts` (`holdAgents`) | what its current follow tells, and a one-time read only if nothing was written since it was asked (`agentsWrites`) |
| The listing the window holds per gateway | the workspace store, `catalogs[gatewayId]`, written only by `catalogListed` | a `catalog` workspace update; the multi-gateway source names the gateway |
| Which maker a model is grouped under | the gateway's `agents.listDetails` (`catalogProvider`, `modelMaker`) | `learnAgents` holds them and tells watchers only when they change; the store counts each change (`agentsDescribed`, so readers render again), and each gateway source republishes its rows and reads the index again |
| The model a chat runs on | the chat's view: its model as the gateway lists it, else its model under its open agent's maker | `runsOn` in `gateway-source.ts`, one rule for its summary and for a model change |
| Which gateway a chat is on | the chat's qualified id | `parseQualifiedId` |

The sample and seeded windows list `protocol/defaults/agents-listed-fixture.json`
through the in-memory source, the same way: one `catalog` update when a
listener joins. They learn `protocol/defaults/agents-described.json` before
the workspace is built (`learnFixtureAgents`). A test checks that fixture against the compiled catalog.

## Following one gateway

```mermaid
stateDiagram-v2
    [*] --> Unread
    Unread --> Held: first listing (read or frame)
    Held --> Held: change of the current follow, not older
    Held --> Held: read answered with no write since it was asked, not older
    Held --> Held: listing of a new gateway epoch (restart)
    Held --> Held: change of an ended follow (dropped)
    Held --> Held: read overtaken by a write (dropped)
```

The gateway source reads the client's `agents.follow` loop whenever someone
listens. The [follow](../../gateway/follow.md) owns everything about the
connection: it drops what an earlier open brings, goes on after a lost
connection or a slow spell, and ends only when the gateway refuses or the
client is gone. The source then starts another loop on its retry clock, and
leaves the loop when nobody listens.

A listing is taken when no listing is held, when it comes from another
process start than the one held (a restarted gateway counts its snapshots
from 1 again), or when its snapshot is not older than the held one. A
listing that changes nothing the window shows is held without telling anyone.
One that changes the models, or which agent and model a new chat starts on,
is told to the window as a `catalog` update; a change of where new chats
start also asks the window to read the index again, as before.

A new listener is told the held listing at once, so a window that subscribes
after the first read still has it.

## In the window

The store keeps one listing per gateway and replaces it whole on each
`catalog` update. It does not order listings itself: the gateway source is the
one owner of that order, and sends only listings it has taken. Readers take the models where they are needed:

- a chat's composer and its picker: `sessionModels` (the gateway of the
  chat's channel, or of the draft's),
- a new chat in a channel: `channelStartsOn`, from the channel's gateway,
- a new project on a gateway: `gatewayStartsOn`,
- Settings › Groups and the team profile form: the local gateway's listing.

The picker groups the models under each agent's `modelMaker`. A gateway
that lists no model for the agent a chat runs on gives that chat no model to
pick, and the window does not guess one.

## Model

`DesktopCatalogFollow.tla` follows one gateway through snapshot changes, a
change of default agent that keeps the snapshot, a follow that ends, a
gateway restart, changes of an ended follow arriving late, and one
one-time read answered late. Its rules:

- **NeverBackward**: within one process start the window never steps back to
  an older snapshot.
- **NeverAhead**: the window never holds a listing from a later process start
  than the gateway's.
- **Converges**: once the current follow's changes and the read have all
  arrived, the window holds what the gateway lists now, so a change shows
  without a reload.
- **PickerFollowsChatGateway**: a chat's composer shows its own gateway's
  listing.

Five negative controls (`scripts/state-docs/probes/desktop-catalog-follow.mjs`)
each remove one guard (which open a change came from, the write count, the snapshot
order, the epoch reset, the chat's gateway) and each breaks the rule it
protects. `gateway-source.test.ts` ("CATALOG-020: the models the gateway
lists, followed") drives the same orders through the real source, and the
eval story `picker-follows-catalog-change` writes an override and watches the
picker add and drop a model in Chromium and WebKit without a reload.
