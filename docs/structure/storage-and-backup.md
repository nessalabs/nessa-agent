# Codebase structure: Storage, export cuts, and cloud copies

Back to [Codebase structure](../codebase-structure.md).

## Export cut

The gateway's export cut and deletion inventory (#271, the capture half of
#272) is the `crates/nessa-backup/` crate; paths below without a crate are
in it. What meets the conversation context is in `crates/nessa-server-backup/`,
under `src/backup/`: `gateway.rs`
(`capture_namespace`, the sources over the namespace's stores),
`outbox.rs` (both outboxes), `admission.rs` (the conversation service's
admission lock) and `committed.rs` (`CommittedInventory`, the
`FenceCapture` the conversation context calls), with the tests that drive
a whole namespace in `crates/nessa-server-backup/tests/backup/`. The ordering table is
[the export cut](../design/export-cut.md). `domain/` says what a cut may hold
and which stores it names. `application/` holds the conversation service's
admission lock only while it pins each store and appends fences already
committed, then releases it and reads, macs, and publishes from those
snapshots. `infrastructure/` reads the namespace, including `device/outbox/` and
`environment/outbox/` under each directory's `outbox.lock`, within the files and bytes one lease may keep, and writes the bundle. After a deletion, unshare, credential revocation, or pairing cancellation commits, the gateway records that fence through `infrastructure/cedar` without taking admission and without publishing a bundle. The Cedar decision is appended to `backup/inventory-decisions.jsonl` before the log is written. The
mac key stays beside the deletion inventory and is not part of the bundle.
`domain/restore.rs` decides quarantine paths, the seal, fence omission, and
which deferred line an open must match. `application/restore.rs` runs stage,
accept, and open. `infrastructure/quarantine.rs` writes the partial directory,
reads record JSON, and streams one deferred conversation. It keeps the
ancestor directory open and runs the lock, the partial tree, the session
publish, and source retirement through that handle. A checked session or
sealed file stays on the handle that was written until publication links
its name.
`infrastructure/cedar` permits a person or the gateway surface to stage, accept,
or fetch when the cause is operator, and forbids a device, peer, environment
peer, or worker. The ordering table is
[quarantined restore](../design/quarantined-restore.md).

The separate `nessa-backup-verify` binary in `crates/nessa-server-backup` enters through
`backup_verify_main.rs` and `backup_verification.rs`, without gateway bootstrap.
`entrypoint/arguments.rs` parses explicit input paths; `application/verification.rs`
authenticates and streams the supplied cut through read-only ports;
`domain/verification.rs` owns validated cut metadata; `application/verification_format.rs`
owns the typed decoding port and authentication offsets. `infrastructure/manifest_decode.rs`
and `deletion_decode.rs` own persisted grammars, shared by live storage and the injected
`ExportFormat` verification adapter. The directory and
key readers live in `infrastructure/verification.rs`. Tests follow these owners
under `nessa-backup`'s `tests/verification*.rs`; `nessa-server-backup`'s `tests/backup_verifier.rs` exercises the
actual binary. [Standalone verification](../design/backup-verification.md) defines
the limits and the remaining restore contracts (#270).

`backup_plan_main.rs` and `restore_planning.rs` in `crates/nessa-server-backup` expose the separate
`nessa-backup-plan` inspection command. `application/restore_planning.rs` forwards
the application's format port to the verifier; composition supplies the shared
`ExportFormat`. It reports omissions, unresolved prerequisites and unimplemented
quarantine/import ordering; it acquires no activation or destination capability.
`backup_output.rs` owns JSON output for both offline commands.
`nessa-backup`'s `tests/restore_planning.rs` and `nessa-server-backup`'s `tests/backup_restore_plan.rs` cover the
application decoder refusals and actual process. [Offline restore planning](../design/offline-restore-planning.md)
defines that command's boundary; #324 storage changes remain separately owned.
`nessa-server-backup`'s `tests/backup/restore.rs` covers quarantine, acceptance, audit failure, and the
oversized-session drill. The plan command does not call those use cases.

`backup_restore_main.rs` and `restore_command.rs` in `crates/nessa-server-backup` are
`nessa-backup-restore`: stage into `destination/quarantine`, accept onto the
empty `destination/live`, list deferred conversations, and open one.
`application/gateway_restore.rs` is the accepted-live check, the credential
and outbox refusal, and the deferred open `sessions.get` calls first.
A namespace pointer that is not an accepted live restore refuses gateway
startup. `nessa-server`'s `tests/backup/gateway_restore.rs` is that drill.

## Cloud copies

A computer's encrypted copies in Nessa Cloud are made, removed and read by
[`nessa-copies`](../../crates/nessa-copies/src/lib.rs). Its rules are
[encrypted copies](../../design/features/gateway/cloud-copies.md). The
sending is the sync engine's publisher and the reading its `ShelfReader`, both in
`nessa_sync::publishing`.

| Where | What it owns |
| --- | --- |
| `crates/nessa-copies-core` | With no I/O: the files that fit in a copy |
| `crates/nessa-copies/src/application/engine` | The sync engine's ports: which artifacts are wanted, packing and sealing one, the cloud as a shelf, the store and the sign-in |
| `crates/nessa-copies/src/application/copies.rs` | `Copies`: the engine's publisher, and what wakes it |
| `crates/nessa-copies/src/application/control.rs` | What a person asks for: turning copies on and off and leaving an artifact out; and stopping at sign-out |
| `crates/nessa-copies/src/application/engine/opening.rs` | Whether a copy from the cloud is trusted, for sending, locking again and reading |
| `crates/nessa-copies/src/application/lock_again.rs` | Locking or signing a copy again for a new key, also for another computer's copies |
| `crates/nessa-copies/src/application/reading.rs` | Listing and reading copies over the engine's reader, and what a person is told when it fails |
| `crates/nessa-copies/src/application/ports.rs` | `CopyService`, `CopyKeys`, `CopySource`, `CopiesStore`, `SignIns` and `CopyClock` |
| `crates/nessa-copies/src/application/sealing` | What a part and the details are sealed as |
| `crates/nessa-copies/src/infrastructure` | The cloud over HTTP, the SQL store and the wall clock |
| `crates/nessa-copies/src/stand_ins` | A cloud that keeps the contract's shelf, keys and artifacts in memory, with faults a test can order |

What an artifact says stays with the artifact store and its keys with the account
key; this crate only asks for them. In the gateway:

| Where | What it owns |
| --- | --- |
| `crates/nessa-gateway-cloud/src/nessa_cloud/copies/application/keeper.rs` | When the copies look again, and that signing out ends them |
| `crates/nessa-gateway-cloud/src/nessa_cloud/copies/infrastructure` | The copies' ports, answered by the sign-in, the account key and the artifact store; `locks.rs` lets the account key lock copies again |
| `crates/nessa-gateway-cloud/src/methods/copies` | The `copies.*` methods, and who may use them |
| `crates/nessa-chat-artifacts/src/artifact_wire.rs` | A copy's comments, in the shape `artifacts.listComments` has |
| `crates/nessa-server/src/composition/cloud_copies.rs` | Puts these together, over the leader's `cloud-copies.sqlite3` |
