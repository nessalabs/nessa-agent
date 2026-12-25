---
id: storage-conversation-reset
title: Conversation store reset on an older version
kind: operation
status: implemented
summary: "Nessa starts its local chats again when their stores are from an older
  build, and refuses to touch stores from a newer one."
parent: storage
sources:
  - crates/nessa-conversation-stores/src/infrastructure/store_reset.rs
  - crates/nessa-conversation-stores/src/infrastructure/schema.sql
  - crates/nessa-conversation-stores/src/infrastructure/channels.sql
  - crates/nessa-server/src/composition/leader.rs
diagramLinks: {}
model:
  spec: tla/services/storage/ConversationStoreReset.tla
  config: tla/services/storage/ConversationStoreReset.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T07:24:35.231Z
  config: tla/services/storage/ConversationStoreReset.cfg
  modelDigest: 2af1e8d488f58946de3cbc592f5edeea27f5aed0d76468da4d3ef3ca86bfb036
  states: 106
  held:
    - TypeOK
    - NeverOpensOld
    - NoOrphanSessions
    - NewerPreserved
    - CurrentKept
  broke: []
  unchecked: []
---
# Conversation store reset on an older version

Nessa starts its local chats again when their stores are from an older build,
and refuses to touch stores from a newer one. In alpha there is no upgrade
chain: a chat store written before conversations were keyed by their owner
(a person or a group) is not carried forward.

The conversations folder holds two versioned files, `metadata.sqlite3` and
`channels.sqlite3`, and the session records that belong to them. Before
anything opens them, the gateway reads each file's version. If any file is
older and none is newer, the whole folder is renamed aside in one step and
removed, and the gateway starts with an empty folder. Session records go with
it, so no record is left that names a chat the new metadata does not hold. If
any file is newer, nothing is moved: opening refuses with the version it found,
and a newer build can still read it. A crash at any point leaves either the old
folder in place (the next start resets again) or a moved-aside folder (the next
start removes it).

Metadata version 25 adds the decision helper's tables and columns: the hidden
helper conversation's role, the helper bound to each project and person, the
helper's notes, each ask's screening deadline, verdict and learn markers, and
the helper's screen, send-back, answer, agent and model settings. Starting this
build with version 24 and no newer channels file removes the conversations
folder, including channels and session history.

Metadata version 26 moves the auto-pick setting into the decision helper's
settings, as who settles easy choices and after how long, drops the separate
decision settings table, keeps the changes a person sent to a settled
decision on that decision, and remembers which decision each such message names.
Starting a build at version 26 with version 25 and no newer channels file
removes the conversations folder, including channels and session history.

Metadata version 27 adds what each deletion chose for the chat's artifacts.
Artifacts, their versions and their comments left the session records for the
artifact store, so a session record of version 4 is not read. Starting this
build with version 25 or 26 removes the conversations folder, and the artifacts that
lived in those chats go with it. The artifact store is a file of its own, which
this reset does not touch. The regression `versions_25_and_26_reset_to_version_27`
exercises the reset and reopens an empty store.

The reset is the first thing gateway start does with the folder, before any
service opens a file in it (installed apps, issues, grants, channels,
metadata). A service that opened its file earlier would keep writing to the
removed folder and fail.

```mermaid
stateDiagram-v2
    [*] --> Inspecting: start / read both versions
    Inspecting --> Refused: any file newer / leave everything
    Inspecting --> Resetting: any file older, none newer
    Resetting --> Inspecting: rename folder aside, remove it, create empty folder
    Inspecting --> Opening: all current or absent
    Opening --> Open: create absent files at the current version
    Open --> Open: chats written
```

## Model coverage

Direct model: the metadata and channels files each start absent, older,
current or newer, with session records from the metadata's generation. Reset is
one rename; creating files, removing the moved-aside folder and crashes between
any two steps are separate actions. The model checks that an open store is
never older (`NeverOpensOld`), never keeps session records from an older store
(`NoOrphanSessions`), never moves or changes a newer store (`NewerPreserved`),
and keeps a current store (`CurrentKept`). Negative controls in
`scripts/state-docs/probes/conversation-store-reset.mjs` break each rule.

SQL contents and the individual table shapes are source contracts checked by
the store tests, not model states.
