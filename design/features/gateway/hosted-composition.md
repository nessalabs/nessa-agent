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
- **HCMP-002**: A snapshot lives at `<prefix>sandbox-snapshots/<id>` in the cell's bucket. The gateway signs one address for one method and one object with Signature Version 4, valid no longer than asked, than seven days, or than the keys that signed it.
  Required scenarios: the-published-presigned-url-example, a-signed-address-names-the-bucket-the-key-and-the-session, a-signed-address-never-outlives-the-keys-that-signed-it
- **HCMP-003**: `RunnerArchives` on the hosted gateway answers what the runner reported for that upload id over its link, and only when the bucket holds an object of exactly that size and no larger than the bound. An upload no runner reported is not a snapshot; an object of another size, or too large, is deleted and refused.
  Required scenarios: a-snapshot-is-what-the-runner-reported-and-the-bucket-holds, an-upload-the-runner-never-reported-is-not-a-snapshot, an-object-larger-or-other-than-reported-is-refused-and-deleted

The stress step `sandboxHosted` holds the three together end to end: a gateway
on the EC2 provider, a fake EC2 (`nessa-local-sandbox-host --ec2-cell`) that
starts the real runner from each instance's user data, and a fake bucket that
verifies every signature itself. A team chat answers, sleeps into the bucket
through the runner's upload, and the next generation wakes from the bucket
with the first turn's file. A read with no signature is refused.

## Plan

- [x] `settings` `Ec2Settings` in the gateway's environment, with the `ci`-only fake addresses and keys.
- [x] `bucket` `nessa_aws::s3::S3Bucket`: signed addresses, signed `HEAD` and `DELETE`; no AWS SDK.
- [x] `archives` The hub records what a runner reported for an upload; `RunnerUploads` answers it after checking the bucket.
- [x] `compose` `composition/hosted.rs` builds the provider, the snapshot store and the spec template; `sandboxes.rs` chooses the place once (`Placed`).
- [x] `stress` step `sandboxHosted`.
- [ ] `lost` A runner that is lost cannot be snapshotted on EC2 (there is no exec); its sweep fails for that sandbox and goes on. Owner: the sandbox controller.
- [ ] `cell` The instance tags carry the gateway's deployment and the cell `local`; `NESSA_CELL_ID` is not read yet.
- [ ] `live` A run in a real account (H-C).

## Adversarial review

Recorded per round in the pull request.
