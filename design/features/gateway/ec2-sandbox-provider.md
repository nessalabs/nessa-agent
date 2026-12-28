# EC2 sandbox provider: a team sandbox on an AWS instance

## User intent

An organization that hosts its gateway on AWS runs each team chat's sandbox
on its own EC2 instance. The gateway asks for the instance through the
`SandboxProvider` port, exactly as it does on Fly, and the answer has to be
safe to ask for again: a lost answer or a second caller must never leave two
machines for one instance key, and a destroyed key must stay destroyed. A
sandbox holds no AWS credentials, boots with the environment the gateway gave
it, and saves its workspace to the cell's blob store.

The create order is the SandboxEc2Key model
(`docs/state/services/gateway/sandbox-ec2-key.md`). The stack that
provides a cell in AWS, and the gateway role's permissions, are in
`deploy/aws/cdk`.

## Requirements

- **ESBX-001** [model]: An instance key has at most one live instance at EC2, however many creates race, however late the listing is and whichever answers are lost, because every `RunInstances` for the key carries `key.name()` as its client token. Creates that answer an instance answer the same one; a create whose user data differs reads the key again; a destroyed key answers `KeyRetired`, and an instance made for it after EC2 forgot the token is terminated by the create that made it.
  Model rules: gateway-sandbox-ec2-key#AtMostOneLive, gateway-sandbox-ec2-key#AnswersAgree, gateway-sandbox-ec2-key#NoDeadAnswer, gateway-sandbox-ec2-key#NoCreateAfterRetire
  Required scenarios: racing-creates-make-one-instance, a-retry-with-other-user-data-answers-the-first-instance, a-terminated-answer-is-retired, a-terminated-token-is-retired, a-create-after-the-destroy-undoes-itself
- **ESBX-002**: The provider keeps the provider contract every `SandboxProvider` keeps (create, restore, stop, state, snapshot, destroy, list), run through the real adapter against a server that speaks the EC2 Query API.
  Required scenarios: the-provider-contract
- **ESBX-003**: Only an instance that carries the tag key `nessa_key` is a sandbox. Other instances of the cell carry its deployment tag too and are not listed, stopped or terminated.
  Required scenarios: the-cells-other-instances-are-not-sandboxes
- **ESBX-004**: Every field of the spec reaches the instance or the create is refused before any secret is read: the image is the AMI tagged with it and with the spec's deployment (none is `ImageNotAdmitted`), the size is an instance type of the configured table, and the disk is the root volume, no smaller than the AMI's own and no larger than the configured bound (`SizeNotOffered`).
  Required scenarios: every-spec-field-reaches-the-instance-or-is-refused, an-image-with-no-ami-is-not-admitted, a-disk-smaller-than-the-images-root-is-refused, a-size-outside-the-table-is-refused
- **ESBX-005**: A failed call reads as what a retry may assume. A call that was not sent, throttling and missing capacity are `Unavailable`; a lost answer or a 5xx after a change is `Uncertain`; quota is the `Quota` refusal. An instance EC2 does not know yet is not taken for a terminated one.
  Required scenarios: every-failed-change-reads-as-what-a-retry-may-assume, an-unknown-instance-is-not-taken-for-terminated, a-failed-check-after-the-create-is-uncertain
- **ESBX-006**: Every call is signed with Signature Version 4 from the gateway's own credentials (its instance role, renewed before it expires). A call signed with another key is refused and changes nothing.
  Required scenarios: the-published-signature-example, a-wrong-key-is-refused, the-instance-role-signs-and-renews
- **ESBX-007**: The runner's environment reaches it as the instance's user data and nowhere else the adapter writes: not in a tag, an answer or a log line. Each name passes `EnvName` before it is written, the text is at most 16 KB, and the AMI's boot script hands every value to the runner unchanged.
  Required scenarios: the-boot-script-hands-the-environment-unchanged, the-environment-reads-back-and-is-bounded, user-data-is-never-shown
- **ESBX-008**: A snapshot is taken through the `RunnerArchives` port into the upload the caller supplied, since EC2 has no exec call and a sandbox has no instance role.
  Required scenarios: a-snapshot-goes-into-the-supplied-upload
- **ESBX-009**: The adapter declares `SnapshotMode::RunnerUpload`: no snapshot of an instance can be made while its runner is not connected. The controller reads that and, when a runner stays lost past the give-up budget, gives its generation up with the snapshot the record already holds and stops the instance, instead of asking for a snapshot on every sweep ([sandbox-controller-forfeit](../../../docs/state/services/gateway/sandbox-controller-forfeit.md)).
  Required scenarios: a-lost-runners-disk-cannot-be-snapshotted, a-lost-runners-generation-is-given-up

## Plan

- [x] `model` SandboxEc2Key with negative controls for the client token, the read of the answered instance and the check after the create.
- [x] `client` EC2 Query API client with Signature Version 4, instance-role credentials and a strict XML reader; no AWS SDK.
- [x] `adapter` `Ec2SandboxProvider`, `FakeEc2`, the provider contract.
- [x] `boot` `ec2/boot.rs` owns the user data; the stack builds the arm64 AMI with its boot unit ([aws-sandbox-image](aws-sandbox-image.md)).
- [x] `stress` step `sandboxEc2` on `local_sandbox_host --ec2-fake`.
- [x] `stack` The cell's AWS resources as a CDK app (`deploy/aws/cdk`).
- [x] `archives` The hosted composition implements `RunnerArchives` from what the runner hub recorded for the upload (`hosted-composition.md`, HCMP-003).
- [ ] `live` A run against a real account: a dry-run launch under the gateway role, and a repeated client token after its instance is terminated.

## Adversarial review

Two local independent rounds, then Codex.

Local round 1. One blocker: `list_deployment` took the gateway's own instance
for a sandbox, since the cell's deployment tag is on everything. The
structural cause of the round: `FakeEc2` encoded the adapter's assumptions
and not EC2's (no foreign instances, no role, no minimum volume, its own
answer for a terminated token). Fixed: listings filter on the tag key
`nessa_key` (ESBX-003); `IdempotentInstanceTerminated` is the retired answer;
the root device and its smallest size are read from the AMI;
`InvalidInstanceID.NotFound` on a change is not success; and the fake refuses
what EC2 and the role would.

Local round 2. No blocker. A security group description EC2 would refuse,
and the limit of the retired answer when a retry carries other user data and
the terminated instance is no longer listed (it is `Unavailable`, and makes
no instance), now stated in the state page.

Codex rounds 1 to 4 each found one departure from the repository's standards
rather than a defect in the adapter: prose headers in the scripts, a workflow
of its own instead of a step in `gateway-contract`, the boot script's own
copy of the environment-name rule (now only `EnvName`, with the provider
writing the exports), and this file. The cause was one: the change was not
read against `CODING_STANDARDS.md` gate by gate before the first push. It has
been now.

Kept as designed: secrets in user data are readable by AWS principals of the
account that may describe instance attributes (the account is the trust
boundary, `deploy/aws/README.md`); a key is pinned to one subnet so a retry
sends the same request; nothing has run against a real account.

## Verification

- `spec_esbx_001_*`, `spec_esbx_002_the_provider_contract`, `spec_esbx_003_*`, `spec_esbx_004_*`, `spec_esbx_005_an_unknown_instance_is_not_taken_for_terminated`, `spec_esbx_005_a_failed_check_after_the_create_is_uncertain`, `spec_esbx_006_a_wrong_key_is_refused`, `spec_esbx_006_the_instance_role_signs_and_renews`, `spec_esbx_007_the_boot_script_hands_the_environment_unchanged`, `spec_esbx_008_a_snapshot_goes_into_the_supplied_upload`, `spec_esbx_009_a_lost_runners_disk_cannot_be_snapshotted` in `crates/nessa-sandbox/tests/ec2.rs`.
- ESBX-009 `a-lost-runners-generation-is-given-up`: `a_lost_runner_only_it_could_snapshot_is_given_up_with_the_last_snapshot` and `a_runner_that_dials_again_is_not_given_up` in `crates/nessa-sandbox/tests/controller.rs`, and the second half of stress step `sandboxEc2`, which runs a `SandboxController` over the adapter and the fake EC2 API.
- `spec_esbx_005_every_failed_change_reads_as_what_a_retry_may_assume` in `crates/nessa-sandbox/src/infrastructure/ec2.rs`; `spec_esbx_006_the_published_signature_example` in `crates/nessa-aws/src/sigv4.rs`; `spec_esbx_007_the_environment_reads_back_and_is_bounded` in `ec2/boot.rs`; `spec_esbx_007_user_data_is_never_shown` in `ec2/query.rs`.
- Model `gateway-sandbox-ec2-key` with probes in `scripts/state-docs/probes/sandbox-ec2-key.mjs`.
- Stress step `sandboxEc2`.
