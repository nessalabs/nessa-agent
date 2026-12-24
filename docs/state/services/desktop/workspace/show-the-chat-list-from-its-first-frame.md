---
id: desktop-workspace-list-first-rows
title: Show the chat list from its first frame
kind: statechart
status: implemented
parent: desktop-workspace
summary: On the first load the window shows the chats of each part as it
  arrives and opens the workspace on the first one, asking for projects alongside
  the list; later it shows only whole lists, and a resync index waits for one.
sources:
  - design/features/gateway/following.md
  - packages/nessa-client/src/protocol/held-conversation-list.ts
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
diagramLinks: {}
---
# Show the chat list from its first frame

The gateway tells a list in parts, newest first, then only what changes
([follow the chat list](../../gateway/follow-list.md)). On the first load only:

- the window shows the chats of each part as it arrives;
- the workspace index answers on the first part, with the projects read at the
  same time as the list;
- the rest of the list arrives as session updates.

Once the window has held a whole list, a later start is given to it in one piece, so
the list never empties and fills again after a reconnect. An index read as a resync
waits for a whole list, because a resync takes out every session its index does not name.

## Who owns what

| Fact | Owner |
|---|---|
| Whether a start is given in parts or in one piece | the client's follow (FOLLOW-003, FOLLOW-007) |
| Whether the index has answered | the gateway workspace source (`gateway-source.ts`) |
| What the workspace shows | the workspace store, fed by the index and session updates |

```mermaid
stateDiagram-v2
    [*] --> FirstLoad: follow
    FirstLoad --> FirstLoad: a part - show its chats, the first answers the index
    FirstLoad --> Whole: the last part - the list is live
    Whole --> Whole: a change - show it
    Whole --> Waiting: reconnect
    Waiting --> Waiting: keep showing the last whole list
    Waiting --> Whole: what changed, or a whole new list
```

`gateway-source.test.ts` covers the window's part.
