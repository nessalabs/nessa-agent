# Sandbox root CA: the key that signs a deployment's sandbox certificates

## User intent

Each sandbox proves who it is with a short-lived certificate that the leader
signs. The key that signs them is a root of its own, made offline by the
operator, and it must reach the deployment without ever sitting in the database
in the clear or in a gateway setting. An operator brings it in with one
command, can replace it with the same command, and can later see who brought
which root in and when.

The contract is §11.1 of `docs/design/logical-gateway/enterprise-contracts.md`.
The command adds no state machine of its own. It writes one secret while it
holds the deployment's lease, so the order of two writers is the lease's
(`docs/state/services/gateway/deployment-leader.md`) and the sealed write is the
secrets store's (`docs/state/services/gateway/deployment-secrets.md`).

## Requirements

- **SRCA-001**: `nessa deployment import-sandbox-ca --cert FILE --key FILE` stores the root certificate and its private key as the deployment's sandbox root, in the secrets store's cell scope under `sandbox-root-ca`, sealed with the cell's key. The leader signs the next sandbox certificate with it. Running the command again replaces the root, and the command names the root it replaced.
  Required scenarios: an-imported-root-signs-the-next-workload-certificate, importing-again-replaces-the-root-and-names-the-one-replaced
- **SRCA-002**: A root that could not sign sandbox certificates is refused and nothing is written: a file that is not exactly one PEM certificate, a certificate that is not a certificate authority or whose key usage leaves out signing certificates, one not signed by its own key, a key file that is not exactly one PKCS#8 PEM key, a key that is not the certificate's, or a certificate not in force now.
  Required scenarios: a-root-that-could-not-sign-is-refused-and-nothing-is-written
- **SRCA-003**: The command takes the deployment's lease, so it is refused while a gateway of the deployment leads. Each import writes a `deployment.sandbox_ca_imported` audit record with the operator who ran it, the deployment, the epoch, the root's SHA-256 fingerprint, when it runs out, and the fingerprint it replaced. Neither the record nor the command's output holds the key. With no operator to name, or a file that cannot be read, nothing is written. The two files are read through a port the composition fills (`RootFiles`), so a file that is absent or unreadable is a checked case. When the audit record cannot be written, the command fails and says the import happened.
  Required scenarios: an-import-records-who-ran-it-which-root-and-which-it-replaced, an-import-with-no-one-to-name-an-unread-file-or-a-bad-root-writes-nothing, an-audit-that-fails-or-stalls-fails-the-command-and-says-the-import-happened
- **SRCA-004**: A shared deployment outside the `ci` stage never makes up a root. With a sandbox provider set and no imported root, its gateway refuses to start and names the command. A laptop gateway, which has no shared deployment, and the `ci` stage keep making their own root when none is stored. A stored root is never overwritten by a start.
  Required scenarios: a-shared-deployment-outside-ci-starts-only-with-an-imported-root
- **SRCA-005**: With `--if-absent` the command stores the root only when none is stored. When one is, it keeps it, reads neither file, writes no audit record, says so and succeeds, so a machine can run it before every start of its gateway and import exactly once. A stored root that cannot be read, such as when the key service does not answer, is not written over: the command is refused. It still takes the lease, so it is still refused while a gateway of the deployment leads or while a stopped gateway's lease has not run out; a machine that runs it before a start asks again for longer than a lease lasts. The gateway itself still never makes up a root (SRCA-004): on the AWS stack the root is made on the gateway's instance by its unit, not offline by an operator, and goes in through this command, so who imported it is the gateway's service account. If that first import's audit record cannot be written the command fails and says so, and the next start finds the root stored and records nothing more.
  Required scenarios: an-import-if-absent-stores-the-first-root-and-keeps-it-afterwards, a-stored-root-that-cannot-be-read-is-not-written-over

## Evidence

The stress step `sandboxRootImport` (in `two-replica.mjs`) runs the command
against a real deployment on Postgres with the fake KMS: an import before the
first start, a refusal while a gateway leads, a refusal of a certificate with
another root's key, an import asked only if none is stored that keeps
the stored root, and a second import that names the root it replaces. It
reads the two audit records and checks that a dump of the deployment's
database holds neither root's private key, as text or as the bytes of a
sealed column. The roots are made with the guide's own `openssl` command. The
harness runs in the `ci` stage with no sandbox provider, so the start rule
(SRCA-004) is held by its unit check only.

## Plan

- [x] `import` `nessa_sandbox::infrastructure::import_root`: the checks and the one write.
- [x] `command` `nessa deployment import-sandbox-ca` in `composition/deployment_command.rs`: lease, secrets store, audit record.
- [x] `start` `RootSource` in `composition/sandboxes.rs`: who may make up a root.
- [x] `stress` step `sandboxRootImport`.
- [ ] `egress` After a replacement, certificates signed by the old root stay valid for at most a day. The sandbox egress has to trust both roots for that long (§11.1); today it trusts the stored one. Owner: the sandbox egress listener (P2-6).
- [ ] `offline` `deploy/hosted/workload/issue.sh`, the offline script that makes the root next to the replica CA, comes with the hosted image.
- [x] `stack` The AWS stack's gateway brings a root in before it starts with a sandbox provider: its unit makes one on the instance and imports it with `--if-absent` (AWSDEP-006 in `aws-team-gateway.md`).

## Adversarial review

Local round before the first push (one independent reviewer): no blocker in
the import or the command. Fixed: the stress step looked for the key only as
text, which a sealed `bytea` column never shows (it now looks for the bytes
too); its evidence claimed more than a start with no sandbox provider shows;
a certificate authority whose key usage leaves out signing was let in; a key
in another PEM form was refused with a message that did not name the form,
and text around either block was stored with it (each file must now be
exactly one block, and what is stored is that block). Open and listed in the
plan: `stack`.

Codex round 1. One finding: the command read the two files straight from
disk, against "Seams at the process boundary", so no check could make a read
fail. The read is now the `RootFiles` port, filled by the composition, and
the command's core takes the two paths; an absent file and an unreadable one
are cases of the "writes nothing" check. The structural cause is the same one
the standard names: the driver did the outside read and handed the pure core
its result, so the core's tests started after the boundary.
