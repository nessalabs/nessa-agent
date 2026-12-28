# 202. A store refuses what it cannot read at the smallest scope that owns it

## Purpose

Every store Nessa keeps on disk states the version of its shape. When it meets
data it cannot read, the refusal covers the smallest thing that owns that data:
the whole gateway for gateway-wide records, one conversation for one
conversation's records, nothing at all for a cache. This record also says how
migrations ship. It generalizes the refusal
[196](../done/196-conversation-metadata-database.md) introduced, and changes none of
196's tables.

- **Date:** 2026-09-25
- **Status:** accepted
- **Issue:** [#202](https://github.com/nessalabs/nessa-agent/issues/202)

## Context

Each store settled its own reaction to data it cannot read. Two of those
reactions are wrong:

- **Conversation metadata.** `nessa-data` refuses a `user_version`
  that is not its own. Composition turns that into `RunError::Agent`, which
  `restart()` classes as `Worthwhile`. launchd therefore relaunches, forever, a
  gateway that will never read that file, and no startup-failure record tells
  the host why.
- **The browser-session journal** fails the same way, as `Authentication`,
  because its open has one error for "cannot be replayed" and "cannot be
  opened".

The rest are already right. The credential registry refuses as
`credentialRegistryInvalid`: not retried, recorded. Session journals refuse one
conversation. Warm-up records, `installed.json` and `shortcuts.json` ignore what
they cannot read and write it again. The owner asked for the right ones to be
the rule, and for the stores the gateway cannot live without to be named.

## Decision

**1. One version per stored shape.** It is SQLite's `user_version`, or a
`schemaVersion` field in JSON, and it starts at 1. It is bumped only when the
on-disk shape changes ("One current contract"). A store that has no marker
today is version 1 as written today. The change that first alters its shape
adds the marker. Nothing is added now, and nothing is deleted by hand.

**2. Three scopes, decided by what the data is.**

| Scope | Stores | What it cannot read |
| --- | --- | --- |
| **Gateway** — truth that decides who may do what for everyone | credential registry; browser-session journal; conversation metadata (ownership, tombstones, archived flag, summaries) | The gateway refuses to start |
| **Record** — truth about one conversation or one upload | conversation record streams; attachment holds (a blob is opaque bytes named by their digest, judged by that digest and never by a marker); managed-runtime reclamation and use markers | That record's operations fail, typed. Everything else carries on. |
| **Cache** — rebuilt from truth or from outside | warm-up records; `installed.json` and runtime binaries; host `shortcuts.json`; browser `localStorage` | Ignored, and overwritten when next written |

Audit sinks are write-only evidence. They are never migrated and never read for
meaning. Their existing rule holds: an audit that cannot be written fails the
audited operation. A deterministic record found at another shape is a mismatch
and is refused, as it is today.

Files one process writes for another (the endpoint record, the startup-failure
record, `gateway-upgrade/*`), secrets (tokens, keychain entries), and
configuration a person writes (`config.json`, the host's `settings.json`) are
not datasets. Their formats change with the protocol or the configuration they
belong to.

**3. A gateway-scope refusal says what it is.** It is
`RunError::Dataset(DatasetRefusal)`, with the exit reason `datasetRefused` in
`protocol/defaults/gateway-exit-codes.json`. The reason is not retried, and it
is recorded in `gateway-startup-failure.json` so the desktop host can say it in
its own words. Only content the build cannot read gets this reason: another
version, or a file that is not a readable database. A failure that can clear on
its own (I/O, a lock) keeps its current, retried reason. The registry keeps its
own reasons, which already work this way.

**4. Migrations.** Each build carries forward-only steps in the owning
context, one per version, from the oldest version it still brings forward.
They run at open, under the store's own lock, all or nothing (see
"Migrations" below). A newer version, or one older than the first step, is
refused under rule 3, and there is no downgrade. Four stores instead start
again below a version stated beside their schema, all from before launch
([saved data](../../../design/features/gateway/saved-data.md), SAVED-004). A step that fails keeps its
own cause and step. It is not reported as "too old". During alpha a store may
still refuse an older version and have the owner reset it by hand, as for
196; once Nessa leaves alpha, every 1.x version is brought forward. Rule 1
holds either way: a change to what a store creates raises its version in the
same change, and a step brings the version before it forward.

## Opening a gateway-scope store (gate 15)

| Row | Found | Result | Test |
| --- | --- | --- | --- |
| G1 | No file, or an empty one | Created at the current version (see below) | `nessa-data`: `an_empty_file_is_given_the_schema_at_its_version_and_reopened_as_it_is` |
| G2 | The current version | Opened | same, and every store test that reopens |
| G3 | Any other version, including tables with none | `datasetRefused`, not retried, recorded. File untouched. | `a_metadata_database_at_another_version_refuses_the_gateway_for_good` |
| G4 | Not a database, or at the current version with a page SQLite's `quick_check` finds damaged | `datasetRefused`, not retried, recorded. File untouched. | `a_file_that_is_not_a_database_refuses_the_gateway_for_good`; `nessa-data`: `a_current_file_with_a_damaged_page_is_refused_and_left_as_it_was` |
| G5 | Directory missing or not private, file not private, I/O failure, busy | Today's reason (`agent`), retried | `a_metadata_directory_that_cannot_be_used_is_still_retried` |

An existing empty metadata file is given the schema, not refused. A first open
that dies before its schema commits leaves exactly that file, and refusing it
would stop that gateway for good. A file emptied by something else has nothing
left to protect: without ownership rows nothing is reachable, and the creation
audit refuses an identity created again (196, "No move"). The registry is
different. An empty `credentials.v1.json` does not parse and is refused; only a
missing one means "not initialized". An empty browser-session journal holds no
sessions, which grants nothing.

The browser-session journal has the same outcomes. Its open returns
`JournalOpenError`: `Unreadable { line, problem }` for what replay refuses,
`SweepRefused { problem }` when the startup sweep cannot be recorded (J8), and
`Unavailable` for the rest. Replay reads line by line, under the journal's own
lock:

| Row | Found | Result | Test |
| --- | --- | --- | --- |
| J1 | Every line complete, and each a legal next record | Replayed | `renewal_crosses_original_deadline_and_restart_then_logout_is_durable` |
| J2 | The last line ends without its newline, within a record's bound | Cut back to the end of the last complete line and synced, then J1 over what is left. Logged with the line and byte count. | `an_append_that_never_finished_is_cut_off_and_the_rest_replays` |
| J3 | A line longer than a record may be, newline or not | `Unreadable`, and so `datasetRefused`. File untouched. | `a_tail_longer_than_a_record_is_not_cut_off` |
| J4 | A complete line that is not a record, or not a legal next step | `Unreadable`, and so `datasetRefused`. File untouched. | `what_replay_refuses_is_unreadable_and_names_its_line`, `a_browser_session_journal_replay_refuses_stops_the_gateway_for_good` |
| J5 | Cutting or its sync fails | `Unavailable`, which is retried. The tail stays for the next open to cut. | — (the cut runs on a real file; an injected failure would need a storage port this journal does not have) |
| J6 | The process dies during the cut | The next open finds the tail (J2) or not (J1) | follows from J2 being idempotent |
| J8 | Replayed, but the record retiring sessions dated in the future cannot be appended: no room left, or the record refused | `SweepRefused`, and so `datasetRefused`. File untouched. The same journal refuses the same sweep on every start. An I/O failure appending it is J5. | `a_journal_at_its_bound_cannot_retire_implausible_state_and_fails_closed` |
| J7 | Held by another opener, or the file cannot be opened privately | `Unavailable`, `authentication`, retried | `a_browser_session_journal_held_elsewhere_is_still_retried` |

J2 is safe because of how a record is written. It is appended with its newline
and synced, and only then acknowledged. So a last line without its newline is
an append that never answered anybody. Cutting it loses nothing that was
confirmed. SDK conversation records use a separate SQLite stream contract. Only the last line
can lack a newline, because reading stops at each one.

## Migrations

Conversation metadata has the first steps. Version 7 added
`unfinished_turns`, and a later change added `model_requests` without
raising the version, so a version 7 file may hold that table or not.
Version 8 is today's shape, and an owner's version 6 or 7 file is brought
to it rather than reset (2026-10-20, owner's call through the project's
coordinator). Each step only adds what its version added, with the
statements the current definition uses, so an upgraded file and a new one
are the same shape. The 7 to 8 step creates `model_requests` only if it is
absent, and the store then checks the table it finds.

`nessa-data` runs them. A `Schema` names its `Upgrade`s; a file
at a version some step starts from is checked like a current one, then every
step from there runs in the transaction that would have created an empty
file, and each must set the version one above the one it started from. What
it guarantees is that all of a file's steps commit or none does; the store's
own tests hold an upgraded file to the shape its definition creates. A step
usually only adds. One that removes a table keeps, in the same step, what the
owner still has to act on or record: the installed apps' 4 to 5 step drops
`team_approved_versions`, whose approvals held no bytes, and keeps each in
`team_approvals_dropped` until the gateway has recorded it
(`spec_plugin_018_a_version_4_stores_approvals_are_dropped_and_kept_to_record`).
Its 5 to 6 step drops approvals of packages with no source the same way
(`spec_plugin_006_a_version_5_stores_approvals_without_a_source_are_dropped`),
with the store version that dropped each, so a version dropped twice is owed two
records, and turns an installed app with no source from the team's trust to local,
kept in `installed_trust_lowered` until that is recorded
(`spec_plugin_005_a_version_5_stores_team_installs_without_a_source_become_local`).

Chat records are not tables and are never rewritten. A record from an earlier
version is converted in memory each time it is read
([saved data](../../../design/features/gateway/saved-data.md), SAVED-001 to 003).

A store on `SqlStore` carries its steps in `SqlSchema::steps`, each written for
SQLite and for Postgres. The transaction that upgrades
raises the fence first, so an older leader changes nothing
([data crate](../../../design/features/gateway/data-crate.md), DATA-002).

| Row | Found | Result | Test |
| --- | --- | --- | --- |
| M1 | A version a step starts from | `quick_check`, then every step from there, then committed at the current version. Rows kept. | `an_older_file_is_upgraded_in_one_transaction_and_keeps_its_rows`, `a_version_6_file_is_upgraded_and_keeps_its_conversations` |
| M2 | Version 7, with or without `model_requests` | Brought to 8; the same shape as a new file either way | `a_version_7_file_from_before_model_requests_gains_that_table`, `a_version_7_file_that_already_has_model_requests_is_raised_as_it_is` |
| M3 | A step the file refuses (its table already there) | `OpenError::Upgrade` naming that step; no step is committed, and the file keeps its version and rows (the original journal mode is preserved when a step fails). `datasetRefused`, not retried | `a_failed_step_rolls_back_every_step_before_it`, `a_step_that_fails_leaves_the_file_at_its_version_and_says_which` |
| M4 | A step that meets a lock, a full disk, or an I/O failure | Rolled back, the same `OpenError::Upgrade`; retried as `agent` | follows from M3's rollback; classified in `RunError::opening` |
| M5 | The process dies mid-step | SQLite's rollback journal undoes the transaction; the next open finds the older version (M1) | follows from M1 being one transaction |
| M6 | Two openers of an older file | The second waits on the write lock, then reads the version again and finds it current | the version is read again under the lock that runs the steps |
| M7 | A version no step starts from | Refused as G3 | `a_version_no_step_starts_from_is_still_refused`, `a_version_5_database_is_refused_without_erasing_its_grants` |

The eval story GWSTART-002 (`verification/eval/desktop/stories/store-older-reset.ts`)
turns a stopped gateway's file back into an older build's, starts it on that
file, and checks the conversations folder is started again.

## Decisions taken for the owner

The owner asked on 2026-09-25 for the simplest design, and delegated these
choices:

- **Browser sessions** are gateway scope. Discarding them would be fail-closed,
  but it would lose their transition evidence.
- **Conversation metadata is not split.** Moving the archived flag out of
  `summaries` would let listings degrade, but that precision was not asked for
  (gate 16).
- **The support floor** after alpha is every version since 1.0.
- **Nothing is quarantined.** A cache is overwritten, and a truth store is left
  exactly as found.
- **The attachments root** unchanged: a root that cannot be opened stays a
  retried startup failure.

## Alternatives considered

- **Keep 196's refusal as it is.** It is honest per store, but it leaves the
  relaunch loop.
- **Readers for old shapes** (serde defaults, optional fields). Every old shape
  would live in the domain forever, which "One current contract" forbids. A
  chat record is converted instead: one step per version, applied to the saved
  JSON before anything typed reads it, so only the current shape has a reader
  ([saved data](../../../design/features/gateway/saved-data.md)).
- **Down-migrations and backups.** Twice the code, and a backup would keep
  erased conversations readable.
- **Quarantining degradable stores.** Nothing reads the quarantine, and erasure
  would have to reach it too.
- **A per-context "unavailable" state** (attachments down, chat up). That is a
  fourth outcome with its own health and wire states, not asked for.

## Consequences

- A store this build cannot read stops the gateway once, says which store and
  why, and is not retried.
- Opening the metadata database reads every page once (`quick_check`), so
  damage is refused at start rather than on the first question that reaches it.
  That cost grows with the file, and it is the thing to watch at start. Damage
  that happens after open still fails only the calls that meet it
  (`conversation_storage_unavailable`).
- A cache never costs the gateway.
- Every shape change raises the version and carries its step, with a test
  that opens the version it migrates from.
- A browser-session journal whose last append was cut short by a crash
  starts again on its own (J2). Only a journal holding something replay refuses
  stops the gateway.
- Remaining: steps for the other gateway-scope stores, once they change shape.
