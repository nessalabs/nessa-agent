---
id: gateway-list-feed
title: Send a chat list as only the rows that changed
kind: statechart
status: implemented
parent: gateway
summary: A list subscription replays every row once, then sends only the rows
  whose change revision passed the boundary it delivered, the rows open here
  whose running turn, plan or questions moved, and the peer caches' rows when
  they changed; a client folds the frames into its list.
sources:
  - docs/state/tla/services/gateway/ListFeed.tla
  - docs/design/record-subscriptions.md
  - crates/nessa-gateway/src/product/subscription/list_feed.rs
  - crates/nessa-conversation/src/application/service/reading/list_feed.rs
  - crates/nessa-conversation-stores/src/infrastructure/store.rs
  - packages/nessa-client/src/protocol/subscription-validate.ts
diagramLinks: {}
model:
  spec: tla/services/gateway/ListFeed.tla
  config: tla/services/gateway/ListFeed.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T02:49:59.242Z
  config: tla/services/gateway/ListFeed.cfg
  modelDigest: 3ac4ab08048a29b5fd5857a80713ea3efb9f30ce8eee670144289f8d6ddb69f3
  states: 883
  held:
    - TypeOK
    - Converges
  broke: []
  unchecked: []
---
# Send a chat list as only the rows that changed

Showing the chat list must never read or send a transcript. The list is the
catalogue's summary rows (title, preview, times, channel, ask) plus a few live
facts of the chats open on this gateway (a running turn, its plan, its
questions). A transcript is read only when a chat is opened, through its own
`conversation.subscribe`.

Before this, every change to any chat sent the whole list again (up to 64 KB),
and a list too big for one frame made the window walk `conversation.observe`
over the whole catalogue. On the large demo (246 chats) one rename cost about
163 KB on the socket. Now it is one frame with one row.

## Who owns what

| Fact | Owner |
|---|---|
| A row's change revision, and the catalogue's incarnation and head | the conversation store (`conversations.change_revision`, `catalogue_owners.head`, `catalogue_identity`) |
| The rows changed past a revision and no later than the head the pass's first page saw, paged by `(revision, id)` | `ConversationListing::changes` in the store, one transaction per page; the head travels in the page cursor (`ChangeCursor::until`) |
| Whether the caller may see a row | `ConversationService::list_changes` (the policy and reached catalogues), a row it may not see sent as a removal |
| A row's live facts | `ConversationService::live_list_rows`, read from the open session's committed snapshot in place |
| What this subscription delivered: each catalogue's mark, a digest per row held, the shared rows held, the chats open at the last pass | `ListFeed` in the gateway, one per subscription |
| The list the client shows | the client's fold (`listFold` in `@nessa/client`, `GatewaySubscriptions` on the phone) |

## One subscription

```mermaid
stateDiagram-v2
    [*] --> Replay: subscribe
    Replay --> Follow: the replay's last frame is sent
    Follow --> Follow: a wake, then a pass sends what changed (or nothing)
    Follow --> Follow: new incarnation, other groups, or a paired reader - read every row, send the difference
    Follow --> [*]: lagging, lost socket, refused
```

A pass reads, then sends. Its first page takes the catalogue's head, and the
pass reads only changes up to that head, page by page, while the store keeps
writing. A chat written again during the walk (archived, deleted, moved to
another owner) moves past that head and is left to the next pass, so a pass
never meets a chat twice and never counts a change it did not read. The head
the walk was bounded by is the boundary it delivers. A pass that sees a
catalogue's incarnation move while it pages starts over reading every row.

The first pass is the replay: every row, newest first, cut into frames that
each fit the socket's bound. Only its first frame says `replace` and only its
last says `complete`. Every later pass is sent the same way without
`replace`. A client applies frames in order and shows the list on each
`complete` frame; during a replay it keeps showing what it held, so a
re-subscribe never flickers.

Removals are explicit: a row deleted, archived the other way, moved to an
owner the caller does not reach, or no longer shared is named in `removed`.
A pass that cannot say what changed (a new store incarnation, a change in the
groups the caller reaches, or a paired reader whose policy can move without a
revision) reads every row and sends rows that differ from what it sent, plus
a removal for each held row it no longer lists.

## What the model checks

`ListFeed.tla` models the store (rows with a revision and a listed flag, a
reset to a new incarnation), the feed (marks, boundary, replay, and a walk
that meets one change at a time up to the head its first page saw while the
store writes), the channel, and the client's fold. `Converges` says that with nothing left to send, the
client holds exactly what the store lists. Live facts move no revision and
are covered by the gateway's socket tests instead.

Controls that break it, in `scripts/state-docs/probes/list-feed.mjs`:

- the boundary is the head at send time rather than the head the walk was
  bounded by: a chat archived, deleted or moved away during the walk is
  counted as delivered and never sent;
- a `replace` frame is applied as a change, so rows not named survive.

The CI configuration is one row with two revisions, under the checker's cap
of 2,000 states. Run locally, the model with two rows, two revisions and two
frames in flight, and with two rows and three revisions, holds.
