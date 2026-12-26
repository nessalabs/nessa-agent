# Boat sandbox provider: a team sandbox on Boat

## User intent

An organization that hosts its gateway on AWS (or anywhere) can run each team
chat's sandbox on Boat instead of on its own EC2 instances, which can cost
much less. Everything else stays where it is: the gateway, its database, the
blob store and the key service. The gateway asks for the sandbox through the
`SandboxProvider` port, exactly as it does on EC2 and Fly, and the answer has
to be safe to ask for again: a lost answer or a second caller must never leave
two sandboxes for one instance key, and a destroyed key must stay destroyed.
A sandbox wakes when an agent works in its chat and sleeps when idle, keeping
its files. The organization holds one Boat API key; the gateway keeps it
sealed with its key service and never writes it anywhere a sandbox, a log or
a stack can read it.

The create order is the SandboxBoatKey model
(`docs/state/services/gateway/sandbox-boat-key.md`). The pieces every tagged
cloud adapter shares are in `crates/nessa-sandbox/src/infrastructure/tagged.rs`.

## Requirements

- **BSBX-001** [model]: An instance key has at most one live sandbox at Boat, however many creates race, however late the listing is and whichever answers are lost, because every create for the key carries `key.name()` as its Idempotency-Key. Creates that answer a sandbox answer the same one; a create Boat answers for another body reads the key again; a destroyed key answers `KeyRetired`, because a destroy labels every sandbox `nessa_retired` before Boat deletes it and the sandbox Boat answers is read before it is believed.
  Model rules: gateway-sandbox-boat-key#AtMostOneLive, gateway-sandbox-boat-key#AnswersAgree, gateway-sandbox-boat-key#NoDeadAnswer, gateway-sandbox-boat-key#NoCreateAfterRetire, gateway-sandbox-boat-key#RetiredAnswered
  Required scenarios: racing-creates-make-one-sandbox, a-retry-with-another-body-answers-the-first-sandbox, a-replayed-retired-sandbox-is-retired, a-replayed-deleted-sandbox-is-retired, a-sandbox-being-deleted-reads-gone
- **BSBX-002**: The provider keeps the provider contract every `SandboxProvider` keeps (create, restore, stop, start, state, snapshot, destroy, list), run through the real adapter and the real Boat client against a server that speaks Boat's API.
  Required scenarios: the-provider-contract
- **BSBX-003**: Only a sandbox that carries the label `nessa_key` is a team sandbox. The account's other sandboxes (a person's own, an image build) are not listed, stopped or deleted.
  Required scenarios: the-accounts-other-sandboxes-are-not-team-sandboxes
- **BSBX-004**: Every field of the spec reaches the sandbox or the create is refused before any secret is read: the image is the Boat named snapshot made from it (none is `ImageNotAdmitted`), the size is a Boat machine type of the configured table and the disk no larger than the configured largest (`SizeNotOffered`; Boat sizes the disk itself and the spec label holds the asked size), and the egress rules reach the runner, which enforces them inside the sandbox as on EC2.
  Required scenarios: every-spec-field-reaches-the-sandbox-or-is-refused, an-image-with-no-snapshot-is-not-admitted, a-size-outside-the-table-is-refused
- **BSBX-005**: A failed call reads as what a retry may assume. A call that was not sent, a rate limit and a refusal Boat documents as making nothing are `Unavailable`; a lost answer or a 5xx after a change is `Uncertain`; a quota answer is the `Quota` refusal; a refused key is `Unavailable` and says so.
  Required scenarios: every-failed-change-reads-as-what-a-retry-may-assume, every-failed-change-reads-as-what-a-retry-may-assume-on-the-wire, a-refused-key-is-unavailable
- **BSBX-006**: The adapter signs in with the organization's one Boat API key, read through the `BoatKeys` port on each call, so a rotated key is used at once. With no key set every call is `Unavailable` and makes nothing. The key reaches no label, answer, sandbox or log line.
  Required scenarios: no-key-makes-nothing, a-rotated-key-is-used-at-once, the-key-is-never-shown
- **BSBX-007**: The runner's environment reaches it as one boot file in the create's `files` and nowhere else the adapter writes: not in a label, Boat's `env`, an answer or a log line. The file is the one boot environment format (`infrastructure/boot_environment.rs`), each name passes `EnvName`, and the image's boot script moves it root-only before the runner starts.
  Required scenarios: the-environment-is-one-boot-file, secrets-are-never-shown
- **BSBX-008**: A snapshot is taken through the `RunnerArchives` port into the upload the caller supplied, as on EC2, and the adapter declares `SnapshotMode::RunnerUpload`.
  Required scenarios: a-snapshot-goes-into-the-supplied-upload
- **BSBX-009**: A start resumes an archived sandbox and a stop archives it, keeping its disk; neither touches another generation's sandbox. A start of a sandbox that is being deleted is `NotFound`.
  Required scenarios: a-stop-keeps-the-disk-and-a-start-resumes-it, a-start-of-a-retired-key-is-not-found
- **BSBX-010** [model]: The retired label ends the key, not the machine. A sandbox Boat still holds after a destroy (its delete refused, lost or still running) stays in the key and deployment listings with the state Boat gives it, so the leader's sweep, which destroys every listed sandbox it is not serving, asks Boat to delete it again until it is gone. The key itself reads `Gone` and a create of it answers `KeyRetired`.
  Required scenarios: a-refused-delete-is-swept-again, boat-provider-racing-and-sweep
- **BSBX-011**: `NESSA_SANDBOX_PROVIDER=boat` puts a hosted gateway's team sandboxes on Boat while its snapshots stay in the deployment's bucket. The hosted settings are one compute choice (`ec2` with the `NESSA_EC2_` names, `boat` with the `NESSA_BOAT_` names; a name of the other provider is refused), the image, and the bucket with its own region (`NESSA_BLOB_REGION`). `NESSA_BOAT_ENDPOINT`, like every fake address, needs `NESSA_STAGE=ci`. The shared hosted composition (bucket, runner uploads, runner address) is written once; each provider is one file under `composition/hosted/`.
  Required scenarios: the-boat-provider-reads-its-machine-types-and-blob-settings, only-known-sizes-are-offered
- **BSBX-012**: `nessa deployment set-boat-key --key-file FILE [--if-absent]` stores the organization's Boat API key as the sealed secrets row `deployment/boat-api-key`, under the deployment's lease, and writes a `deployment.boat_key_set` audit record with the operator, the epoch, the key's fingerprint (`sha256:` and 16 hex) and the one it replaced. The key reaches no record, output or error. It follows the sandbox root CA's recorded-import rule (SRCA-006) through the same driver (`composition/operator_secret.rs`): the key is stored marked unrecorded, the mark comes off after the record is written, the next run writes an owed record first, and the provider refuses a key that still carries the mark. With no operator to name, an unread file, or a key that is not one printable word, nothing is written.
  Required scenarios: setting-the-boat-key-seals-it-and-records-who-and-which, a-key-whose-record-failed-is-not-used-until-the-next-run-records-it, no-one-to-name-an-unread-file-or-a-bad-key-writes-nothing, hosted-boat-key-and-sleep-pair
- **BSBX-013**: The sandbox image on Boat is the named snapshot `nessa-sbx-<image digest hex>`, made by `deploy/boat/build.sh` from the same archive as the EC2 image, whose sha256 is the digest (same runner, agents, helpers and digest check), with the runner started by the same systemd unit. Its boot script takes the boot file only on the sandbox's first boot: it waits for the file Boat delivers, refuses it if the file or its folder is a link, copies it root-only to `/etc/nessa/boot.env`, marks the first boot done, deletes the delivered copy and starts the runner from the kept one. Every later boot (a resume) starts from the kept file and never reads, follows or removes anything under the delivered path, which the sandbox user controls; a missing kept file after the first boot stops the boot rather than trusting a new delivery. The build moves the image's files through the deployment's bucket (a signed address that lasts an hour, removed afterwards), never through Boat's file API, and holds the Boat key only in a private header file.
  Required scenarios: the-first-boot-keeps-the-delivered-file, a-resume-starts-from-the-kept-file, a-later-file-never-reaches-the-runner, a-resume-never-follows-a-link-in-the-delivered-path, a-lost-kept-file-stops-the-boot, a-first-boot-through-a-link-is-refused, no-file-no-runner
- **BSBX-014**: Signing in with Boat from Settings › Accounts uses OAuth PKCE S256 (`account.read`), stays disconnected when cancelled, creates and configures the `nessa` environment on a new account without modifying an existing one (refusing non-admitted postures with `boat_environment_blocks_credentials` and revoking the grant), renews due short-lived tokens without leaking tokens into DOM or logs, and revokes refresh tokens on Disconnect (`docs/design/boat-sign-in.md`, `docs/state/services/gateway/cloud-box-sleep.md`).
  Required scenarios: boat-sign-in-refresh-and-revoke

## Plan

- [x] `model` SandboxBoatKey with negative controls for the Idempotency-Key, the read of the answered sandbox, the retired label and a listing that hides a labelled sandbox Boat still holds.
- [x] `client` The Boat client (boat-client-rs, vendored by workspace-sdk) carries create name, labels, files and network, sandbox labels, list filters and update labels.
- [x] `shared` `infrastructure/tagged.rs`, `infrastructure/boot_environment.rs` and `infrastructure/runner_upload.rs`: what Fly, EC2 and Boat share, owned once.
- [x] `adapter` `BoatSandboxProvider`, `FakeBoat`, the provider contract.
- [x] `stress` step `sandboxBoat` on `local_sandbox_host --fake boat`; the step body is shared with `sandboxEc2` (`lib/sandbox-cloud-play.mjs`).
- [x] `gateway` `NESSA_SANDBOX_PROVIDER=boat` in the hosted composition (BSBX-011); the key as a sealed deployment secret, set by an operator command (BSBX-012).
- [x] `stack` The AWS stack's `SandboxProvider` parameter (`ec2` or `boat`) writes the gateway's settings (AWSDEP-006).
- [x] `hosted-stress` pair step `sandboxHostedBoat` (two-replica, store-contract.yml): a hosted gateway on a shared deployment with a fake KMS, the key set by `nessa deployment set-boat-key` before the gateway listens (and kept by `--if-absent`), a team chat on a fake Boat (`local_sandbox_host --cell boat`) that starts the real runner from the sandbox's boot file, a sleep into the signed bucket through the runner's upload and a wake into the next generation with the first turn's file. It checks one audit record with the fingerprint and the operator, and that the key is in no Boat answer, label, log, audit record or database dump. Negative control: a fake Boat that accepts another key fails the step.
- [x] `image` `deploy/boat` makes the Boat named snapshot from the sandbox image, with the boot unit (BSBX-013; boot script checked by `deploy/boat/boot-test.sh` in local-auth.yml). The build itself has not run against real Boat: whether Boat machines boot with systemd (the provisioning refuses if not), the named snapshot's status names and the files API path are checked on the first live run (#1859).
- [ ] `live` A run against a real Boat account (real-account issue #1859): the boot unit on first boot and on resume, the boot file's path and owner, a repeated Idempotency-Key with another body and after deletion, machine type sizes and disk, the deletion operation's statuses, then Boat's network policy as an outside egress layer.

## Adversarial review

The Boat client change had a separate quality and adversarial review
(workspace-sdk `docs/reviews/boat-client-labels.md`): absent or null labels
now read as none, and a label update replaces every label, so the adapter
only retires sandboxes it found by their key label. The provider pull request
is reviewed by Codex. Codex round 1 found that a delete refused after the
label went on left the sandbox running and hidden from the sweep, because
`Gone` stood for both "the key is retired" and "the machine is going". The
listings now keep the machine's own state; only the key reads `Gone`
(BSBX-010, rules `RetiredIsSwept` and `SweptAway`).

## Verification

- Model: `node scripts/state-docs/check.mjs --models --page=gateway-sandbox-boat-key`: 807 states, every rule held, the liveness rule `SweptAway` among them; `probe-models.mjs --page=gateway-sandbox-boat-key` catches each negative control (Idempotency-Key off, answered sandbox not read, delete without the retired label, a listing that hides a labelled sandbox) and each witness.
- Adapter: `cargo test -p nessa-sandbox --features contract-tests --test boat`: 23 tests, the provider contract among them, through the real `boat_client` against `FakeBoat`. `--test ec2`, `--test fly` and the library tests still pass after the shared modules moved.
- Stress: `node verification/desktop/scripts/conversation-stress.mjs --only sandboxEc2,sandboxBoat` held at the defaults (the Boat step now also refuses a delete and checks the leader's sweep destroys the sandbox) and at `NESSA_STRESS_SANDBOXBOATS=3 NESSA_STRESS_SANDBOXEC2S=2` (9/9).
- Hosted Boat: `node verification/desktop/scripts/two-replica.mjs --only sandboxHostedBoat --rounds 3` held 3/3 (about 8 s a round); `conversation-stress.mjs --only sandboxHosted,sandboxBoat,sandboxEc2` held 7/7 on the cell host now shared by EC2 and Boat.
- Not yet: a real Boat account (plan item `live`).
