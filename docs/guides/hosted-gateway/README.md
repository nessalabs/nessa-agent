# Hosted team gateway: operating one deployment

A hosted team gateway keeps one organization's records in a Postgres database
that all of its replicas share. The `nessa deployment` commands administer that
database from any machine that can reach it. They read two settings,
`NESSA_DEPLOYMENT_DATABASE_URL` and `NESSA_DEPLOYMENT_ID`, and need none of a
replica's other settings such as its slot or identity files. They are not for a
laptop gateway, which has no shared deployment and refuses them.

This page covers `check`, `recreate` and `adopt-restore`. Importing the sandbox
root key (`import-sandbox-ca`) is being built; the design is in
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
