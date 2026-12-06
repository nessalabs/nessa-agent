# Hosted team gateway: operating one deployment

A hosted team gateway keeps one organization's records in a Postgres database
that all of its replicas share. The `nessa deployment` commands administer that
database from any machine that can reach it. They read two settings,
`NESSA_DEPLOYMENT_DATABASE_URL` and `NESSA_DEPLOYMENT_ID`, and need none of a
replica's other settings such as its slot or identity files. They are not for a
laptop gateway, which has no shared deployment and refuses them.

This page covers the two commands that exist today. Restoring to a point in
time (`adopt-restore`) and importing the sandbox root key
(`import-sandbox-ca`) are being built; the design is in
[the enterprise contracts](../../design/logical-gateway/enterprise-contracts.md)
(§2.8, §11.1, §13.1) and the model is
[Restore one org deployment](../../state/services/gateway/hosted-restore.md).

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
