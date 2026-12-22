# Hosted team gateway: operating one deployment

A hosted team gateway keeps one organization's records in a Postgres database
that all of its replicas share. The `nessa deployment` commands administer that
database from any machine that can reach it. They read two settings,
`NESSA_DEPLOYMENT_DATABASE_URL` and `NESSA_DEPLOYMENT_ID`, and need none of a
replica's other settings such as its slot or identity files. They are not for a
laptop gateway, which has no shared deployment and refuses them.

This page covers `check`, `recreate`, `adopt-restore` and `import-sandbox-ca`.
The design is in
[the enterprise contracts](../../design/logical-gateway/enterprise-contracts.md)
(§2.8, §11.1, §13.1).

## Check the database against this build

```sh
nessa deployment check
```

It lists every part of the deployment's database with the version it found and
the version this build needs, and writes nothing:

```text
deployment acme
d_acme.deployment_lease: version 2, ok
d_acme.leader_route: version 1, ok
d_acme.registry_documents: version 1, ok
r_acme.event_stream: version 1, ok
sbrowsersessions_acme.nessa_store_fence: version 1, ok
...
```

A part reads `not made yet` before the gateway has started for the first time.
That is fine: the first start makes it.

A part that reads `version 3, this build needs 2` is from another build. The
command then fails, and so does every replica of this build: a gateway never
starts on a database made by another version, and never changes it to fit.
Run the build that made the database, or recreate the deployment.

## Recreate a deployment

```sh
nessa deployment recreate --confirm acme
```

This deletes every record of the deployment (chats, people, sessions, the
registry) and makes the database parts again, empty, for this build. The model
usage ledger is kept. There is no undo.

It is refused in two cases:

- A gateway of the deployment is still running. Stop every replica and wait
  for the lease to run out (10 seconds by default), then run it again.
- The id after `--confirm` is not this deployment's id.

The recreated deployment is a new store. Its first leader starts at an epoch
above every epoch the old one reached, with a new store incarnation, so no
token, sandbox or leftover process of the old one is accepted.

`recreate` writes a `deployment.recreated` row to the deployment's audit schema
(`a_<D>.audit_events`), which it never wipes.

Empty each replica's data folder before you run `nessa auth init` or start a
replica again. The folder still holds the old gateway's private key, which
belongs to the old gateway id, so a new deployment on it is refused with
`native pairing gateway key unavailable: PrivateState(Conflict)`.

`recreate` does not destroy the deployment's sandbox machines. Destroy them at
the provider before you run it.

## Put a deployment back to an earlier time

`adopt-restore` replaces the deployment's records with those of an earlier
point in time. Unlike the two commands above it runs on a gateway machine, with
the gateway's whole settings, because it leads the deployment for a moment and
destroys its sandboxes. The order it follows is the model
[Restore one org deployment](../../state/services/gateway/hosted-restore.md).

1. Stop every replica of the deployment and its model egress, and wait for the
   lease to run out (10 seconds by default).
2. Restore the database to the time you want **into a scratch database**, never
   over the live one.
3. Run the command with the scratch database's address:

   ```sh
   nessa deployment adopt-restore --source-url postgres://.../scratch --confirm acme
   ```

   ```text
   deployment acme was restored at epoch 9: 2 sandboxes destroyed, 5 browser sessions ended. Start the egress, then the replicas
   ```

4. Start the egress, then the replicas, each on an empty data folder. Everyone
   signs in again.

What the command does, in order: it takes the deployment's lease, checks that
the scratch database is a copy of this deployment for this build, destroys
every sandbox of the deployment and waits until each is gone, copies the
scratch records over the live ones in one transaction, writes a
`deployment.restored` row to the audit schema, and ends every browser session.
The model usage ledger and the audit records are never restored, so spend and
history after the restore point are kept.

It is refused, and nothing is changed, when a gateway of the deployment still
leads, when the id after `--confirm` is not this deployment's, or when the
scratch database is not a copy of this deployment for this build (other
versions or tables, or the live database itself).

When a sandbox cannot be destroyed the command stops and names it. Nothing was
restored, but the other sandboxes are already gone. Destroy the named one at
the provider and run the command again.

Whenever the command asked a sandbox to go, it writes a
`deployment.sandboxes_destroyed` row to the audit schema with each sandbox's
name and the outcome, also when the restore then stops.

If the database stops answering during the copy, the command asks again. If it
still cannot tell, it says it is `NOT KNOWN whether the deployment was
restored`. Do not start anything; run the command again.

If it fails after the copy it says `the deployment WAS restored` and names the
step that is still owed (the audit row or the session removal). Run it again
before you start anything: it restores from the same scratch copy once more, at
the next epoch, and finishes every step.

The list of chats is still kept in each replica's data folder. A replica that
starts on its old data folder after a restore still lists chats made after the
restore point, with their records gone, which is why step 4 asks for an empty
one.

## Run team sandboxes on the cell's EC2

A gateway whose environment sets `NESSA_SANDBOX_PROVIDER=ec2` runs each team
chat's sandbox on an EC2 instance of its cell and keeps sleeping workspaces in
the cell's bucket. The cell stack (`deploy/aws/cdk`) writes every name below
into the gateway's environment file; nothing here is typed by hand.

| Name | What it is |
| --- | --- |
| `NESSA_EC2_REGION` | The cell's region. |
| `NESSA_EC2_LAUNCH_TEMPLATE`, `NESSA_EC2_LAUNCH_TEMPLATE_VERSION` | The sandbox launch template. |
| `NESSA_EC2_SUBNETS` | The private subnets sandboxes start in, comma separated. |
| `NESSA_EC2_INSTANCE_TYPES` | The instance types the cell allows. Empty offers every type the provider knows. |
| `NESSA_SANDBOX_IMAGE` | `repository@sha256:<digest>` of the sandbox image; the AMI is the one tagged with it. |
| `NESSA_BLOB_REGION`, `NESSA_BLOB_BUCKET`, `NESSA_BLOB_PREFIX` | The bucket's region, the cell's bucket and this deployment's prefix in it, ending in `/`. |
| `NESSA_PUBLIC_ORIGIN` | The gateway's address; a sandbox's runner dials it. |

The gateway signs every AWS call with its instance role. A sandbox has no
role: it uploads and downloads its workspace through an address the gateway
signed for that one object. A snapshot counts only when the bucket holds an
object of the size the runner reported. Every fifteen minutes the leader deletes
snapshot objects that no sandbox names and that are at least thirty minutes
old, so an upload that was given up does not stay in the bucket. Each
deletion is a sandbox audit record that says why the object was removed.

After `adopt-restore`, snapshots written after the restore point are no
longer named by any sandbox and are deleted by that sweep. If you may still
want to restore to a later backup, do it before starting the gateway, or
bring the objects back from the bucket's kept versions.

A sandbox whose runner is lost cannot be snapshotted on EC2. Until the
controller can give such a sandbox up, its instance keeps running: look for
instances tagged `nessa_key` whose chat shows no runner, and terminate them by
hand.


## Run team sandboxes on Boat

Set the stack's `SandboxProvider` parameter to `boat` (or
`NESSA_SANDBOX_PROVIDER=boat` by hand) to run each team chat's sandbox on Boat
while the gateway, its database, its bucket and its keys stay in AWS. The
`NESSA_EC2_` names are left out; `NESSA_SANDBOX_IMAGE` and the `NESSA_BLOB_`
names stay. `NESSA_BOAT_MACHINE_TYPES` narrows the Boat machine types offered
(`small`, `default`, `large`, `xlarge`; empty offers all).

The organization's Boat API key is not a setting. Stop the deployment's
gateways, then on the gateway machine run:

```sh
nessa deployment set-boat-key --key-file /path/to/boat.key
```

The file holds the key and nothing else; delete it afterwards. The key is
sealed with the organization's key in the deployment's secrets store, never
printed, and a `deployment.boat_key_set` audit record names who set it and
the key's fingerprint. Running the command again replaces the key. A Boat
sandbox dials the gateway's public address and uploads its workspace to the
bucket through signed addresses, so neither needs to be reachable from inside
the cell's network only.

Build the sandbox image on Boat once per release, from a checkout of that
release, on a machine with Docker, the AWS CLI and `jq`:

```sh
BOAT_API_KEY="$(cat /path/to/boat.key)" deploy/boat/build.sh <bucket> <prefix> <region>
```

It builds the same image as the EC2 one, carries its files to a short-lived
Boat build sandbox through a signed address in the deployment's bucket, saves
that sandbox as the named snapshot `nessa-sbx-<digest>`, deletes the build
sandbox and the object, and prints the `NESSA_SANDBOX_IMAGE` value to set.

## Bring in the sandbox root

Each sandbox proves who it is with a certificate the gateway signs. The key
that signs them is a root you make yourself, away from the gateway:

```sh
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
  -keyout sandbox-root.key -out sandbox-root.pem -days 365 \
  -subj "/CN=Nessa sandbox root" \
  -addext "basicConstraints=critical,CA:TRUE,pathlen:0" \
  -addext "keyUsage=critical,keyCertSign,cRLSign"
```

Then, on a gateway machine, with the gateway's whole settings and with every
gateway of the deployment stopped:

```sh
nessa deployment import-sandbox-ca --cert sandbox-root.pem --key sandbox-root.key
```

The command stores the root sealed with the cell's key, prints the root's
SHA-256 fingerprint, and writes a `deployment.sandbox_ca_imported` row to the
audit schema with who ran it. Delete the key file afterwards, or keep it
offline. A hosted gateway with a sandbox provider does not start until a root
was imported. On an AWS cell with a sandbox image set, run the import before
the gateway's first start.

It is refused, and nothing is changed, when a gateway of the deployment still
leads, when a file is not exactly one PEM certificate or one PKCS#8 PEM key
(`BEGIN PRIVATE KEY`, which the command above writes), when the
certificate is not a self-signed certificate authority in force now, or when
the key is not the certificate's.

With `--if-absent` at the end, the command stores the root only when the
deployment has none: a root that is already stored is kept, neither file is
read and nothing is recorded. The AWS stack's gateway runs it that way before
every start, with a root it makes on the instance, so the first start brings
one in and later starts change nothing.

Running it again without `--if-absent` replaces the root. Sandboxes that are awake keep the
certificate they have, for at most a day; the next certificate each one gets is
signed by the new root.
