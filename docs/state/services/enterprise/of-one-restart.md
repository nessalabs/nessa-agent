---
id: enterprise-of-one-restart
title: "Keep an enterprise of one's people across gateway restarts"
kind: statechart
status: proposed
parent: enterprise
summary: "A gateway's embedded enterprise of one lives in the gateway's own SQL
  store and is founded only when the store holds none, so a person keeps their
  person id, and so their principal, across restarts. Its signing key is opened,
  not made, at each start, and the organization keeps the key it pinned, so its
  views still apply. At each start its sign-in source follows the deployment's
  settings."
sources:
  - docs/state/tla/services/enterprise/OfOneRestart.tla
  - docs/design/enterprise-layer/contracts.md
  - crates/nessa-server/src/composition/enterprise_link.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/OfOneRestart.tla
  config: tla/services/enterprise/OfOneRestart.cfg
  steps:
    Start: "The gateway opens its enterprise of one, or founds it when the store
      holds none; sets its sign-in source from the settings; opens or makes the
      signing key; pins it if nothing is pinned yet."
    Stop: "The gateway stops."
    Configure: "The deployment's issuer changes while the gateway is stopped."
    SignIn: "The pair signs in under the current sign-in source and gets the
      person bound to it there, or a new one."
---
# Keep an enterprise of one's people across gateway restarts

Before E3 the embedded enterprise of one was in memory and founded again at
every start, with a fresh signing key. That was harmless while nothing
outside the gateway kept its person ids. Once a person's principal is their
person id (E3), every conversation, share, issue and ledger row is keyed by
it, so the enterprise of one must keep its people.

## Start

```mermaid
stateDiagram-v2
    [*] --> Open: gateway starts
    Open --> Found: store holds no enterprise of one
    Open --> Align: store holds one
    Found --> Keys
    Align --> Keys: sign-in source set from the settings if it differs
    Keys --> Linked: signing key opened (made only the first time); pinned key kept
```

## Rules

- `PersonStable`: under one issuer the pair is always the same person.
- `ViewsApply`: a running gateway pins the key its enterprise of one signs
  with.
- `SourceFollowsSettings`: a running enterprise of one signs people in under
  the deployment's issuer.
- `StartsAgain`: a start never founds over a stored enterprise of one.

## What the model shows

- **Keep the store.** An enterprise of one founded again at a start mints new
  person ids for people who signed in before.
- **Open the key, do not make it.** A new key at each start is one the
  organization never pinned, so it applies no view again.
- **Follow the settings.** A stored enterprise of one keeps the sign-in
  source it was founded with unless the start sets it again; the change is
  an authority change only an enterprise of one accepts. People bound under
  the old issuer keep their records and come back when the settings do.
- **Found only an empty store.** Founding over a stored enterprise is
  refused as a taken id, and the gateway would start with no enterprise.

## Bounded rule model

One pair, two issuers, three starts. The registry (pinned keys) always
survives a restart; the store and the key survive only under the design.

## Negative controls and witnesses

`scripts/state-docs/probes/of-one-restart.mjs` turns off one guard at a time.

| Probe | Expected to break |
| --- | --- |
| Keep the enterprise of one in memory and found it again at each start | `PersonStable` |
| Make a new signing key at each start | `ViewsApply` |
| Keep the sign-in source the enterprise of one was founded with | `SourceFollowsSettings` |
| Found the enterprise of one again over the stored one | `StartsAgain` |
