---
id: gateway-follow-list
title: Follow the chat list
kind: statechart
status: implemented
parent: gateway
summary: A follow of the list tells every chat once, then only the rows that
  changed or left in any catalogue the person reads, with a place that names how
  far each catalogue was read; what runs and shared chats are told as facts.
sources:
  - docs/state/tla/services/gateway/ListWalk.tla
  - design/features/gateway/following.md
  - crates/nessa-gateway-sessions/src/following/list.rs
  - crates/nessa-gateway-sessions/src/following/list_place.rs
  - crates/nessa-conversation/src/application/service/reading/list_feed.rs
  - packages/nessa-client/src/protocol/held-conversation-list.ts
diagramLinks: {}
model:
  spec: tla/services/gateway/ListWalk.tla
  config: tla/services/gateway/ListWalk.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T19:22:41.957Z
  config: tla/services/gateway/ListWalk.cfg
  modelDigest: ce5389b326bdc99c75f820a8b4bf7d84d7cc5e83300c290d86f9bdfd33597133
  states: 552
  held:
    - TypeOK
    - Converges
  broke: []
  unchecked: []
---
# Follow the chat list

Showing the chat list never reads a transcript. `sessions.followList` tells the
catalogue's rows (title, preview, times, project, ask), and two things no stored
change records: which chats run now, and the chats other gateways share. It is one of
the [followed things](../../../../design/features/gateway/following.md), so
starting, catching up and ending work as for all of them.

## Who owns what

| Fact | Owner |
|---|---|
| A row's change number, the catalogue's newest number and the store's name | the conversation store |
| The rows changed since a number, in pages up to the number the first page saw | `ConversationListing::changes` in the store |
| Which catalogues the person reads, and whether they may see a row | `ConversationService` |
| How far the caller has read each catalogue | the place, which the caller keeps |
| The rows as they are shown | `heldConversationList` in the client |

## One read

```mermaid
stateDiagram-v2
    [*] --> Start: no place, or one that no longer counts
    [*] --> Walk: a place that counts
    Start --> Told: every chat once, newest first, in parts
    Walk --> Look: what changed in each catalogue after its mark
    Look --> Told: a chat that left one catalogue is looked up in the others
    Told --> Rest: the place names the numbers the walk met
    Rest --> Walk: a change, or a minute has passed
    Rest --> Start: other catalogues, other grants or another store
```

A person reads their own chats and those of each of their teams, and each catalogue
counts its own changes. The walk goes through them one after the other. A chat that
moves between them meanwhile may be found in both or in neither. So a chat that
left one is looked up once more before it is told as gone, and the place names only the
numbers the walk met. What was written later is found by the next read.

A program without the everywhere right reads two kinds of catalogue in part: the
person's, and that of each team one of its chats was given to. The store gives it only
the rows of chats made for it, removals too, so it never learns another chat's id, and
another chat's damaged row can't break its list.

Each change after the start has a place of its own. A follow that is cut goes on
after the last change taken. No two changes of a catalogue have the same number,
also not one that moves a chat out of it, so each leads on. When the reader has so many
catalogues that the numbers don't fit in a place, a cut on the way starts afresh.

What runs and the shared chats are told whole and before the rows, so that a running
chat is never shown as idle first. A list of shared chats that could not be read whole says so, and
is read again after five seconds.

A device is told only the chats it was granted. Its place also names its grants, so a
change of them is a fresh start. Every place names the access rules the gateway was built
with, for the same reason.

When one chat on the way out may not be read any more, or was deleted during the read, the
follow ends with `again` and the next read leaves it out. Whether the reader may
list at all is asked first at each read, and that refusal is for good.

## What the model checks

`ListWalk.tla` has one chat, two catalogues, writes at any moment, and a connection that
breaks between any two changes. `Converges` says that with nothing left to read, the
client shows the chat exactly when a catalogue lists it. That a start in parts is
right while its rows change is [checked once for every source](follow-start.md), and so
are facts [without a place](follow-live.md).

Controls that break it, in `scripts/state-docs/probes/follow-list.mjs`:

- a chat that left one catalogue is told as gone without a look at the others;
- the place names the newest numbers instead of those the walk met.

With one chat the model can't tell a wrong place on a change from a right one. The
shared tests of every source (`log_contract`) go on from each change's place.
