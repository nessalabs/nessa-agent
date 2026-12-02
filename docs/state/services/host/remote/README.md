---
id: host-remote
title: Install and update a gateway on an SSH host
kind: feature
status: proposed
summary: The person's laptop installs and updates a full gateway on a Linux host
  it reaches with ssh. A box-side command owns the install on the host; a client
  run drives it over ssh and registers the gateway with the app.
parent: host
sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
sources:
  - docs/guides/headless-gateway/README.md
  - docs/guides/headless-gateway/nessa-gateway-bootstrap
  - docs/guides/headless-gateway/nessa-server.service
diagramLinks:
  Service: host-remote-host-install
  Client: host-remote-remote-operation
---

# Install and update a gateway on an SSH host

Nothing here is built yet. These pages model the design before any code is
written, so the orderings are settled first.

A remote Linux host runs a full `nessa server` with its own agents, vault and
stores. The person adds it from their laptop with `nessa host add <ssh-name>`
and updates it with `nessa host update`. Both use the person's own `ssh`, keys
and `~/.ssh/config`. Nothing new runs on the laptop, and the host opens no
public port.

Two owners split the work. On the host, `nessa service` owns the install: the
versions directory, the `current` symlink, `state.json`, the lock and the
service. On the laptop, one `nessa host add` or `update` run calls it over ssh,
checks health itself, and registers the gateway with the app. The client never
edits the host's files; it only asks `nessa service`.

```mermaid
flowchart LR
    Client["nessa host add or update (laptop)"]
    Service["nessa service (on the host)"]
    Gateway["nessa server under systemd --user"]
    Registry["GatewayRegistry (app)"]
    Client -->|ssh calls| Service
    Service -->|swap and restart| Gateway
    Client -->|health and hello over ssh| Gateway
    Client -->|register| Registry
```

| Page | What it follows |
| --- | --- |
| [Install a version on the host](host-install.md) | One host's install state across `nessa service` calls, crashes and concurrent calls |
| [One add or update run](remote-operation.md) | One client run over ssh, with drops, re-runs, a reinstalled host and another client |

Later pages own reaching the host (the desktop's SSH forward) and the
browser's one-time login.
