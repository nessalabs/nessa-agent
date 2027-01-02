# One crate for tables

## User intent

Saurav asked for one crate that handles stored tables, in place of
`nessa-local-database` and `nessa-sql`. A feature had to choose: the first
could bring old data forward but ran only on SQLite, the second ran on SQLite or
Postgres but refused any older data. `nessa-data` does both, so a later build
can keep what an earlier one stored.

What an update keeps, and which stores still start again, is in
[saved data](saved-data.md).

## Requirements

- **DATA-001**: A program that asks for no Postgres builds none of it, and the stored files, their versions and their fences are the ones the two earlier crates made.
  Required scenarios: client-builds-no-postgres
- **DATA-002**: A store at a version one of its schema's steps starts from is brought to the current version, keeping its rows, in one transaction that first raises the fence to the opener's epoch. A deposed opener or a failed step leaves the store at its version, readable by the build that made it. After an upgrade an earlier leader's write is refused, and an earlier build's reader and opener answer that the version is not theirs.
  Required scenarios: sqlite-store-is-brought-forward-and-fenced, postgres-store-is-brought-forward-and-fenced
- **DATA-003**: Steps that do not go one version at a time up to the schema's own are refused before a file is made.
  Required scenarios: steps-that-fall-short-are-refused-before-a-file-is-made
- **DATA-004**: A panic inside a transaction undoes that transaction and nothing else. The store answers the next call, and still answers to its fence.
  Required scenarios: a-panic-inside-a-transaction-leaves-the-store-usable

## State and order

| Found at open | Opener | Result |
| --- | --- | --- |
| Nothing | any | Created at the current version, fence raised |
| Current version | fence at or below its epoch | Opened, fence raised |
| Current version | deposed | `Deposed`, nothing changed |
| Older, a step starts there | fence at or below its epoch | Every step, then opened, fence raised |
| Older, a step starts there | deposed | `Deposed`, nothing changed |
| Older, a step fails | fence at or below its epoch | `Upgrade` naming the step, nothing changed |
| Older, no step starts there, or newer | any | Refused as another version, nothing changed |

On both engines the version is looked at first, then the fence is raised, then
the steps run, all in one transaction. A write takes the same lock, so an upgrade
waits for the last write of the earlier leader and refuses the next one.

## Plan

- [x] `merge` `nessa-local-database` as `local`, `nessa-sql` as the crate's root; every user moved.
- [x] `steps` `SqlSchema::steps` on both engines.
- [ ] `restore` `nessa deployment check` and a restore still call an older Postgres store a mismatch, even where a step would bring it forward. No schema has a Postgres step yet; this comes with the first one.
- [ ] `encryption` `SqlStore` on an encrypted file, with the first store that needs it. Today's encrypted files stay on `local::open_encrypted`. That opener exchanges a plain file for an encrypted one at the same path, so a plain handle still open there would share the new file's journal name and could remove it. The first store must give the encrypted file its own name, or show that no plain handle is open.
- [ ] `stores` Move the stores that manage their own SQLite connection to `SqlStore`.

## Verification

- `spec_data_002_*` and `spec_data_003_*` in `crates/nessa-data/tests/steps.rs`. The Postgres test needs `NESSA_POSTGRES_URL`; the `store-contract` workflow sets it.
- `spec_data_004_*` in `crates/nessa-data/tests/contract.rs`.
- `crates/nessa-data/tests/open.rs` and `contract.rs`, the earlier crates' own tests, unchanged but for names.
- `[DATA-001|test|client-builds-no-postgres]` in `scripts/architecture/rust-dependency-graphs.test.mjs`.
