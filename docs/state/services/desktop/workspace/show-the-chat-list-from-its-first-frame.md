---
id: desktop-workspace-list-first-rows
title: Show the chat list from its first frame
kind: statechart
status: implemented
parent: desktop-workspace
summary: On the first load the window shows each row as its replay frame arrives
  and opens the workspace on the first frame, asking for channels alongside the
  list; after the first complete list it shows only whole lists, and a resync
  index waits for one.
sources:
  - docs/state/tla/services/desktop/workspace/ListFirstRows.tla
  - packages/nessa-client/src/protocol/subscription-validate.ts
  - packages/nessa-client/src/presentation/subscription-api.ts
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ListFirstRows.tla
  config: tla/services/desktop/workspace/ListFirstRows.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T00:03:01.252Z
  config: tla/services/desktop/workspace/ListFirstRows.cfg
  modelDigest: 695e9adc3c6c1213187ef00fca6ba932c9ad42e2ceb909f3fec8e4016db99ba0
  states: 710
  held:
    - TypeOK
    - Converges
    - ResyncWhole
    - ShownWhole
  broke: []
  unchecked: []
---
# Show the chat list from its first frame

The gateway sends a list as a replay cut into frames, newest first, then
only what changes ([gateway-list-feed](../../gateway/list-feed.md)). Before
this, the window opened the workspace only once the whole replay was applied
and then asked the gateway for its channels. On the large demo the first
frame was in at about 480 ms and the first row was on screen at about 900 ms.

Now, on the first load only:

- the client hands the window each replay frame's rows as they arrive, and
  the window shows them;
- the workspace index answers on the first frame, with the channels read at
  the same time as the list;
- the rest of the replay arrives as session updates.

After the window has once held a complete list it shows only complete lists.
A replay after a reconnect keeps the list on screen until its last frame, so
the list never empties and fills again. An index read as a resync waits for
a complete list, because a resync takes out every session its index does not
name.

## Who owns what

| Fact | Owner |
|---|---|
| The rows folded so far and whether a replay is under way | `listFold` in `@nessa/client` |
| Whether the window has ever held a complete list, and whether the index has answered | the gateway workspace source (`gateway-source.ts`) |
| What the workspace shows | the workspace store, fed by the index and session updates |

```mermaid
stateDiagram-v2
    [*] --> FirstReplay: subscribe
    FirstReplay --> FirstReplay: a frame - show its rows, the first answers the index
    FirstReplay --> Whole: the complete frame - show the whole list
    Whole --> Whole: a complete change frame - show it
    Whole --> Replaying: reconnect
    Replaying --> Replaying: a frame - keep showing the last whole list
    Replaying --> Whole: the complete frame - show the whole list
```

## What the model checks

`ListFirstRows.tla` models the store's listed rows, the gateway's replay
(one row a frame) and change frames, a reconnect, the client's fold, what
the window shows, and the workspace index.

- `Converges`: with nothing left to send, the window shows what the store
  lists.
- `ShownWhole`: once the window has held a complete list, what it shows is
  always a complete list.
- `ResyncWhole`: an index after the first one is never read from a list
  under replay.

Controls that break it, in `scripts/state-docs/probes/list-first-rows.mjs`:

- a resync index may answer mid-replay (breaks `ResyncWhole`);
- the window shows every frame's fold, not only complete ones after the
  first (breaks `ShownWhole`).
