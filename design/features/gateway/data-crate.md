# One crate for tables

## User intent

Saurav asked for one crate that handles stored tables, in place of
`nessa-local-database` and `nessa-sql`. A feature had to choose: the first
could bring old data forward but ran only on SQLite, the second ran on SQLite or
Postgres but refused any older data. `nessa-data` does both, so a later build
can keep what an earlier one stored.

Small files and large files join this crate later. They are not part of this
feature.

## Requirements

- **DATA-001**: A program that asks for no Postgres builds none of it, and the stored files, their versions and their fences are the ones the two earlier crates made.
  Required scenarios: client-builds-no-postgres
- **DATA-002**: A store at a version one of its schema's steps starts from is brought to the current version, keeping its rows, in one transaction that first raises the fence to the opener's epoch. A deposed opener or a failed step leaves the store at its version, readable by the build that made it. After an upgrade an earlier leader's write is refused, and an earlier build's reader and opener answer that the version is not theirs.
  Required scenarios: sqlite-store-is-brought-forward-and-fenced, postgres-store-is-brought-forward-and-fenced
- **DATA-003**: Steps that do not go one version at a time up to the schema's own are refused before a file is made.
  Required scenarios: steps-that-fall-short-are-refused-before-a-file-is-made
- **DATA-004**: An encrypted store converts a plain file once, bringing it forward on the way, and afterwards opens and reads only with its key. A deposed opener converts nothing, and a plain handle an earlier leader still holds is refused, so no write is lost between the copy and the exchange.
  Required scenarios: encrypted-store-converts-a-plain-older-file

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
- [x] `encryption` `SqlStore::sqlite_encrypted`.
- [ ] `restore` `nessa deployment check` and a restore still call an older Postgres store a mismatch, even where a step would bring it forward. No schema has a Postgres step yet; this comes with the first one.
- [ ] `stores` Move the stores that manage their own SQLite connection to `SqlStore`.

## Verification

- `spec_data_002_*`, `spec_data_003_*` and `spec_data_004_*` in `crates/nessa-data/tests/steps.rs`. The Postgres test needs `NESSA_POSTGRES_URL`; the `store-contract` workflow sets it.
- `crates/nessa-data/tests/open.rs` and `contract.rs`, the earlier crates' own tests, unchanged but for names.
- `[DATA-001|test|client-builds-no-postgres]` in `scripts/architecture/rust-dependency-graphs.test.mjs`.
