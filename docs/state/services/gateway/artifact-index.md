---
id: gateway-artifact-index
title: Index a catalogue's artifacts for the Library
kind: statechart
status: proposed
parent: gateway
summary: The Library's artifact listing in the metadata DB is a copy of each
  chat's committed artifact heads, written only by a drain that reads state,
  never events. A save holding an artifact change only marks the chat owed with
  a fresh token and wakes the drain; the drain reads the heads through
  published_files under the session lock and replaces the chat's rows in one
  transaction, keeping an unchanged head's seq and deleting a removed artifact's
  row, and clears owed only if the token is unchanged. A start check by head
  digest repairs a failed owed write. artifact.library walks rows by seq
  admitting each chat lazily per request and says whole only when nothing is
  owed; an opened mark is shown only through its listing row and admission and
  goes with its row.
sources:
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/artifacts.rs
  - crates/nessa-conversation/src/application/service/publish_file.rs
  - crates/nessa-conversation/src/application/service/artifacts.rs
  - crates/nessa-conversation/src/application/service/unpublish.rs
  - crates/nessa-conversation/src/application/publish_file.rs
  - crates/nessa-conversation/src/application/service.rs
sourceRevision: "3e7d8acc85e0fc00b159ea2148017ab4954d2ec8"
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactIndex.tla
  config: tla/services/gateway/ArtifactIndex.cfg
modelCheck:
  sourceRevision: "3e7d8acc85e0fc00b159ea2148017ab4954d2ec8"
  checker: tlc-1.7.4
  date: 2026-12-12T11:26:11.228Z
  config: tla/services/gateway/ArtifactIndex.cfg
  modelDigest: c1bb36667a3b6082a03e365087e94d23e67c119e229eed39992800ca23b2a192
  states: 1294
  held:
    - Converges
    - WholeOnlyWhenNothingOwed
    - RemovedStaysRemoved
    - WalkNoRepeat
    - WalkMissesNone
    - PagesOnlyWhileShared
    - MarkShownOnlyWhileReadable
    - MarkGoesWithItsRow
    - MarkWrittenOnlyWhenReadable
  broke: []
  unchecked: []
---
# Index a catalogue's artifacts for the Library

The Library lists artifacts across every chat a person can read. Each
artifact lives in its chat's session snapshot, and reading a cold chat's
artifacts loads its whole session, so the Library cannot read every
snapshot on each page. This page owns a cheaper place to read them from:
the `artifact_listing` table in the metadata DB, one row per artifact.

The snapshot stays the owner of every fact, read through the existing head
owner `published_files`. The listing is a copy, and one thing writes it: a
drain that reads the committed heads. A save is only a wake. Nothing carries
an artifact's state from the save to the listing, so no late message can
undo a newer one.

```mermaid
stateDiagram-v2
    [*] --> Owed: save holds an artifact change / owed row with a fresh token, drain woken
    [*] --> Woken: owed write fails / save proceeds, wake held in memory
    Owed --> Owed: commit fails / change stays pending for the next save
    Woken --> Owed: gateway restarts / start check finds the head digest differs
    Owed --> Draining: drain under the session lock / heads and token read
    Woken --> Draining: drain under the session lock / heads read
    Draining --> Listed: rows replaced in one transaction / owed cleared if the token is unchanged
    Draining --> Owed: token changed / drain again
    Listed --> [*]
```

Status: proposed. Nothing on this page is built yet.

## The wake: owed, from the save

A gateway decorator around the injected `SessionStorageLease` (the session
manager's `storage_lease`) sees every save. When a saved batch holds an
artifact change, it writes `artifact_owed(conversation, token)` with a fresh
token from a metadata-DB sequence, then lets the save commit, then wakes the
drain. That includes a change the save did not make: when a publish's own
save fails, the record stays pending and the next save of any kind commits
it, and marks the chat owed for it. The save carries no heads to the
listing.

If the owed write fails, the save still proceeds. The wake is then held in
memory, with that save's token, so the drain still runs and a page still
says the chat is not whole until it has. A gateway stop loses that memory;
the start check below finds the chat.

## The drain

Under the session lock, so no save of the chat sits between its owed write
and its commit, the drain reads the committed snapshot's heads through
`published_files` and the owed token. Then, in one metadata-DB transaction,
it replaces that chat's listing rows:

- An unchanged head keeps its row and its `seq`. Giving it a new one would
  move an unchanged row past a reader's cursor.
- A changed head takes the next `seq`.
- A removed artifact's row is deleted, with its opened marks. Because the
  drain writes what the snapshot says and not what a message said, nothing
  can bring the row back.
- The owed row is cleared only if it still holds the token read. A save
  that landed after the read wrote a newer token, and the chat stays owed
  for the next drain.

One drain of a chat runs at a time. Two at once could land out of order, and
the older read would put back a row the newer one deleted.

## The start check

At start, before any page is read, every chat whose listing keeps an
`artifact head digest` different from its committed snapshot's is marked
owed. This repairs a save whose owed write failed and whose in-memory wake
was lost. The one-time migration marks every chat owed.

## The table

`artifact_listing(conversation, artifact, name, name_folded, media_type,
size, version, recorded_at_ms, actor_kind, turn, seq)`. `seq` comes from the
org store's sequence; a cursor carries the store incarnation, and a stale
cursor is refused. The kind is derived from `media_type` through one
published table beside `media_type_for`, never stored. Rows and marks are
deleted with the chat.

## Paged reads

`artifact.library` walks rows newest first by `seq`, the cursor being the
last row's `seq`. As the walk meets a row of a chat it has not seen in this
request, it admits that chat with Cedar `ArtifactRead` and the gateway's read
admission, memoised for the request only, until the page is full. A share
revoked between two pages stops the next page giving that chat's rows.

`seq` is unique and only grows, so a walk never gives a row twice: a row
written again during the walk takes a newer `seq`, lands above the cursor,
and is seen on the next page-1 fetch. Every row shown with one head for the
whole walk is given. A cursor of `recorded_at` fails on ties: two versions
recorded in one millisecond, split by a page boundary, lose the second
(strictly after) or give one twice (at or after).

The answer says `whole: false` while any admitted chat is owed, or holds an
in-memory wake after a failed owed write. Since the owed row is written
before the commit and cleared only by a drain that read that commit, a chat
with neither is listed exactly as its snapshot says.

## Opened marks

`artifact.opened` is admitted with Cedar `ArtifactRead`. The mark is written
in a transaction that checks admission again: the share is held and the row
is listed. There is no erase on revoke. A mark is shown only through the
join with its listing row and the reader's admission, so a revoked reader's
mark is never shown, and it is deleted when its listing row is deleted.

## Rules the model checks

The model follows one chat and one reader with a share of it. Saves carry a
first version, a second version or an unpublish, two saves in all. Three
parts are followed one at a time, so each fits the state bound: the outbox
(one artifact, an owed write that fails, a commit that fails and leaves its
change pending, a gateway stop at any point, the start check, a drain read
under the lock and written after it); the walk (two artifacts, second
versions landing, a repeated drain over a chat that owes nothing, and a
revoke during a walk of one row a page); and the marks (an open, a revoke,
an unpublish).

| Rule | Meaning |
|---|---|
| `Converges` | Once nothing is owed or in flight, the listing is the snapshot, whatever failed, stopped or landed before. |
| `WholeOnlyWhenNothingOwed` | Whenever the chat is not owed, the listing is its snapshot, so a page that says whole is right. |
| `RemovedStaysRemoved` | Once the listing applied an artifact's removal, it never shows that artifact again. |
| `WalkNoRepeat` | A walk never gives one row twice. |
| `WalkMissesNone` | A finished walk, by a reader still holding the share, gave every row shown with one head for the whole walk. |
| `PagesOnlyWhileShared` | A page gives a row only while the reader holds a share of its chat. |
| `MarkShownOnlyWhileReadable` | An opened mark is shown only while the reader holds the share and the artifact is listed. |
| `MarkGoesWithItsRow` | An opened mark exists only while its listing row does. |
| `MarkWrittenOnlyWhenReadable` | A mark is written only while the reader can read the artifact. |

Each negative control in
[artifact-index.mjs](../../../../scripts/state-docs/probes/artifact-index.mjs)
breaks a rule: no owed row; the listing fed from the heads each save emits
(a late event brings back a removed artifact); owed cleared whatever token
it holds; the drain without the session lock; two drains of one chat at
once; an unchanged head given a new `seq`; no start check; whole after a
failed owed write, and whole while owed; a cursor of `recorded_at`, strict
and inclusive; the chat admitted once per walk instead of once per request;
a mark shown after a revoke; a mark kept after its row is deleted; and a mark
written without checking admission again.

The model leaves out the row's fields other than its head, other chats
(each is admitted and drained on its own), the recent sort and its cursor,
the 60 s mark threshold, the store incarnation in the cursor, chat deletion,
and page size: one row a page has the most page boundaries. It makes no
progress claim.

## Further reading

- [Artifact ids and versions](artifact-versions.md): the records the heads
  are taken from.
- [Delete a file a chat published](output-unpublish.md): the removal that
  deletes a row.
