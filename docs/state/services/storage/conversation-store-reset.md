---
id: storage-conversation-reset
title: Conversation store reset on an older version
kind: operation
status: implemented
summary: "Nessa carries its local chats forward when an upgrade step reaches
  their stores, starts them again when they are from before the first version it
  keeps, and refuses to touch stores from a newer build."
parent: storage
sources:
  - crates/nessa-conversation-stores/src/infrastructure/store_reset.rs
  - crates/nessa-conversation-stores/src/infrastructure/schema.sql
  - crates/nessa-conversation-stores/src/infrastructure/schema_from_27.sql
  - crates/nessa-conversation-stores/src/infrastructure/channels.sql
  - crates/nessa-conversation-stores/src/infrastructure/channels_from_14.sql
  - crates/nessa-server/src/composition/leader.rs
diagramLinks: {}
model:
  spec: tla/services/storage/ConversationStoreReset.tla
  config: tla/services/storage/ConversationStoreReset.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-28T20:59:14.882Z
  config: tla/services/storage/ConversationStoreReset.cfg
  modelDigest: a1eaf60a7026619796d49fac573d6988f509c4870a1b0cdee81c133167cc9a7f
  states: 163
  held:
    - TypeOK
    - NeverOpensOld
    - NoOrphanSessions
    - NewerPreserved
    - CurrentKept
    - NearKept
  broke: []
  unchecked: []
---
# Conversation store reset on an older version

Nessa starts its local chats again when their stores are from before the first
version it keeps, and refuses to touch stores from a newer one. That version is
stated beside each schema, 27 for metadata and 14 for channels, and does not
move when the schema's does: a schema that no unbroken steps reach from there
opens nothing, so a forgotten step fails every test of the store instead of
deleting chats ([saved data](../../../../design/features/gateway/saved-data.md)). A
store at a version some step starts from is brought to the current version in
place and keeps what it holds. Each file has one such step: channels from 14 to
15, metadata from 27 to 28.

The conversations folder holds two versioned files, `metadata.sqlite3` and
`channels.sqlite3`, and the session records that belong to them. Before
anything opens them, the gateway reads each file's version. A file at a version
it keeps counts as current here, and its own open upgrades it. If
any file is from before that and none is newer, the whole folder is renamed aside in
one step and removed, and the gateway starts with an empty folder. Session
records go with it, so no record is left that names a chat the new metadata does not hold. If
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
this reset does not touch. The regression
`versions_25_and_26_start_again_at_the_current_version` exercises the reset and reopens an empty store.

Metadata version 28 adds the chat a [side chat](../../../../design/features/desktop/side-chat.md)
belongs to. Version 27 is carried forward: every chat stays, and none of them is
a side chat. The regression
`spec_sidechat_004_version_27_gains_side_chats_and_keeps_its_chats` runs it on
the version 27 schema.

Channels version 15 adds the agents a person picked for each step of the work,
and what a coordinator was told about them when it started. Version 14 is carried
forward: the projects, their chats and their settings stay, and no step has a
pick yet. The regression
`a_channels_file_an_upgrade_reaches_keeps_its_folder_and_its_rows` runs it on the
version 14 schema.

The reset is the first thing gateway start does with the folder, before any
service opens a file in it (installed apps, issues, grants, channels,
metadata). A service that opened its file earlier would keep writing to the
removed folder and fail.

```mermaid
stateDiagram-v2
    [*] --> Inspecting: start / read both versions
    Inspecting --> Refused: any file newer / leave everything
    Inspecting --> Resetting: any file from before the first kept version, none newer
    Resetting --> Inspecting: rename folder aside, remove it, create empty folder
    Inspecting --> Opening: all current, absent or reached by an upgrade
    Opening --> Open: create absent files, upgrade the rest to the current version
    Open --> Open: chats written
```

## Model coverage

Direct model: the metadata and channels files each start absent, older,
at a version an upgrade reaches, current or newer, with session records from the
metadata's generation. Reset is
one rename; creating files, removing the moved-aside folder and crashes between
any two steps are separate actions. The model checks that an open store is
never older (`NeverOpensOld`), never keeps session records from an older store
(`NoOrphanSessions`), never moves or changes a newer store (`NewerPreserved`),
keeps a current store (`CurrentKept`), and keeps the chats of a store that an
upgrade reaches (`NearKept`). Negative controls in
`scripts/state-docs/probes/conversation-store-reset.mjs` break each rule.

SQL contents and the individual table shapes are source contracts checked by
the store tests, not model states.
