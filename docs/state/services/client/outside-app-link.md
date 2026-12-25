---
id: client-outside-app-link
title: Link a program outside Nessa with a key
kind: statechart
status: implemented
parent: client
summary: A program outside Nessa links to the gateway with a key made in
  Settings, through @nessa/client. It drops a connect a newer one replaced, and
  stops for good once the key is revoked.
sources:
  - docs/state/tla/services/client/OutsideAppLink.tla
  - packages/nessa-client/examples/outside-dashboard/link.ts
  - packages/nessa-client/examples/outside-dashboard/dashboard.ts
  - packages/nessa-client/examples/outside-dashboard/dashboard.test.ts
  - packages/nessa-client/examples/outside-dashboard/main.ts
diagramLinks: {}
model:
  spec: tla/services/client/OutsideAppLink.tla
  config: tla/services/client/OutsideAppLink.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T12:37:25.711Z
  config: tla/services/client/OutsideAppLink.cfg
  modelDigest: f950de23be2bd7806f93a014feb7d31a775abf34be4177c349cf73c23993ec16
  states: 21
  held:
    - TypeOK
    - RevokedHasNoSession
    - NoStaleRead
    - ConnectedIsCurrent
    - StoppedStays
  broke: []
  unchecked: []
---
# Link a program outside Nessa with a key

`packages/nessa-client/examples/outside-dashboard` is a small program that
works on its own and, given a key from Settings › Advanced › Outside apps
(`NESSA_KEY`), also shows what Nessa says. It uses the same `@nessa/client`
as everything else.

## Who owns what

| Fact | Owner | Everyone else |
| --- | --- | --- |
| The key: active or revoked | the gateway | the program hears `credential_revoked` |
| What the key may do | its grants, fixed in Settings | the gateway refuses the rest; the program shows what it got |
| The link | the program's reducer (`link`), stamped with a version | a handle for an older connect is closed unread |
| Whether to open a connection | the reducer: only the connect that leaves Standalone says `open` | a connect while one is under way opens nothing, so each version is one attempt |
| The client | the link that opened it, only | it is closed when the link turns off or stops |

## Statechart

```mermaid
stateDiagram-v2
    [*] --> Standalone
    Standalone --> Connecting: a key is given
    Connecting --> Connected: handle for this version
    Connecting --> Standalone: turned off (a late handle is closed)
    Connected --> Standalone: turned off
    Connecting --> Stopped: the key was revoked
    Connected --> Stopped: credential_revoked
    Stopped --> Stopped: never connects again
```

- **Standalone**: the program shows its own count, and nothing from Nessa.
- **Connected**: each summary reads `gateway.getHealth`, and the chat list when
  the key allows it. A read that lands after the link changed is not shown.
- **Stopped**: the socket closed with `credential_revoked`, or a read or a
  connect was refused for it. The client is closed and the program never
  connects again with that key.

## Model

`OutsideAppLink.tla` checks that a revoked key holds no session, that the
program reads only through its current session, that it is connected only
on its current handle, and that a stopped program stays stopped. Each rule
has a negative control in `scripts/state-docs/probes/outside-app-keys.mjs`.
`dashboard.test.ts` walks every state the link's reducer reaches in eight
events.
