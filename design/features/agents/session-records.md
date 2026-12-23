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
| RECORDS-001 | nessa-session-records, built on its own with default or all features, links no database and none of our I/O tools or adapters, directly or through another crate. | `[RECORDS-001]` in `database-free-crates.test.mjs`, and `node scripts/check-runtime-dependencies.mjs`, which takes our crates from `crate-layers.json` |
| RECORDS-002 | nessa-session-records reads no clock and starts no process, and it names only the crates listed for it in `crate-layers.json`. | Clippy's refused calls in the crate, and `node scripts/check-architecture.mjs` |
| RECORDS-003 | Records and checkpoints written before the split are read as they were. The split changes no saved format, so there is no conversion. | The recorded bytes in `crates/nessa-session-records/src/fixtures` and `verification/agents/golden`, read by tests whose cases did not change with the move |

What the format and the store promise is unchanged, and written in
[history](../../../docs/state/services/sdk/history.md) and
[save takeover](../../../docs/state/services/sdk/save-takeover.md).

Cargo joins the features of a dependency when it builds crates together, and
nessa-session-store turns on event-stream's `sqlite`. So a build of both does
link SQLite, and RECORDS-001 is about the crate alone, as a phone uses it.

## Not covered

- nessa-session-records still names nessa-agent-engine, for the types of a
  session fact. `crate-layers.json` lists it as a debt, with the piece of issue
  2634 that removes it.
- Three modules, `save_group`, `snapshot` and `stream_fact`, are public for the
  store alone. They are hidden from the documentation and `nessa_sdk` leaves
  them out. A few items beside them are hidden too, such as `frame_payload`.
