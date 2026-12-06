---
id: gateway-github-app-registration
title: "An organization's GitHub App is the one its admin created and confirmed"
kind: statechart
status: proposed
parent: gateway
summary: "An admin registers the organization's own GitHub App through GitHub's
  manifest flow. The attempt lives in the leader's memory and is bound to the
  browser session that started it; GitHub's redirect is taken once, the code is
  converted, and the App (slug and owner) is held until the admin confirms it on
  a page of the same session. The registration is written once."
sources:
  - crates/nessa-gateway/src/github/application/app_registration.rs
  - crates/nessa-gateway/src/github/entrypoint/app_registration.rs
  - crates/nessa-server/src/composition/stores/secrets.rs
  - docs/design/logical-gateway/enterprise-contracts.md
sourceRevision: "58b718f5914bf5764451af846f89842187c8c1b8"
diagramLinks: {}
model:
  spec: tla/services/gateway/GithubAppRegistration.tla
  config: tla/services/gateway/GithubAppRegistration.cfg
  steps:
    Start: "An admin asks githubApp.register; the leader opens an attempt with a
      fresh nonce, bound to the browser that opens its start page."
    Leak: "The nonce becomes known outside the admin's browser (history, a shared
      screen)."
    Callback: "GitHub's redirect, or a forged one, arrives with a nonce and a code.
      From another session it ends the attempt; from the starting session the
      code is converted and the App is held."
    Confirm: "The admin confirms the App shown on the confirm page; it is stored if
      no App is registered yet."
    Cancel: "The admin cancels; the held App is dropped."
modelCheck:
  sourceRevision: "58b718f5914bf5764451af846f89842187c8c1b8"
  checker: tlc-1.7.4
  date: 2026-12-06T13:31:16.759Z
  config: tla/services/gateway/GithubAppRegistration.cfg
  modelDigest: 9545a8b5426a16e282106dcd843e390a7c53c8aaaa825e59b806adb1575cdb9b
  states: 92
  held:
    - TypeOK
    - OwnAppOnly
    - RegisteredOnce
    - Witness
  broke: []
  unchecked: []
---
# An organization's GitHub App is the one its admin created and confirmed

A team chat reaches GitHub through the organization's own GitHub App: each
GitHub App connector is one installation of it, and git in a sandbox uses
the installation's tokens. The App is registered once per organization
through GitHub's manifest flow, and its private key is kept in the
deployment's secrets store (org scope `github-app`).

```mermaid
stateDiagram-v2
    [*] --> Open: Start
    Open --> Ended: Callback (another session)
    Open --> Pending: Callback (starting session, code converted)
    Pending --> Ended: Confirm (stored once)
    Pending --> Ended: Cancel
```

## Rules

- `OwnAppOnly`: the stored App is one the admin's browser created from the
  start page's manifest and the admin confirmed. A code is a key to some
  App: whoever made the App can make new keys for it and reach every
  repository it is installed on. So a code that reaches the leader with a
  known nonce, in the admin's own browser, is not enough; the confirm page
  names the App and its owner, and the admin confirms only an App their own
  account or organization owns.
- `RegisteredOnce`: the organization's App is written once. A second
  registration, from another attempt that also reaches its confirm, is
  answered as already registered and replaces nothing.

## Scenario

Two attempts, an admin's browser session and an adversary's, codes for the
admin's own App and for an App the adversary made, and nonces that can leak
at any time.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Callback`: a leaked nonce with the adversary's code, then its confirm, from the adversary's browser | `SessionBound` | Take the callback and the confirm page from any browser session | `OwnAppOnly` |
| `Callback`: a leaked nonce with the adversary's code, navigated in the admin's own browser | `ConfirmStep` | Store the converted App without the admin confirming it | `OwnAppOnly` |
| `Confirm`: a second attempt is confirmed after the first | `CreateOnce` | Let a later registration replace the stored one | `RegisteredOnce` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/github-app-registration.mjs` edits
the spec in memory.

| Probe | Expected to break |
| --- | --- |
| Take the callback and the confirm page from any browser session | `OwnAppOnly` |
| Store the converted App without the admin confirming it | `OwnAppOnly` |
| Let a later registration replace the stored one | `RegisteredOnce` |
| Witness: an App is registered | `Witness` |
| Witness: a forged callback from another session ends the attempt | `Witness` |
| Witness: a second confirmed attempt replaces nothing | `Witness` |
