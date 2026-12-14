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

- **HCMP-001**: With `NESSA_SANDBOX_PROVIDER=ec2` the gateway reads the names the cell stack writes (`NESSA_EC2_REGION`, `NESSA_EC2_LAUNCH_TEMPLATE`, `NESSA_EC2_LAUNCH_TEMPLATE_VERSION`, `NESSA_EC2_SUBNETS`, `NESSA_EC2_INSTANCE_TYPES`, `NESSA_SANDBOX_IMAGE`, `NESSA_BLOB_REGION`, `NESSA_BLOB_BUCKET`, `NESSA_BLOB_PREFIX`) and refuses to start when one is missing or unreadable. Only instance types the provider knows are offered. Per-service fake addresses (`NESSA_EC2_ENDPOINT`, `NESSA_BLOB_ENDPOINT`) and `NESSA_AWS_*` static keys are read only in the `ci` stage; a loopback `AWS_ENDPOINT_URL` without `NESSA_PUBLIC_ORIGIN` routes all AWS clients (EC2, S3, KMS, Cognito) to one local emulator using standard AWS credentials (`AWS_ACCESS_KEY_ID`/`AWS_SECRET_ACCESS_KEY`, falling back to the instance role when unset); everywhere else the keys are the instance role's. A sandbox's egress allows the gateway's own address and the bucket's, and a team chat started on such a gateway runs, sleeps and wakes on instances of the cell.
  Required scenarios: the-ec2-provider-reads-its-launch-and-blob-settings, only-known-sizes-are-offered, a-runner-may-reach-the-gateway-and-the-bucket
- **HCMP-002**: A snapshot lives at `<prefix>sandbox-snapshots/<id>` in the cell's bucket. The gateway signs one address for one method and one object with Signature Version 4, valid no longer than asked, than seven days, or than the keys that signed it. Whether an object is there, and its size, is read from a listing of exactly its key, because the gateway role may list its prefix and S3 answers 403, not 404, for a missing object to a role that may not list the whole bucket.
  Required scenarios: the-published-presigned-url-example, a-signed-address-names-the-bucket-the-key-and-the-session, a-signed-address-never-outlives-the-keys-that-signed-it, a-signed-address-lasts-at-most-seven-days, an-object-is-there-only-when-the-listing-names-it
- **HCMP-003**: `RunnerArchives` on the hosted gateway answers what the runner reported for that upload id, instance key and generation over its link, and only when the bucket holds an object of exactly that size and no larger than the bound. An upload no runner reported is not a snapshot; an object of another size, or too large, is refused. The sandbox controller is the one place that deletes a snapshot object: it ends every upload it asked for that became no snapshot (the runner did not answer, or the provider refused), the hosted store deletes that object for it, and the controller writes an `upload_ended` audit record with the instance, the cause, who started the operation, and whether the delete held. An audit record that cannot be written fails the operation after the delete has been tried.
  Required scenarios: a-snapshot-is-what-the-runner-reported-and-the-bucket-holds, an-upload-the-runner-never-reported-is-not-a-snapshot, an-object-larger-or-other-than-reported-is-refused, the-hub-answers-only-the-upload-its-runner-reported, an-upload-that-became-no-snapshot-is-abandoned
- **HCMP-004**: Every object in the snapshot folder is either named by a sandbox record or deleted. A signed upload address cannot be taken back, so a delete alone does not end an upload: a slow or late write can put the object back. The controller's sweep therefore asks the hosted store, which lists the folder at most every fifteen minutes, and ends each upload that no sandbox record names and that was last written at least thirty minutes ago, twice the life of an upload address. Each ending is an `upload_ended` audit record with the cause `unnamed`, the sweep as its initiator and the outcome of the delete; a delete that fails is recorded as failed and tried again at the next listing, and a record that cannot be written fails the sweep. No record can come to name such an object later, because an upload is confirmed as a snapshot only before its address runs out. When the records cannot be read, or the folder cannot be listed to its end, nothing is deleted. The rule reads the records as they are now: after the database is put back to an earlier time, snapshots written after that time are no longer named and are deleted, as a replaced snapshot always was. Putting the database forward again then needs those objects back from the bucket's kept versions.
  Required scenarios: an-object-is-unnamed-once-no-record-names-it-and-no-address-can-write-it, the-folder-is-listed-at-most-every-fifteen-minutes, the-sweep-ends-each-upload-no-record-names-and-audits-it, an-upload-confirmed-after-its-address-ran-out-is-refused, a-listing-reads-as-objects-and-whether-more-follow

The stress step `sandboxHosted` holds the four together end to end: a gateway
on the EC2 provider, a fake EC2 (`nessa-local-sandbox-host --cell ec2`) that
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
- [x] `lost` A runner that is lost cannot be snapshotted on EC2 (there is no exec). The sandbox controller gives such a generation up with no new snapshot after its budget; the model is `docs/state/services/gateway/sandbox-controller-forfeit.md`.
- [ ] `sink` The sandbox audit port is still filled by the in-memory sink in every composition, so `upload_ended` records, like every other sandbox audit record, last only as long as the process. The durable sink belongs to the audit stage of the stores work (P2-3).
- [x] `reclaim` The controller's sweep ends the uploads no record names (HCMP-004).
- [ ] `late` A runner that writes again after the size check, inside its address's fifteen minutes, changes a snapshot a record names; the restore then fails its digest check instead of restoring other bytes. The instance is stopped right after the snapshot, which ends the runner.
- [x] `image` A cell whose stack has no sandbox image yet starts with no sandbox provider: the stack's boot script writes the provider and its EC2 settings only once an image is set.
- [ ] `cell` The instance tags carry the gateway's deployment and the cell `local`; `NESSA_CELL_ID` is not read yet.
- [x] `emulator` A local AWS emulator run (`just aws-mock`, `verification/eval/enterprise/aws-emulator/suite.e2e.ts`) with `AWS_ENDPOINT_URL` routing EC2, S3, KMS, and Cognito to one loopback endpoint without `NESSA_PUBLIC_ORIGIN`.
- [ ] `live` A run in a real account (H-C) for what an emulator cannot prove: the production runner address (`wss://` on `NESSA_PUBLIC_ORIGIN` behind Caddy TLS), instance-role keys via IMDSv2, real Amazon Linux boot, NAT routing, and real IAM policy enforcement.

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

Codex round 2. Two findings. The folder sweep deleted objects from a task in
the composition with no audit record, and a failed delete was only a log
line. The structural cause: a second deleter outside the sandbox controller,
which is where every other sandbox effect gets its cause, initiator and
audit record. The hosted store now only reports (`unnamed`) and deletes when
asked (`discard`); `RunnerUploads::archive` deletes nothing; the controller
ends uploads in its own sweep and audits each one. The second finding, a
lost hosted runner that strands its chat, was the open `lost` item and is
closed by the controller's give-up rule.

Local round on the round 2 fix (one independent reviewer): no unaudited
delete and no race that deletes a named object. Fixed: a listing or record
read that fails is logged at each sweep and the listing is tried again at
the next sweep (the time of a listing is kept only once it succeeds); the
log line for an audit record that could not be written names the upload,
its cause and its outcome; the listing interval has its own check.
