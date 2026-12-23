# Session records and where they are kept

## User intent

A chat is saved as it happens and opens again later, on this computer, in the
cloud and on a phone. Saurav asked on 2026-12-23 for concerns to be separated,
so that a change to one place rebuilds little and can be tested alone
([issue 2634](https://github.com/nessalabs/nessa-agent/issues/2634)). What a
saved record says and where it is kept are two concerns. A phone reads records
it was sent and has no store at all.

## Who does what

```text
nessa-session-records        what a record says
  record <-> fact <-> save <-> typed session facts -> transcript, checkpoint

nessa-session-store          where records are kept, and who may write them
  SQLite, Postgres, memory; leases, ownership, retention
```

The store names the records crate, and the records crate names no store. The
transcript reads any record that says what it should, whoever hands it over.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| RECORDS-001 | nessa-session-records, built on its own with default or all features, links no database and none of our I/O tools or adapters, directly or through another crate. | `[RECORDS-001]` in `database-free-crates.test.mjs`, and `node scripts/check-runtime-dependencies.mjs`, which takes our crates from `crate-layers.json`. The step `Compile the session records alone` in `local-auth.yml` builds it without the store |
| RECORDS-002 | nessa-session-records reads no clock and starts no process, and it names only the crates listed for it in `crate-layers.json`. | Clippy's refused calls in the crate, and `node scripts/check-architecture.mjs` |
| RECORDS-003 | The split changes no saved format, so there is no conversion. Bytes of another version, or that contradict themselves, are refused as before. | The code that writes and reads was moved, not rewritten. The recorded bytes in `crates/nessa-session-records/src/fixtures` are refused by tests whose cases did not change with the move |
| RECORDS-004 | nessa-client-core reaches no session store, directly or through another crate. Tests and examples may take a real store, in `[dev-dependencies]`. | `[RECORDS-004]` in `database-free-crates.test.mjs`, and `node scripts/check-runtime-dependencies.mjs` |
| RECORDS-005 | The memory, SQLite and Postgres stores keep one `SessionStorage` contract. Through one store, a session has one writer at a time. A repeated save gets its first answer, and may add units. A save that changes what is kept, or names a binding that a later save, an erase or another session replaced, is refused and leaves nothing. An erased session starts over. A reader sees finished saves only. | `session_storage_contract`, run on memory and SQLite in nessa-session-store and on Postgres in nessa-postgres |
| RECORDS-006 | The SQLite and Postgres stores also keep this. A save cut off after any of its records, also inside a unit of several records, shows the state before it and says it is unfinished, and the same save can go on. A new store on the same data goes on from the units that were kept whole. The writer's lease is held until its last write ends, and that save finishes. An erased history stays erased. A damaged record fails its own session only. | `saved_session_contract`, run on both |
| RECORDS-007 | A checkpoint taken after any record, plus the records after what it holds, gives the same transcript as the whole history. | `a_checkpoint_at_any_record_and_the_rest_equal_the_whole_history`, which counts that every shape of history was drawn |
| RECORDS-008 | While the record version is the one before the split, a database written then opens, its records are not rewritten, and its session goes on. | `a_session_saved_before_the_records_crate_opens_and_goes_on`, on a database recorded with commit 21c2061d |

The Postgres runs need `NESSA_POSTGRES_URL`. Without it they say so and check
nothing; the `Shared store contract` workflow sets it. The writer that made a
cut save is gone when a new store opens, so the new one finishes the units it
finds whole ([save takeover](../../../docs/state/services/sdk/save-takeover.md)).

What the format and the store promise is unchanged, and written in
[history](../../../docs/state/services/sdk/history.md) and
[save takeover](../../../docs/state/services/sdk/save-takeover.md).

Cargo joins the features of a dependency when it builds crates together, and
nessa-session-store turns on event-stream's `sqlite`. So a build of both does
link SQLite, and RECORDS-001 is about the crate alone, as a phone uses it.

## Not covered

- Two stores on the same data at once. The SQLite store's lock refuses the
  second, and on Postgres the leader's fence stops the older one, which
  `a_newer_leader_reads_the_records_and_the_older_one_is_refused` in
  nessa-postgres shows.
- The recorded database of RECORDS-008 has only small records. Records split
  into pieces are written and read by the same build in the other tests.
- nessa-client-core names nessa-agent-engine too, for the same types. That is a
  debt in `crate-layers.json`, of piece S.
- The contract asks that a save is refused, not with which of `Corrupt` and
  `IdentityMismatch`. The stores differ there today, and the port does not say.
- The engine's own tests use another small store in memory, which does not run
  the contract.
- nessa-session-records still names nessa-agent-engine, for the types of a
  session fact. `crate-layers.json` lists it as a debt of piece S of issue 2634.
- An edit to the store still rebuilds nessa-conversation and what stands on it,
  because `record_read`, `change_watch` and `record_scope` there name the store
  through nessa-sdk. Piece V moves them.
- Three modules, `save_group`, `snapshot` and `stream_fact`, are public for the
  store alone. They are hidden from the documentation and `nessa_sdk` leaves
  them out. A few items beside them are hidden too, such as `frame_payload`.
  Some hidden methods come along on types that `nessa_sdk` does pass on:
  `RecordStreamIdentity::{observed, stream, origin}` and
  `TranscriptFold::{capture_events, take_events, committed_session, retained_bytes}`.
