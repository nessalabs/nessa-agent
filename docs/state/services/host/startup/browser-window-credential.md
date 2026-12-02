---
id: host-startup-browser-window-credential
title: A browser signed in with a login link is the person's window
kind: statechart
status: proposed
summary: Only the local operator's own sessions may mint a login code. A claim
  adds one credential to the panel principal on its own issue path, which never
  rotates the panel's credential, so the browser sees the desktop window's chats
  and may do what it may do. Provisioning the panel again ends every browser.
parent: host-startup
sources:
  - crates/nessa-auth/src/adapters/cedar/policies.cedar
  - crates/nessa-auth/src/adapters/local/registry.rs
  - crates/nessa-auth/src/application/ports.rs
  - crates/nessa-gateway/src/browser_session/application/login_codes.rs
  - crates/nessa-gateway/src/product/socket.rs
diagramLinks:
  Minted: host-startup-browser-login-claim
diagramDetails:
  - diagram: 0
    node: Minted
    section: Who may mint a code
  - diagram: 0
    node: Window
    section: What a claim issues
  - diagram: 0
    edge:
      from: Window
      to: Ended
      label: The panel is provisioned again
    section: Provisioning the panel ends every window
model:
  spec: tla/services/host/startup/BrowserWindowCredential.tla
  config: tla/services/host/startup/BrowserWindowCredential.cfg
  steps:
    Init: The panel holds its provisioned credential; no code waits and no window
      exists.
    Mint: A signed-in session asks for a login code; the policy answers from how
      that session's credential was issued.
    Claim: A browser claims the waiting code; one window credential is issued to the
      panel principal on the window path.
    Provision: The panel's token file was missing, so the local operator provisions
      the panel again, which rotates every credential the panel principal holds.
    Revoke: One window credential is revoked by its id.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T23:52:31.134Z
  config: tla/services/host/startup/BrowserWindowCredential.cfg
  modelDigest: a375cb49ae15f2d1b3d58f18c864eea44d87cfa2c060ba7b3b4b63af86ea664a
  states: 80
  held:
    - TypeOK
    - OnlyLocalOperatorMints
    - WindowNeverRotatesPanel
    - WindowIsPanel
    - RotationEndsWindows
  broke: []
  unchecked: []
---
# A browser signed in with a login link is the person's window

[Browser login](browser-login-claim.md) signs a browser in with a one-time code. This page decides who that browser is. The person opening the web app on a Linux box through a port forward wants the same Nessa as on the desktop: the same chats, Settings, terminals. So the browser acts as the desktop window's own principal, `surface:nessa-panel`, with the panel's grants. Those grants include `credential.manage`, which is administration, so who may hand one out is the question this page answers.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Minted: A local operator session asks / browser.loginCode
    [*] --> Refused: A product admin, a member or a window asks / forbidden
    Minted --> Window: Claim / add a credential to surface:nessa-panel
    Window --> Ended: credential.revoke by its id
    Window --> Ended: The panel is provisioned again
    Refused --> [*]
    Ended --> [*]
~~~

## Who may mint a code

A session may mint a code when it holds `credential.manage` and its credential came from one of the local operator's own paths: the owner's bootstrap, the owner's recovery, or the panel's provisioning. Those are credentials only someone at the machine's account can get, from the owner token on disk or the desktop app's own provisioning. An administrator issued over the product protocol (`admin_issue`) may not, and neither may a window: its credential came from the window path, so a browser cannot hand out more browsers. The Cedar policy `window.mint` decides this from the session's issuance, and `browser.loginCode` asks it before it mints (Gate 18). The `nessa service` command that phase B runs over SSH signs in with the owner token, so it may.

## What a claim issues

The claim issues one credential on a new issue path, `window`. It is issued to principal `surface:nessa-panel` with the panel's membership and the panel's grants, which one constant owns. Unlike provisioning, the window path only adds: the panel's own credential and every other window stay live. Cedar accepts the `window` path for an admin only when the recipient is `surface:nessa-panel`, and a session whose credential came from it enters as `window_issue`. The gateway asks a `WindowCredentials` port for the credential; the server backs it with the local credential store. Each browser holds its own credential, so the person can revoke one browser without the others.

## Provisioning the panel ends every window

When the desktop app finds its token file missing, it provisions the panel again, and provisioning rotates every credential the panel principal holds. Window credentials are the panel principal's, so they end too, and each browser asks for a new link. This is the stated cost of the browser being the panel; the model checks it rather than leaving it to chance.

## Failures

| What happens | Outcome |
| --- | --- |
| A product-issued admin, a member or a window asks for a code | Refused by `window.mint`; no code is minted |
| A claim | One new credential on `surface:nessa-panel`; the panel's own credential is untouched |
| A window credential is revoked | That browser's next use ends its session; the others keep working |
| The panel is provisioned again | Every window credential ends with the panel's old one |

## What the model checks

[BrowserWindowCredential.tla](../../../tla/services/host/startup/BrowserWindowCredential.tla) lets five kinds of session ask for a code (the owner, the panel, a window, a product-issued admin and a member), claims each code, provisions the panel again, and revokes windows, in any order up to two windows.

| Rule | What it means |
| --- | --- |
| `OnlyLocalOperatorMints` | Every window's code was minted by a session from a local operator path. |
| `WindowNeverRotatesPanel` | A claim never ends the panel's own credential. |
| `WindowIsPanel` | Every window acts as the panel principal, so it sees the panel's chats. |
| `RotationEndsWindows` | No window issued before the panel's last provisioning is still live. |

Five negative controls in `scripts/state-docs/probes/ssh-web.mjs` each remove one guard, and each breaks its rule:

- letting a product-issued admin mint (`OnlyLocalOperatorMints`);
- letting a window mint (`OnlyLocalOperatorMints`);
- making the window path rotate (`WindowNeverRotatesPanel`);
- issuing the window to its own `browser:` principal (`WindowIsPanel`);
- provisioning without ending the panel's other credentials (`RotationEndsWindows`).

The code's single use, its expiry and the Origin rules are [browser login](browser-login-claim.md)'s and are left out.
