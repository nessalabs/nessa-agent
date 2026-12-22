---
id: storage-conversation-reset
title: Conversation stores from an older version
kind: operation
status: implemented
summary: "Nessa carries chats from an older build forward, starts them again
  only when they are older than any step it has, and refuses stores from a newer
  one."
parent: storage
sources:
  - crates/nessa-conversation/src/infrastructure/store_reset.rs
  - crates/nessa-conversation/src/infrastructure/schema.sql
  - crates/nessa-conversation/src/infrastructure/store.rs
  - crates/nessa-conversation/src/infrastructure/store/metadata_from_24.sql
  - crates/nessa-conversation/src/infrastructure/store/metadata_from_25.sql
  - crates/nessa-conversation/src/infrastructure/channels.sql
  - crates/nessa-server/src/composition/leader.rs
diagramLinks: {}
model:
  spec: tla/services/storage/ConversationStoreReset.tla
  config: tla/services/storage/ConversationStoreReset.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-22T21:55:46.835Z
  config: tla/services/storage/ConversationStoreReset.cfg
  modelDigest: 20b83859cef3ad8d31927386a067030da95d32db171daa54a57d10496adec29f
  states: 163
  held:
    - TypeOK
    - NeverOpensOld
    - NoOrphanSessions
    - NewerPreserved
    - CurrentKept
    - SteppedKept
  broke: []
  unchecked: []
---
# Conversation stores from an older version

Nessa carries chats an older build wrote forward to this build's version. It
starts them again only when a store is older than every step it has, and it
refuses to touch stores from a newer build. Metadata is carried forward from
version 24. The channels file has had no change since version 14, so it has no
step yet.

The conversations folder holds two versioned files, `metadata.sqlite3` and
`channels.sqlite3`, and the session records that belong to them. Before
anything opens them, the gateway reads each file's version. A file at this
build's version, or at one a step starts from, is kept. Opening it runs every
step from there in one transaction, so a crash or a failed step leaves the
version and rows it had. Session records keep their own version and are not
touched.

If any file is older than its first step and none is newer, the whole folder is
renamed aside in one step and removed, and the gateway starts with an empty
folder. Session records go with it, so no record is left that names a chat the
new metadata does not hold. If any file is newer, nothing is moved: opening
refuses with the version it found, and a newer build can still read it. A crash
at any point leaves either the old folder in place (the next start resets
again) or a moved-aside folder (the next start removes it).

What the metadata steps do beyond adding what each version added:

- **24 to 25** marks the decisions and reasons already recorded as read by the
  decision helper, so it is not owed a turn for each old one.
- **25 to 26** moves who settles easy choices, and after how long, from the
  separate decision settings into the decision helper's settings.

A change to either definition needs a new version and a step. The tests hold an
upgraded file to the shape a new one is given, so a change with neither fails
(`an_upgraded_file_has_the_shape_a_new_one_is_given`,
`a_channels_file_changes_shape_only_with_its_version_and_a_step`).

The reset is the first thing gateway start does with the folder, before any
service opens a file in it (installed apps, issues, grants, channels,
metadata). A service that opened its file earlier would keep writing to the
removed folder and fail.

```mermaid
stateDiagram-v2
    [*] --> Inspecting: start / read both versions
    Inspecting --> Refused: any file newer / leave everything
    Inspecting --> Resetting: any file older than its first step, none newer
    Resetting --> Inspecting: rename folder aside, remove it, create empty folder
    Inspecting --> Opening: all current, absent, or with a step forward
    Opening --> Opening: carry channels, then metadata, forward
    Opening --> Refused: a step fails / the file keeps its version and rows
    Opening --> Open: create absent files at the current version
    Open --> Open: chats written
```

## Model coverage

Direct model: the metadata and channels files each start absent, older than
every step, older with a step, current or newer, with session records from the
metadata's generation. Carrying a file forward is one action. Reset is one
rename; creating files, removing the moved-aside folder and crashes between
any two steps are separate actions. The model checks that an open store is
never older (`NeverOpensOld`), never keeps session records from an older store
(`NoOrphanSessions`), never moves or changes a newer store (`NewerPreserved`),
keeps a current store (`CurrentKept`), and keeps the chats and session records
of a store that has a step forward (`SteppedKept`). A step that fails stops the
start and changes nothing, so it is the same state as before the step. Negative controls in
`scripts/state-docs/probes/conversation-store-reset.mjs` break each rule.

SQL contents and the individual table shapes are source contracts checked by
the store tests, not model states.
