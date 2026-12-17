# Deployment secrets: sealed rows, key wraps and the signing key

## User intent

A team's gateway runs as several replicas over one database. A connector
token, a model key or a sandbox certificate saved through one replica must be
readable by whichever replica leads next, must not be readable from a copy of
the database alone, and a signature one leader made (a sandbox runner token, a
turn token) must check on every replica. An operator gives the deployment one
key per scope class (an AWS KMS key when hosted, a key file on one machine)
and nothing else.

This feature is the ports and their local adapters: `SecretStore`,
`SecretReader`, `KeyWrap` and `DeploymentSigner` in `crates/nessa-secrets`.
The AWS KMS adapter is `crates/nessa-kms-aws`, and the leader composes them
in `crates/nessa-server/src/composition/stores/secrets.rs`. The write order is the DeploymentSecrets model
(`docs/state/services/gateway/deployment-secrets.md`). The contract is
`docs/design/logical-gateway/enterprise-contracts.md` §18 asks 1, 2 and 7.

## Requirements

- **DSEC-001** [model]: A secret is one row at one place (scope and subject) with a revision. A write names the revision it read and lands only when that is still the row's revision and the writer's lease epoch is not behind the store's fence; otherwise it answers the revision found, or that the writer is deposed, and changes nothing. Revisions come from one counter and are never used twice, so a row removed and made again is not mistaken for the one read. Of writers racing on one revision exactly one lands.
  Model rules: gateway-deployment-secrets#NoLostUpdate, gateway-deployment-secrets#DeposedNeverWrites
  Required scenarios: store-memory, store-sqlite, store-postgres, racing-writers-memory, racing-writers-sqlite
- **DSEC-002**: A row holds only ciphertext. Its body is sealed with a data key made for that write, and the data key is wrapped by the key of the scope's class: the organization key for deployment, organization, person and profile secrets, the cell key for cell secrets. The class, the owning principal, the scope and the subject are bound into both the seal and the wrap, so a row copied to another place, a wrap from the other class, a damaged byte, or another key does not open. A key service that binds nothing does not weaken this, because the seal binds the same context itself.
  Required scenarios: key-wraps-memory, key-wraps-file, a-moved-row-does-not-open, another-key-does-not-read-the-rows
- **DSEC-003** [model]: The deployment has one signing key. A leader makes it only when the row is absent, at its own epoch, and every later leader adopts the stored one, so all leaders sign with the same key. The private half and the public half are two sealed rows that no caller of `SecretStore` can write or remove, and the private half is handed to no caller, a reader included (the sealed-rows port beneath is the adapter's and is not a caller's handle); a public row that does not open or names another key is replaced from the private half the next time a leader starts. A signature covers the length of its domain, the domain and the body, so a signature made for one domain never checks under another, a longer one that starts with it included.
  Model rules: gateway-deployment-secrets#OneSigner
  Required scenarios: racing-signers-memory, racing-signers-sqlite, a-deposed-leader-makes-no-signing-key
- **DSEC-004**: A reader reads rows and the public signing key without holding the lease. Nothing it runs is kept: its handle runs one `SELECT` statement at a time and nothing else, inside a read-only transaction that is never committed, so no statement can end that transaction or write outside it. It never creates the schema or moves the fence. On every read, in the transaction that reads, it tells three cases apart by what the store states at that moment: a store no leader has opened yet (the file, the fence table or the schema's version record is absent) reads as no row; a store at another schema version is refused; anything else that fails is an outage. A reader keeps no verdict or connection from an earlier read, so a store replaced or moved to another version is seen on the next read. The store file itself must be a regular file of the current user and not a link, but links in the folders above it are followed: a macOS temporary folder sits under `/var`, a link to `/private/var`. SQLite's own no-link flag refuses a link anywhere in the path, so on Unix the reader resolves the folder first and opens the store under the resolved folder with that flag, which still refuses a store replaced by a link after the first check. Windows keeps the path as given: a resolved Windows path is a `\\?\` path the storage opener refuses.
  Required scenarios: a-reader-neither-writes-nor-opens-the-store, a-reader-opens-a-store-under-a-linked-directory-but-not-a-linked-file
- **DSEC-005**: The local key wrap keeps one key file per scope class in a private folder. The file is made once, published without replacing one already there, and every open flushes the folder before it uses the key, whichever process made the file, so two processes starting together and a crash after the first write end with one key that opens everything wrapped under it.
  Required scenarios: a-key-file-is-made-once, racing-opens-share-one-key

- **DSEC-006**: On a hosted deployment the key of each scope class is an AWS KMS key. A data key is wrapped with KMS Encrypt and opened with Decrypt, the wrap context is the encryption context, and Decrypt names the key, so a blob made under another key or another context does not open (`Damaged`). An outage (no connection, a 5xx, a 429 or 408, throttling, a key that is briefly unavailable) is tried once more and reported as unavailable; a refusal by policy or key state is reported as refused and not retried. A grant that denies Decrypt for the private subjects (`deployment-signer` and `rotating-signer`, `PRIVATE_SUBJECTS`) can still open the public half. Requests are signed with Signature Version 4 from static keys or the instance role, and a key id, region or endpoint that is not plain is refused before any call. Every error name KMS documents for Encrypt and Decrypt reads as exactly one of damaged, outage or refused.
  Required scenarios: key-wraps-kms, a-wrap-opens-only-under-the-key-that-made-it, an-outage-and-a-refusal-are-told-apart, a-verifier-grant-cannot-open-the-signing-key, every-key-service-answer-reads-as-one-kind
- **DSEC-008**: A deployment can also hold one rotating signing key, kept with the newest rotations it made in one sealed row that no caller of `SecretStore` can read, write or remove. The signer is made with a fixed policy: the signing domain and body of a rotation and how many rotations it keeps. A leader makes the row only when it is absent, at its own epoch, and every later leader adopts the stored one. A rotation makes a fresh key, signs the policy's body naming the key it replaces and the new one with the key it replaces under the policy's domain, keeps only the newest rotations the policy allows, and is written only if the row is still the one read and the leader's epoch holds: of leaders rotating from one key exactly one lands, a deposed leader's rotation is refused, and a rotation from a key the row no longer holds writes nothing. A row whose kept rotations are more than the policy allows, are not one chain ending at its key, or do not check under the policy is damaged and is not used. A signer reads the row's revision on every use and opens the row again only when it moved, so it signs with the newest key it read. The rotation answers the leader's epoch, the key replaced, the new key and the row's revision before and after.
  Required scenarios: rotating-signer-memory, rotating-signer-sqlite
- **DSEC-007**: The leader keeps sandbox secrets (the sandbox root CA at cell scope, bootstrap tokens), the runner token signing key and model provider keys in this store, so the next leader reads what the last one saved and checks the runner tokens it signed. A shared deployment seals with a key service, one key for the organization and another for the cell; a replica wraps and opens a throwaway key with each of its two keys before it stands by and refuses to start when either fails (no key named, a key the service does not know, a role that may not decrypt, no answer), so a standby that could not lead is not waiting. A store whose signing key or sandbox root no longer opens (the key that sealed it is gone) refuses to start and says so; neither is made again in place, since tokens and sandboxes already trust the old one. A local deployment seals with key files. A new leader needs the key service to open the signing key, so no replica leads while the key service is down. The sandbox root is made once and every later leader reads it. A model key's row is named by a digest of its organization, team and provider, each after its own length, so any id has a row and no two share one. A row that no longer opens (a lost key) can be replaced and removed; its old body is not answered. Sandbox writes and deletes do not open the row they replace. Team connector credentials keep their own store (their tokens and their revocation queue change in one transaction), and the key that seals its rows is a row here, made once and read by every later leader, so the same tokens open on the next replica. When that key row does not open, it is left as it is, team connectors are off for the run and the rest of the gateway starts. A model key change answers the key it replaced; while the key service does not answer, a change is refused `model_account_store_unavailable` and nothing is saved. A deposed leader's write is refused. The eval story `verification/eval/enterprise/stories/pair-secrets-failover.ts` runs this on two replicas with a fake key service.
  Required scenarios: sandbox-secrets-and-runner-tokens-outlive-their-leader, a-model-key-change-answers-the-key-it-replaced, every-organization-and-team-has-a-key-row-of-its-own, a-row-that-does-not-open-is-replaced-and-removed, the-sandbox-root-is-made-once, the-key-service-is-tried-before-standing-by, the-connector-row-key-is-made-once, secrets-failover-and-kms-outage

## Plan

- [x] `model` DeploymentSecrets: compare-and-set on the revision, the fence, fresh revisions, the signer adopted from the row; four negative controls and three witnesses.
- [x] `ports` `KeyWrap` per scope class with `WrapContext`, `SecretStore`/`SecretReader` over `SealedRows`/`SealedReads`, `DeploymentSigner`/`SignerPublic` with `SigningDomain`.
- [x] `adapters` SQL rows on SQLite and Postgres, memory rows, the key file wrap and a memory wrap; `SqlReader` in `nessa-sql`.
- [x] `contract` Suites any adapter runs under the `contract-tests` feature: `key_wrap_contract`, `secret_store_contract`, `signer_race_contract`, `writer_race_contract`.
- [x] `kms` `nessa-kms-aws` `KeyWrap` over KMS Encrypt/Decrypt with the wrap context as the encryption context; `nessa-aws` owns Signature Version 4 and AWS keys; a fake KMS that checks signatures, key ids and contexts.
- [x] `compose` The leader opens the store; sandbox secrets, runner tokens and model keys move onto it; eval story `verification/eval/enterprise/stories/pair-secrets-failover.ts`.
- [x] `rotating` `RotatingSigner` (DSEC-008) for the enterprise authority's view key, with `rotating_signer_contract`, which also writes one damaged row per check the signer makes on open (too many rotations, an unlinked chain, a chain not ending at the key, a bad or short signature); its keyring and chain are modelled in `docs/state/services/enterprise/authority-key-rotation.md` (ENT-1).
- [ ] `turn-tokens` Turn tokens are signed with `DeploymentSigner` when a leader mints them (the turn launch change); until then the egress keeps its signer files.

## Adversarial review

Local review rounds: an independent reviewer, then `/code-review high`.

Round 1. The structural cause: guarantees were stated in one layer and kept
in another. The wrap context was assembled by each adapter, the public key sat
beside the row in the clear, callers passed raw bytes to sign, and the reader
was read-only by convention. Fixed: the application owns `WrapContext` and the
seal binds it whatever the wrap does; the public key is a second sealed row;
`sign` takes a `SigningDomain`; the signer rows are reserved; the reader's
engine refuses writes (a read-only SQLite connection, a read-only Postgres
transaction); the wrap contract tries every scope against every other place
and every damaged byte. The compare was briefly read before the counter row
was locked; the lock now comes first and `writer_race_contract` fails without
it. Kept: the revision is not bound into the seal (an older sealed row put
back by someone who can write the database opens; the fence and the
database's own access rule are what stop that writer); a reader handle is not
a database permission.

Round 2. The structural cause: "this store is not opened yet" was guessed from
an error's text and SQLSTATE, so a missing table in an opened store, a
half-made schema and a store at another version all read as "no row". Fixed:
the reader decides from what the store states (file, fence table, version
record) before the first read, checks the schema version, and every other
failure stays an outage. Also fixed: `SqlError::Unopened` in the browser
session journal's error mapping; the signing domain is framed by its length;
a public key row that does not open is replaced from the private half; the key
folder is flushed after the key file is published; the SQL rows keep one
reader.

Round 3. No must-fix. The structural cause, the second core rule: a check
holds only for what it looked at, and three checks were stretched. The reader
judged the store once and kept the verdict (and, on SQLite, the connection)
for later reads; read-only was a statement the same transaction could undo;
the folder flush was done by the process that made the key file and assumed by
the one that found it. Rebuilt so each guarantee is kept at every use: a
reader opens and judges the store inside each read transaction, a reader's
transaction is rolled back whatever ran in it, and every open flushes the key
folder. Also: no caller is handed the private signing key (a verifier still
holds the organization key wrap, so on AWS the verifier's KMS grant must deny
Decrypt for the `deployment-signer` and `rotating-signer` subjects, which
`PRIVATE_SUBJECTS` names; that condition ships with the KMS adapter); the SQLite reader opens only a private file and follows no link;
the writer race runs one store handle per writer; racing key file opens are
tested. Kept: the Postgres contract reports "did not run" without
`NESSA_POSTGRES_URL` (the `store-contract` workflow sets it).

Codex round 1 (after the three local rounds). One finding: a Postgres reader
could run `COMMIT` through `query` and then write in a new transaction. The
cause is the round 3 cause once more, from the other side: read-only was kept
by refusing the writes that were thought of, not by admitting only what cannot
write. A reader's `query` now admits a single `SELECT` on both engines, and
the reader contract tries every transaction-control statement, a writing
`WITH`, `SELECT INTO` and two statements in one.

PR 2, round 1 (an independent reviewer; no must-fix, seven should-fix). Two
structural causes. A rule stated for the deployment was checked only on the
path the first leader takes: the key service was read after the lease was
won, the failover step passed on a call that succeeds on nothing, and the
root and throttling rules had no failing mutation. And the composition turned
foreign facts into the store's terms by formatting and by opening rows: ids
pasted into a subject, a previous value read to learn a revision. Fixed: the
key wraps are built before a replica stands by and handed to the leader; the
stress step starts a replica with no key service and counts key service calls
across the successor's removal; the model key row is a digest of its
length-framed parts; writes that need no previous value read only the
revision, and a row that does not open is replaced; the error table is tested
name by name; the fake refuses a stale date and a wrong content type.

PR 2, round 2 (`/code-review high`; four important, six small). The same
cause as round 1, one step further: the check before standby read the
configuration and never used the keys, and the instance role source relied on
another constructor to set up TLS first. Fixed: `KeyWraps::check` wraps and
opens with both keys before a replica stands by, the stress step starts a
replica with a mistyped key, and the instance role source sets up TLS itself.
A lost key file is now stated: the gateway refuses to start and says which
key is missing. A model key saved in the old key file is not carried over.

## Verification

- `spec_dsec_001_store_memory`, `spec_dsec_001_store_sqlite`, `spec_dsec_001_store_postgres`, `spec_dsec_001_racing_writers_memory`, `spec_dsec_001_racing_writers_sqlite`, `spec_dsec_002_key_wraps_memory`, `spec_dsec_002_key_wraps_file`, `spec_dsec_002_a_moved_row_does_not_open`, `spec_dsec_002_another_key_does_not_read_the_rows`, `spec_dsec_003_racing_signers_memory`, `spec_dsec_003_racing_signers_sqlite`, `spec_dsec_003_a_deposed_leader_makes_no_signing_key`, `spec_dsec_008_rotating_signer_memory`, `spec_dsec_008_rotating_signer_sqlite`, `spec_dsec_005_a_key_file_is_made_once`, `spec_dsec_005_racing_opens_share_one_key` in `crates/nessa-secrets/tests/contract.rs`. The Postgres store also runs the signer and writer races and the rotating signer contract when `NESSA_POSTGRES_URL` is set (the `store-contract` workflow).
- `spec_dsec_004_a_reader_neither_writes_nor_opens_the_store` in `crates/nessa-sql/tests/contract.rs`.
- `spec_dsec_006_key_wraps_kms`, `spec_dsec_006_a_wrap_opens_only_under_the_key_that_made_it`, `spec_dsec_006_an_outage_and_a_refusal_are_told_apart`, `spec_dsec_006_a_verifier_grant_cannot_open_the_signing_key` in `crates/nessa-kms-aws/tests/kms.rs`; `spec_dsec_006_every_key_service_answer_reads_as_one_kind` in `crates/nessa-kms-aws/src/client.rs`; `spec_dsec_007_the_key_service_is_tried_before_standing_by` in `crates/nessa-kms-aws/tests/kms.rs`.
- `spec_dsec_007_sandbox_secrets_and_runner_tokens_outlive_their_leader`, `spec_dsec_007_a_model_key_change_answers_the_key_it_replaced`, `spec_dsec_007_every_organization_and_team_has_a_key_row_of_its_own`, `spec_dsec_007_a_row_that_does_not_open_is_replaced_and_removed`, `spec_dsec_007_the_sandbox_root_is_made_once`, `spec_dsec_007_the_connector_row_key_is_made_once` in `crates/nessa-server/src/composition/stores/secrets.rs`.
- Eval story `verification/eval/enterprise/stories/pair-secrets-failover.ts` (replacing `secretsFailover.mjs`).
- Model `gateway-deployment-secrets` with probes in `scripts/state-docs/probes/deployment-secrets.mjs`.
