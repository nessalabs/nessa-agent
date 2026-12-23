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
| RECORDS-001 | A build of nessa-session-records links no database and no crate of ours that opens files, also when the rest of the workspace turns those features on. | `[RECORDS-001]` in `database-free-crates.test.mjs`, and `node scripts/check-runtime-dependencies.mjs`, which asks Cargo about the crate alone |
| RECORDS-002 | nessa-session-records reads no clock and starts no process, and it names only the crates listed for it in `crate-layers.json`. | Clippy's refused calls in the crate, and `node scripts/check-architecture.mjs` |
| RECORDS-003 | Records and checkpoints written before the split are read as they were. The split changes no saved format, so there is no conversion. | The recorded bytes in `crates/nessa-session-records/src/fixtures` and `verification/agents/golden`, read by tests that did not change with the move |

What the format and the store promise is unchanged, and written in
[history](../../../docs/state/services/sdk/history.md) and
[save takeover](../../../docs/state/services/sdk/save-takeover.md).

Cargo joins the features of a dependency across the workspace, and
nessa-session-store turns on event-stream's `sqlite`. That is why RECORDS-001
asks about the crate alone.

## Not covered

- nessa-session-records still names nessa-agent-engine, for the types of a
  session fact. `crate-layers.json` lists it as a debt, with the piece of issue
  2634 that removes it.
- Two modules, `save_group` and `stream_fact`, are public for the store alone,
  and hidden from the documentation.
