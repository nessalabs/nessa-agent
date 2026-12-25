---
id: desktop-outside-app-keys
title: Make and revoke a key for a program outside Nessa
kind: statechart
status: implemented
parent: desktop-workspace
summary: Settings › Advanced › Outside apps makes a gateway key for a program that
  runs outside Nessa, shows its secret once, and revokes it. The program links
  with that key through @nessa/client and stops for good once it is revoked.
sources:
  - docs/state/tla/services/desktop/workspace/OutsideAppKeys.tla
  - src/desktop/installed-apps/model/outside-keys.ts
  - src/desktop/installed-apps/model/outside-keys.test.ts
  - src/desktop/installed-apps/adapters/outside-keys-gateway.ts
  - src/desktop/installed-apps/ui/outside-apps.tsx
  - src/desktop/adapters/linked-device.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/OutsideAppKeys.tla
  config: tla/services/desktop/workspace/OutsideAppKeys.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T12:36:14.272Z
  config: tla/services/desktop/workspace/OutsideAppKeys.cfg
  modelDigest: 0dadc230bc1faf1449350807205ecb72ed4c44b4b2cabeb9605aad1fcc4c60f3
  states: 416
  held:
    - TypeOK
    - SecretLeavesOnce
    - SecretShownOnce
    - ShowingIsThisRequest
  broke: []
  unchecked: []
---
# Make and revoke a key for a program outside Nessa

A program the person runs outside Nessa (a dashboard, a script, a menu bar
tool) can sign in to their gateway with a key they make in Settings › Advanced ›
Outside apps. The key is a gateway credential for its own `integration`
principal, so the program sees only what its key allows and only its own
chats, never the person's.

## Who owns what

| Fact | Owner | Everyone else |
| --- | --- | --- |
| Each key: made, live, revoked | the gateway (`credentials.issue`, `credentials.list`, `credentials.revoke`) | Settings lists it from `credentials.list` |
| What a key may do | its grants, fixed when it is made: `machines.read` and `agents.read` (check Nessa is running), or every permission of a person's own reading and work (start and read its own chats) | Cedar checks them on every call |
| Which credentials are outside keys | the principal id, `outside-app:<request id>:<name>` | Linked devices skips them whatever their grants |
| Whether a key has to be made again | the gateway: `outdated` in `credentials.list`, for a key with no permission it knows | Settings says it no longer works; a key that still holds some known permissions reads as made elsewhere or by an older Nessa |
| The secret | the first answer to the issue request, only | Settings shows it once; Done forgets it |
| The dialog | Settings' reducer (`keyDialog`), stamped with a version | an answer for an older version is dropped |
| The program's link | the program (`link`), stamped with a version | a handle for an older connect is closed unread |

## Statechart

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Naming: Make a key…
    Naming --> Issuing: Make (request id kept for a retry)
    Issuing --> Showing: answer for this version and request
    Issuing --> Naming: refused (Make retries the same request)
    Naming --> Closed: Cancel
    Issuing --> Closed: Cancel (a late answer is dropped, the key is listed)
    Showing --> Closed: Done (the secret is forgotten)
```


- **Make** sends `credentials.issue` with a fresh request id. A refusal or an
  unanswered request keeps that id, so Make again retries the same issue and
  never makes a second key. Every field of the issue comes from the request
  id, the name and the scope, so a retry is the same request to the gateway;
  changing the name or scope starts a new one.
- **The secret** is in the first answer only. A retry the gateway already
  answered says the key was made and its secret already shown, with Revoke
  as the way out.
- **Revoke** sends `credentials.revoke`. The gateway ends the key's sessions,
  and the program's next request is refused with `credential_revoked`. The
  program side is [Link a program outside Nessa with a key](../../client/outside-app-link.md).

## Model

`OutsideAppKeys.tla` checks that a secret leaves the gateway and is shown at
most once, and that the dialog shows only the answer to its own request.
Each rule has a negative control in
`scripts/state-docs/probes/outside-app-keys.mjs`. `outside-keys.test.ts`
walks every state the dialog's reducer reaches in eight events.
