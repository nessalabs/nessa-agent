# Data

Where every context keeps its tables. There are two ways in, over one opener:

- `SqlStore` (`src/sql/`) is a store written once for SQLite or Postgres. One
  leader writes at a time: each write checks the store's fence. Use it for a new
  store.
- `local` (`src/local/`) opens one private SQLite file and hands over the
  connection. It is for a context that needs SQLite itself.

A schema states its version and carries the steps that bring an older store to
it. `SqlSchema` holds each step for both engines. The rules are in
[data crate](../../design/features/gateway/data-crate.md).

| Feature | Adds |
| --- | --- |
| `postgres` | `SqlStore::postgres`, `SqlReader::postgres`, `postgres_layout`. Without it nothing of Postgres is built. |
| `encryption` | `local::open_encrypted` |
| `eval` | The slow store and the fence fault of the evaluation binary |

## Why `nessa-data` stays unified

Merged PR [#2903](https://github.com/nessalabs/nessa-agent/pull/2903) (*"Merge the two database crates into nessa-data"*) intentionally consolidated the database crates into this single crate. Do not re-split `nessa-data` into a separate `nessa-data-ports` crate; keep the SQL store contract, local SQLite opener, and engine implementations together behind the optional `postgres` and `encryption` feature flags.

## One private SQLite file

`local` opens one private SQLite file for one context. The context owns its tables and
its schema; this crate owns only how the file is opened and at which version.
Decided in [ADR 196](../../docs/adr/done/196-conversation-metadata-database.md)
and [ADR 202](../../docs/adr/todo/202-versioned-local-datasets.md).

- The directory must already be private and owned by this OS user, and the file
  is created private (through `nessa-local-storage`, never through a link)
  before SQLite opens it. SQLite is not allowed to create it. SQLite then opens
  it by name, so a process running as this same user could swap the name in
  between; that is not guarded against, since such a process can read the file
  anyway. What this keeps out is every other user.
- A file at a version it cannot open is refused before anything persistent in
  it changes, its journal mode included.
- Every connection enforces foreign keys, keeps a rollback journal synced in
  full, and overwrites deleted rows (`secure_delete`). It uses a rollback journal
  rather than a write-ahead log so that erased data leaves no readable page
  image behind.
- A `Schema` states its version once, as the one `PRAGMA user_version = N;` its
  definition runs. An empty file is given the schema in one transaction; a file
  at that version is opened; a file at a version one of the schema's `Upgrade`
  steps starts from is brought forward by every step from there, in that same
  kind of transaction, and a failed step is `OpenError::Upgrade` with the file
  kept at its version and rows; any other version, or tables without a version,
  are refused as `OpenError::Version` and left untouched. A file that is not a
  database is `OpenError::Unreadable`, and a file at the schema's version that
  SQLite's `quick_check` finds damaged is `OpenError::Damaged`. That check reads
  every page once, at open. Both describe the file,
  not the moment, so a caller can refuse them for good
  ([ADR 202](../../docs/adr/todo/202-versioned-local-datasets.md), "Migrations").

The held-cache path uses `open_current`. It accepts only a private, existing
file at the current schema. Unlike the ordinary opener, it does not create,
initialize, upgrade, or change the journal mode.

## Module map

| Path | Responsibility |
| --- | --- |
| `src/local/mod.rs` | `Schema`, `Upgrade`, `OpenError`, and `open`: private file creation, connection pragmas, the version check, and forward upgrade steps. Re-exports `rusqlite` so every context uses the one version. |
| `src/local/encryption.rs` | `open_encrypted` and `DatabaseKey`: SQLCipher pages, and the one conversion of a plain file |
| `src/sql/mod.rs` | `SqlSchema`, `SqlStep`, `SqlStore`, `SqlReader`, `Tx`, and the `Engine` both databases implement |
| `src/sql/sqlite.rs`, `src/sql/postgres.rs` | The two engines: opening, the fence and transactions |
| `src/sql/tenancy.rs` | `SqliteTenancy`, the cell tenancy rows on SQLite |
| `src/sql/value.rs`, `src/sql/placeholders.rs`, `src/sql/error.rs` | Values and rows, parameter numbering for Postgres, `SqlError` |
| `tests/open.rs` | Schema application and reopening, version refusal, upgrade steps and their rollback, the stated-version rule, pragmas and erasure, and private-file and private-directory refusal. |
| `tests/contract.rs`, `tests/steps.rs` | What a store does on both engines; upgrade steps and the fence |
| `tests/restore.rs`, `tests/tenancy.rs`, `tests/eval.rs` | Restoring a Postgres store, the tenancy contract, and the evaluation faults |

The Postgres tests need `NESSA_POSTGRES_URL` and say so when it is not set.
