---
id: gateway-artifact-index
title: Index a catalogue's artifacts for the Library
kind: statechart
status: implemented
parent: gateway
summary: The Library's artifact listing, in its own file, is a copy of each
  chat's committed artifact heads, written only by a drain that reads state,
  never events. A write that can change a chat's artifacts takes the listing's
  lock of the chat, marks it owed with a fresh token, and runs to its end
  holding the lock, or is refused when the mark cannot be written; the drain
  reads the token and the heads under that lock and replaces the chat's rows in
  one transaction, keeping an unchanged head's seq and deleting a removed
  artifact's row, and clears owed only if the token is unchanged. A new listing
  file is seeded with every chat owed. artifact.library walks rows by seq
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
  - crates/nessa-conversation/src/application/artifact_listing/mod.rs
  - crates/nessa-conversation/src/application/artifact_listing/storage.rs
  - crates/nessa-conversation/src/application/service/artifact_listing.rs
  - crates/nessa-conversation/src/application/service/artifact_library.rs
  - crates/nessa-conversation/src/application/service/artifact_opened.rs
  - crates/nessa-gateway/src/product/artifact_library.rs
  - crates/nessa-conversation/src/infrastructure/artifact_listing.rs
  - crates/nessa-conversation/src/infrastructure/artifact_listing.sql
  - crates/nessa-server/src/composition/local_auth.rs
  - crates/nessa-server/src/composition/restore_command.rs
sourceRevision: "8614bbe716071d1a4b4afe9445ae3036ecae8943"
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactIndex.tla
  config: tla/services/gateway/ArtifactIndex.cfg
modelCheck:
  sourceRevision: "544879f7e39425e48c30e266e64586f92fdf9edf"
  checker: tlc-1.7.4
  date: 2026-12-12T22:23:34.821Z
  config: tla/services/gateway/ArtifactIndex.cfg
  modelDigest: 3015f062ed8b21fcb6057ef1316ca9afed0876b37607909c4cfa6198fbdcce53
  states: 1402
  held:
    - Converges
    - WholeOnlyWhenNothingOwed
    - RemovedStaysRemoved
    - WalkNoRepeat
    - WalkMissesNone
    - PagesOnlyWhileShared
    - MarkShownOnlyWhileReadable
    - MarkGoesWithItsRow
    - MarkWrittenOnlyWhileListed
  broke: []
  unchecked: []
---
# Index a catalogue's artifacts for the Library

The Library lists artifacts across every chat a person can read. Each
artifact lives in its chat's session snapshot, and reading a cold chat's
artifacts loads its whole session, so the Library cannot read every
snapshot on each page. This page owns a cheaper place to read them from:
the `artifact_listing` table in its own file,
`conversations/artifact-listing.sqlite3`, one row per artifact.

The snapshot stays the owner of every fact, read through the existing head
owner `published_files`. The listing is a copy, and one thing writes it: a
drain that reads the committed heads. A save is only a wake. Nothing carries
an artifact's state from the save to the listing, so no late message can
undo a newer one.

```mermaid
stateDiagram-v2
    [*] --> Owed: write that can change artifacts / chat lock taken, owed row with a fresh token
    [*] --> Refused: owed row cannot be written / write refused, change stays pending
    Owed --> Owed: inner write fails / change stays pending for the next save
    Owed --> Committed: inner write ends, lock still held / lock let go, drain woken
    Committed --> Draining: drain takes the chat lock / token and heads read, lock let go
    Draining --> Listed: rows replaced in one transaction / owed cleared if the token is unchanged
    Draining --> Owed: token changed / drain again
    Listed --> [*]
```

Status: implemented for the listing (phase 3a-i), `artifact.library`
(phase 3a-ii) and opened marks (phase 3b). The Recents order and its cursor
are [their own page](artifact-recents.md).

## The wake: owed, from the write

`ListingStorage`, a decorator around the conversation service's
`SessionStorage`, sees every write. A write that can change a chat's
artifacts is a save whose units hold `SessionChange::Artifact` or
`SessionChange::ArtifactRemoved`, a lease's `erase`, or the backend's
`discard_unreadable`. A save that failed keeps its units pending and the SDK
sends them again with its next save, so the next save of any kind carries an
earlier artifact change and marks the chat owed for it.

Two writes go around the decorator, both after an accepted restore:

- Opening a deferred chat that is not fetched yet fetches its history and
  merges it straight into the session file (`GatewayDeferredOpen`), and a
  deferred chat fenced by a delete loses its imported stream. The service
  runs such an open preparation through the same owed write
  (`ArtifactListingIndex::owed_write`), so a chat the seed drained while its
  history was still deferred is owed again before the merge and drained once
  it ends. A mark that cannot be written refuses the open. The preparation
  says first whether it would write (`OpenPreparation::writes`, answered
  from the same decision its open acts on); an open, a view or an event read
  of any other chat marks nothing. A delete fenced between that answer and
  the open removes the stream unmarked; its erase, or the next start, marks
  the chat. The model has no such ask-then-mark step: it treats every such
  write as marked.
- Each start of a restored gateway removes, before it listens, the stream of
  every chat with a deletion row (`exclude_deleted_streams`), and a deletion
  left unfinished then finds no history to erase. So at every start, before
  the service runs, the listing marks owed each chat with a deletion row that
  still has listed rows (`ArtifactListingIndex::owe_deleted`); drained, it
  lists nothing.

For each such write the decorator takes the listing's own lock of the chat
(one async mutex per chat, kept while anyone holds it; not a gate of
`ConversationRecords` nor the SDK session's lock, because the decorator sits
below the service, under every lease and erase, and an erase or a discard can
run on a chat that is not loaded), writes
`artifact_owed(conversation, token)` with a fresh token from the file's
sequence, runs the inner write in a task of its own that holds the lock until
the write ends, even if its caller stops waiting, and then wakes the drain.

If the owed row cannot be written, the write is refused with
`StorageError::Io`, and a refused save's change stays pending. So the
snapshot never moves past what the listing knows it owes. There is no
in-memory wake that outlives a stop, and no head digest: the owed row is the
one freshness owner.

## The drain

`ConversationService::run_artifact_listing`, one task per gateway, takes
every owed chat, then each chat a write wakes it for, and looks again at
least every 30 s. A chat whose drain fails (its history is of another
version, damaged, or its freshness not known yet; or the listing could not be
written) keeps its last rows and stays owed. It is tried again at once when
a write marks it with a new token, and otherwise after a wait that starts at
30 s and doubles to 10 min, with one warning per run of failures. That pacing
is in memory only; a restart tries every owed chat again. It drains one chat
at a time; two drains of one chat at once could land out of
order, and the older read would put back a row the newer one deleted.

Under the chat's lock, so no write of the chat sits between its owed mark
and its end, the drain reads the owed token and the committed snapshot's
heads through `committed_artifacts`. It waits at most 5 s for the lock: a
write still running past that leaves the chat owed for a later pass, so one
stuck save never stops the drain of every other chat. It lets the lock go,
then, in one transaction, replaces that chat's listing rows:

- An unchanged head (same version, digest and app) keeps its row and its
  `seq`.
  Giving it a new one would move an unchanged row past a reader's cursor.
- A changed head takes the next `seq`, in the order the snapshot published
  the heads.
- A removed artifact's row is deleted, with its opened marks. Because the
  drain writes what the snapshot says and not what a message said, nothing
  can bring the row back. A chat with no history left (erased, discarded or
  never saved) lists nothing.
- The owed row is cleared only if it still holds the token read. A write
  that marked the chat after the read wrote a newer token, and the chat
  stays owed for the next drain.

## The file, and a new one

The listing is a cache of the snapshots, so it is not kept across backups
or resets. A file that is absent, of a version no upgrade starts from, or
that SQLite cannot read is removed and made again with a new incarnation.
A version 3 file (before `app`) is upgraded instead, in the transaction that
opens it, because `artifact_opened` holds people's opened marks, which no
snapshot can give back: the step adds `app` as the new file has it and marks
every listed chat owed with a fresh token, and since the drain counts a head
whose `app` differs as changed, the drain gives each row its app. Before the
gateway serves anything, it marks every chat its metadata holds owed in the
transaction that records the file seeded (`listing_identity.seeded`), once
per file. One rule covers the first run, a restore (a backup does not copy
the file), a reset of the conversations folder, and a file of another
version.

On a shared store (a team deployment's Postgres under one leader) no listing
is bound: the replicas would each keep their own file, and `seq` would not be
unique across them. There nothing lists artifacts across chats until the
listing has a Postgres adapter.

## The table

`artifact_listing(conversation, artifact, name, name_folded, media_type,
size, version, digest, recorded_at_ms, actor_kind, app, turn, seq)`. `app`
is the installed app that saved the head for the person (its source app,
PLUGIN-010), absent for any other source. `seq` comes
from the file's own sequence; a cursor carries the file's incarnation, and a
stale cursor is refused. The kind is derived from `media_type` through one
published table beside `media_type_for` (`artifact_kind`), never stored. Its
"document" and "page" mean what the chat's artifact chip means (Markdown and
HTML), held there by a test. `media_type_for` now names Word, Excel and
PowerPoint files; ones published before that keep `application/octet-stream`
and list as other.

## Paged reads

`artifact.library` walks rows newest first by `seq`. Its cursor is the file's
incarnation and the last row's `seq`; a cursor from another incarnation (the
file was made again since) is refused with `invalid_request`, and the reader
starts from the top. A person's own window may call it, and a plugin
with a right to artifacts, which is given only the rows that right reaches. Any
other reader (an agent, a guest) is refused, because the read spans every chat
the caller can open. A gateway with no listing bound (a shared store)
answers `method_unavailable`.

As the walk meets a row of a chat it has not seen in this request, it admits
that chat with Cedar `ArtifactRead` for the person and the gateway's read
admission, memoised for the request only. Cedar is the one authority on who
reads a chat: the walk does not first gather candidate chats from the chat
list or the share list, so a chat shared to the person is admitted the same
way as one they own, and a share whose `endsAtMs` has passed admits nothing.
A share revoked between two pages stops the next page giving that chat's
rows. The row's reach comes from the policy that allowed it: `own` or `group`
when the owner rule allowed it (by whether the owner is the person or a
group), `share` when the share rule did; a test holds that every person
permit of `artifact.read` is one of the two. Nothing about a chat that is not admitted is
counted or returned.

The filters (`channelId`, where `default` holds chats placed in no other
channel, `reach`, `kind`) apply to admitted rows; `query`
is at most 128 characters, folded by the same fold as the stored name (lower
case, a final sigma as sigma), and matched as plain text inside the folded
name of each row the page reads, so a query that matches nothing still reads
a bounded page.

A first page (no cursor) also names `kinds`: the kinds of every listed
artifact that passes every filter but `kind`, in the catalog's order, so a
client's Type filter can offer only kinds there is something of, and
picking one never hides the rest. They are counted per chat, not by the
page's walk: the listing gives each chat's distinct media types (the name
query applied), each chat is admitted as the walk admits it, and the reach
and project filters apply per chat. So the answer stays whole however many
artifacts a chat holds, and the page's walk still stops at a full page. A
gateway listing more than 65,536 artifacts in all, whatever the query
matches, or with more than 4,096 chats holding a listed artifact that matches
the query (readable or not), or with one among them the policy could not
decide, names none rather than a part. Counting them changes neither
`whole` nor the rows. Later pages name none. The same count names `apps`:
the apps that saved an artifact passing every filter but `app`, by id, so a
client's App filter offers only apps there is something of (PLUGIN-010); a
page that would name more than 64 names none.

Work per page is bounded: at most 200 rows (50 by default), at most 48 KiB
of rows (the gateway cuts the page and names the last row it kept as
`next`), and at most 4,096 listing rows read; a first page also reads the
at most 65,536 listed artifacts and admits at most 4,096 chats, to name
`kinds`; it first counts the listing up to that bound, so a query that
matches nothing never reads past it. A page that reaches the read
bound before it fills may be short, or empty, with `next` set: the reader
asks again from `next`. So a person who can read few of very many chats
still gets each page in bounded time. The cost is that the cursor's `seq`,
which counts every listed row of the gateway, says how many rows were listed
between two positions; it never says whose, or which chat's. A chat the
policy cannot decide (a share lookup that fails) is skipped and the page
says `whole: false`.

`seq` is unique and only grows, so a walk never gives a row twice: a row
written again during the walk takes a newer `seq`, lands above the cursor,
and is seen on the next page-1 fetch. Every row shown with one head for the
whole walk is given. A cursor of `recorded_at` fails on ties: two versions
recorded in one millisecond, split by a page boundary, lose the second
(strictly after) or give one twice (at or after).

The answer says `whole: false` while any chat the caller is admitted to is
owed. Since the owed row is written before the write and cleared only by a
drain that read its end, a chat that is not owed is listed exactly as its
snapshot says. Telling also takes admitting each owed chat, so a page that
would admit more than 4,096 owed chats says `whole: false` without asking:
that many owed chats means a new file is still being drained.

The bounds are published by the schema and catalogued in
[limits](../../../limits.md).

## Opened marks

How a mark is written and how marks order the Library is
[artifact-recents.md](artifact-recents.md). This page owns where they are
shown and how long they last. There is no erase on revoke. A mark is shown
only through the join with its listing row and the reader's admission, so a
revoked reader's mark is never shown, and the drain deletes it in the
transaction that deletes its listing row.

Marks live in the listing file beside their rows. A new file drops them, and
a backup does not carry them: they are a hint for the recent sort, not a
record.

## Rules the model checks

The model follows one chat and one reader with a share of it. Saves carry a
first version, a second version or an unpublish, two writes in all. Three
parts are followed one at a time, so each fits the state bound: the outbox
(one artifact, an owed write that fails and refuses its write, a commit that
fails and leaves its change pending, an erase or discard and its failure, a
gateway stop at any point, a new listing file with any restored snapshot,
and a drain read under the lock and written after it); the walk (two
artifacts, second versions landing, a repeated drain over a chat that owes
nothing, and a revoke during a walk of one row a page); the remake (a walk
that has a cursor when the file is made again, the next page refused); and
the marks (an open, a revoke, an unpublish).

| Rule | Meaning |
|---|---|
| `Converges` | Once nothing is owed or in flight, the listing is the snapshot, whatever failed, stopped or landed before. |
| `WholeOnlyWhenNothingOwed` | Whenever the chat is not owed, the listing is its snapshot, so a page that says whole is right. |
| `RemovedStaysRemoved` | Once the listing applied an artifact's removal, it never shows that artifact again. |
| `WalkNoRepeat` | A walk never gives one row twice, also across a file made again (its cursor is refused). |
| `WalkMissesNone` | A finished walk, by a reader still holding the share, gave every row shown with one head for the whole walk. |
| `PagesOnlyWhileShared` | A page gives a row only while the reader holds a share of its chat. |
| `MarkShownOnlyWhileReadable` | An opened mark is shown only while the reader holds the share and the artifact is listed. |
| `MarkGoesWithItsRow` | An opened mark exists only while its listing row does. |
| `MarkWrittenOnlyWhileListed` | A mark is written only while its row is listed. |

Each negative control in
[artifact-index.mjs](../../../../scripts/state-docs/probes/artifact-index.mjs)
breaks a rule: no owed row; a save that goes on when its owed mark fails;
the listing fed from the heads each save emits (a late event brings back a
removed artifact); owed cleared whatever token it holds; the drain without
the chat lock; the lock let go when a save's caller stops waiting; two drains
of one chat at once; an unchanged head given a new `seq`; an erase or discard
not marked owed; a new listing file not seeded; whole while owed; a cursor of
`recorded_at`, strict and inclusive; a cursor taken from a file that was made
again; the chat admitted once per walk instead
of once per request; a mark shown after a revoke; a mark kept after its row
is deleted; and a mark written without checking in its transaction that the
row is listed.

The model leaves out the row's fields other than its head, other chats
(each is admitted and drained on its own), the recent sort and its cursor,
the mark's forward limit, the read and byte bounds of a page, and page size:
one row a page has the most page boundaries. It makes no progress claim; the
drain's retry, from 30 s doubling to 10 min or at once on a new write, is
what brings a chat whose drain failed back.

## Evidence

Rules LIBRARY-001 to LIBRARY-007 in
[artifact-library.md](../../../../design/features/gateway/artifact-library.md):
unit tests of the decorator, the SQLite store and the drain over a real
record store, and eval stories `library-unpublish-removes-row` and
`library-listing-repaired-after-fault` (the drain held by the eval flag
`artifact-drain-held`, the gateway killed between the commit and any drain,
the row listed after the restart), and for the paged read
`library-lists-own-and-shared`, `library-drops-expired-share`,
`library-pages-while-writes-land` and `library-many-chats` (5,000 chats the
reader cannot read, each page in its time budget).

## Further reading

- [Artifact ids and versions](artifact-versions.md): the records the heads
  are taken from.
- [Delete a file a chat published](output-unpublish.md): the removal that
  deletes a row.
