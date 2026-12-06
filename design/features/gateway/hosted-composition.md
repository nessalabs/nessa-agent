# Hosted composition: a team gateway on its AWS cell

## User intent

An organization's hosted gateway runs on one instance in its AWS cell. When
the cell's settings name the EC2 provider, a team chat's sandbox is an EC2
instance of that cell, its workspace is saved to the cell's bucket when it
sleeps, and the next wake restores it from there. The gateway holds the only
AWS credentials: a sandbox reaches the bucket through an address the gateway
signed for one object and a short time, and the gateway believes a snapshot
only when the bucket holds what the runner reported.

The provider's own rules are in `ec2-sandbox-provider.md`. The sleep and wake
order is the sandbox controller's (`docs/state/services/gateway/`); this
feature adds no state of its own beyond the hub's record of the last upload a
runner reported, which is read by the upload's id and replaced by the next.

## Requirements

- **HCMP-001**: With `NESSA_SANDBOX_PROVIDER=ec2` the gateway reads the names the cell stack writes (`NESSA_EC2_REGION`, `NESSA_EC2_LAUNCH_TEMPLATE`, `NESSA_EC2_LAUNCH_TEMPLATE_VERSION`, `NESSA_EC2_SUBNETS`, `NESSA_EC2_INSTANCE_TYPES`, `NESSA_SANDBOX_IMAGE`, `NESSA_BLOB_BUCKET`, `NESSA_BLOB_PREFIX`) and refuses to start when one is missing or unreadable. Only instance types the provider knows are offered. The address of a fake EC2 or bucket and static keys are read only in the `ci` stage; everywhere else the keys are the instance role's. A sandbox's egress allows the gateway's own address and the bucket's, and a team chat started on such a gateway runs, sleeps and wakes on instances of the cell.
  Required scenarios: the-ec2-provider-reads-its-launch-and-blob-settings, only-known-instance-types-are-offered, a-runner-may-reach-the-gateway-and-the-bucket
- **HCMP-002**: A snapshot lives at `<prefix>sandbox-snapshots/<id>` in the cell's bucket. The gateway signs one address for one method and one object with Signature Version 4, valid no longer than asked, than seven days, or than the keys that signed it. Whether an object is there, and its size, is read from a listing of exactly its key, because the gateway role may list its prefix and S3 answers 403, not 404, for a missing object to a role that may not list the whole bucket.
  Required scenarios: the-published-presigned-url-example, a-signed-address-names-the-bucket-the-key-and-the-session, a-signed-address-never-outlives-the-keys-that-signed-it, a-signed-address-lasts-at-most-seven-days, an-object-is-there-only-when-the-listing-names-it
- **HCMP-003**: `RunnerArchives` on the hosted gateway answers what the runner reported for that upload id, instance key and generation over its link, and only when the bucket holds an object of exactly that size and no larger than the bound. An upload no runner reported is not a snapshot; an object of another size, or too large, is deleted and refused. The controller ends every upload it asked for that became no snapshot (the runner did not answer, or the provider refused), and the hosted store deletes its object.
  Required scenarios: a-snapshot-is-what-the-runner-reported-and-the-bucket-holds, an-upload-the-runner-never-reported-is-not-a-snapshot, an-object-larger-or-other-than-reported-is-refused-and-deleted, the-hub-answers-only-the-upload-its-runner-reported, an-upload-that-became-no-snapshot-is-abandoned
- **HCMP-004**: Every object in the snapshot folder is either named by a sandbox record or deleted. A signed upload address cannot be taken back, so a delete alone does not end an upload: a slow or late write can put the object back. The leader therefore lists the folder every fifteen minutes and deletes each object that no sandbox record names and that was last written at least thirty minutes ago, twice the life of an upload address. No record can come to name such an object later, because an upload is confirmed as a snapshot only before its address runs out. When the records cannot be read, or the folder cannot be listed to its end, nothing is deleted. The rule reads the records as they are now: after the database is put back to an earlier time, snapshots written after that time are no longer named and are deleted, as a replaced snapshot always was. Putting the database forward again then needs those objects back from the bucket's kept versions.
  Required scenarios: an-object-no-record-names-is-deleted-once-no-address-can-write-it, an-upload-confirmed-after-its-address-ran-out-is-refused-and-deleted, a-listing-reads-as-objects-and-whether-more-follow

The stress step `sandboxHosted` holds the four together end to end: a gateway
on the EC2 provider, a fake EC2 (`nessa-local-sandbox-host --ec2-cell`) that
starts the real runner from each instance's user data, and a fake bucket that
verifies every signature itself and refuses what the cell's role may not do (a key outside the prefix, a read of a missing object, an address that lasts over seven days). A team chat answers, sleeps into the bucket
through the runner's upload, and the next generation wakes from the bucket
with the first turn's file. A read with no signature is refused. An hour-old
object that no sandbox names is deleted by the sweep, which reads the folder
one object a page, and an object written a moment ago is kept.

## Plan

- [x] `settings` `Ec2Settings` in the gateway's environment, with the `ci`-only fake addresses and keys.
- [x] `bucket` `nessa_aws::s3::S3Bucket`: signed addresses, signed `HEAD` and `DELETE`; no AWS SDK.
- [x] `archives` The hub records what a runner reported for an upload; `RunnerUploads` answers it after checking the bucket.
- [x] `compose` `composition/hosted.rs` builds the provider, the snapshot store and the spec template; `sandboxes.rs` chooses the place once (`Placed`).
- [x] `stress` step `sandboxHosted`.
- [ ] `lost` A runner that is lost cannot be snapshotted on EC2 (there is no exec), so the lost-runner sweep fails for that sandbox on every pass and its instance keeps running. The controller needs a way to give up a generation with no new snapshot. Owner: the sandbox controller (P2-6). This must land before a live cell.
- [x] `reclaim` The leader's sweep of the snapshot folder (HCMP-004).
- [ ] `late` A runner that writes again after the size check, inside its address's fifteen minutes, changes a snapshot a record names; the restore then fails its digest check instead of restoring other bytes. The instance is stopped right after the snapshot, which ends the runner.
- [ ] `image` A cell whose stack has no sandbox image yet writes an empty `NESSA_SANDBOX_IMAGE`, and the gateway refuses to start. The stack should leave the provider unset until an image is built.
- [ ] `cell` The instance tags carry the gateway's deployment and the cell `local`; `NESSA_CELL_ID` is not read yet.
- [ ] `live` A run in a real account (H-C). The production runner address (`wss://` on the public origin) and instance-role keys are run only there; the stress gateway has no public origin and uses static keys.

## Adversarial review

Local round before the first push (one independent reviewer): no blocker.
Fixed: the object check was a `HEAD`, which the cell's bucket policy answers
with 403 for a missing object, and the fake bucket answered 404, so the fake
held the adapter's assumption and not S3's (now a listing, and the fake
refuses as the policy does); an upload that became no snapshot was left in
the bucket with no owner (the controller now ends it); the bucket host and
the snapshot limit each had a second copy. Open and listed in the plan:
`lost`, `late`, `image`.

Codex round 1. One finding: a slow upload can finish after `abandon` deleted
its object, and nothing would ever delete it. The structural cause, shared
with the local round's finding about leftover uploads: a delete was treated
as the end of an upload, while its signed address goes on working. The owner
is now a rule over the whole folder (HCMP-004), not a delete per event;
`abandon` stays as the prompt path. The local review of the fix confirmed
that no record can come to name a swept object, and asked for the restore
case to be stated (it is, in HCMP-004 and the guide).
