---
id: cells
title: Hosted cells and routing
kind: service
status: proposed
summary: "A hosted cell runs many organizations' deployments; a stateless router sends each organization's sockets to the cell and replica that serve it."
parent: nessa
sources:
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - docs/design/logical-gateway/enterprise-contracts.md
diagramLinks:
  Routing: "cells-cell-routing"
  Tenancy: "cells-tenancy-row"
  Host: "cells-deployment-host"
---

# Hosted cells and routing

A hosted cell runs many organizations' deployments in one process, one schema and one database role per deployment. A stateless router picks a cell and a replica for each organization's hostname or native key from a placement it may hold stale; the cell admits only for a deployment its own store serves. This is proposed (ADR 1705, piece 3).

A router's placement is a cache. Only the cell's own store says whether it serves a deployment now.

## Owner map

These boxes open related pages. They are parts of the system, rather than mutually exclusive runtime states.

```mermaid
flowchart TB
    Routing["Route an org's sockets to its cell, and drain a replica"]
    Tenancy["Say which deployments a cell serves"]
    Host["Hold one runtime for each deployment a cell serves"]
```

## Browse this area

- [Route an org's sockets to its cell, and drain a replica](cell-routing.md) (proposed, ADR 1705)
- [Say which deployments a cell serves](tenancy-row.md) (proposed, ADR 1705)
- [Hold one runtime for each deployment a cell serves](deployment-host.md) (proposed, ADR 1705)

## Model coverage

Component index. This page groups independent owners; its component arrows are not a lifecycle or a model proof. Open the feature pages for exact checked scope and exclusions.
