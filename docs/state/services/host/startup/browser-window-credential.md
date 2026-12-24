---
id: host-startup-browser-window-credential
title: A browser signed in with a login link is the person's window
kind: statechart
status: implemented
summary: A claim adds one credential to the principal the desktop window lists
  chats as, with its grants, on an issue path that never rotates. A window is
  the operator. A code is claimed only while its minter is live, and
  provisioning the panel or recovering the owner ends every window.
parent: host-startup
sourceRevision: "457cb7b042da49ba95073d7a63d2f7905d8c35db"
sources:
  - crates/nessa-auth/src/adapters/local/registry/windows.rs
  - crates/nessa-auth/src/application/credential_admin.rs
  - crates/nessa-browser-sessions/src/domain/value_objects/login_code.rs
  - crates/nessa-auth/src/adapters/cedar/policies.cedar
  - crates/nessa-auth/src/adapters/local/registry.rs
  - crates/nessa-auth/src/application/ports.rs
  - crates/nessa-browser-sessions/src/application/login_codes.rs
  - crates/nessa-gateway/src/product/socket.rs
  - crates/nessa-gateway-people/src/credentials/issuing.rs
  - crates/nessa-gateway-people/src/credentials/login_code.rs
  - crates/nessa-gateway/src/product/socket/sign_in.rs
  - crates/nessa-gateway/src/product/socket/standing.rs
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
      label: The operator provisions the panel or recovers the owner
    section: The operator's offline paths end every window
model:
  spec: tla/services/host/startup/BrowserWindowCredential.tla
  config: tla/services/host/startup/BrowserWindowCredential.cfg
  steps:
    Init: The owner holds its credential; the panel surface is or is not
      provisioned; no code waits and no window exists.
    Mint: A live session holding organization.manage (the owner, the panel or a
      window) asks for a login code.
    Claim: A browser claims the waiting code while its minter is live; one window
      credential is issued to the catalogue owner on the window path.
    Refuse: The waiting code's minter has ended, so its claim is refused and the
      code is spent.
    Provision: The local operator provisions the panel, for the first time or
      because its token file was missing, which ends every window.
    Recover: The local operator replaces the owner credential from the owner token,
      which ends every window.
    Revoke: One window credential is revoked by its id.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-03T00:00:28.829Z
  config: tla/services/host/startup/BrowserWindowCredential.cfg
  modelDigest: 8a0a2dcaca24a0745058e323f1063c63545cee4824ff6c8f4da7f2ba3a8f599d
  states: 335
  held:
    - TypeOK
    - ClaimNeedsLiveMinter
    - WindowNeverEndsOperator
    - SameChatsAsDesktop
    - OfflineIssueEndsWindows
  broke: []
  unchecked: []
---
# A browser signed in with a login link is the person's window

[Browser login](browser-login-claim.md) signs a browser in with a one-time code. This page decides who that browser is. The person opening the web app on a Linux box through a port forward wants the same Nessa as on the desktop: the same chats, Settings, terminals. So the browser acts as the principal the desktop window lists chats as, the catalogue owner: the panel surface, `surface:nessa-panel`, when one is provisioned, and the owner on a host that has no desktop app. It holds that principal's grants.

Those grants open terminals as the operator's OS user, and a terminal can read the owner token. So a window is the operator, and nothing here pretends to limit what a window may do once it exists. What is kept exact is when a window credential exists.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Minted: A live session holding organization.manage asks / credentials.createLoginCode
    Minted --> Window: Claim while the minter is live / add a credential to the catalogue owner
    Minted --> Ended: Claim after the minter ended / refused, code spent
    Window --> Ended: credentials.revoke by its id
    Window --> Ended: The operator provisions the panel or recovers the owner
    Ended --> [*]
~~~

## Who may mint a code

`credentials.createLoginCode` needs `organization.manage`, and the grant policy decides who may hold it: the owner (bootstrap or recovery), a surface provisioned with it (the panel), and a window. An administrator issued over the product protocol cannot hold it (`hold.administration`), so it cannot mint. A window may mint: it is the operator already, so refusing it would only look like a limit. A waiting code remembers its minter's credential, and the claim checks that credential is still live; a minter the registry no longer has counts as ended. A check holds only for the moment it was made: a code minted by a credential revoked a minute later must not sign anyone in.

## What a claim issues

The claim issues one credential on a new issue path, `window`, to the catalogue owner with its membership and grants, as the store reads them at the claim. The store, not the caller, chooses the principal, and a claim refuses when the catalogue owner has no membership to copy. The path only adds: the panel's or the owner's own credential and every other window stay live. Cedar accepts the `window` path for an admin, and a session whose credential came from it enters as `window_issue`. A stored `window_issue` credential whose principal is not the catalogue owner is refused when the registry is read. The gateway asks the `WindowCredentials` port for the credential, with the credential id as the request id and the window's lifetime; the server backs it with the local credential store (`registry/windows.rs`). The store reads the claim's principal and grants first, then reads its clock again under its write lock and runs every check here against that time, in the commit that issues the credential: the minter is still live, the catalogue owner is the same, and its newest live credential that is not a window still carries the same grants. A minter that expires, or a grant source revoked, while the claim waits for the lock issues nothing, and the window's issue and expiry times are the commit's. A browser window credential lives 30 days, and each browser holds its own, so the person can revoke one browser without the others. `nessa service credential` (during `nessa host add`) uses the same `WindowCredentials` port via `credentials.issueForWindow` with no expiry and credential id `host-client:<client>:<uuid>`, so the desktop app and `nessa host open` share the same catalogue-owner principal and chats while sharing the same 32-window limit and offline revocation rules. A claim or host-client mint refuses when 32 windows are live, or when the registry has fewer than 16 free credential or receipt slots, so windows never take the room the operator's recovery and provisioning need. The registry's journal is append-only, so ended windows are not removed.

## The operator's offline paths end every window

Provisioning the panel and recovering the owner are the operator's ways to take the machine back. Both end every window credential in the same commit, chosen by its issuance cause (`window_issue`), not by its principal: on a host with no panel the windows are the owner's, and the owner's own credentials are not windows. Provisioning rotates every credential the panel holds anyway, and the first provisioning on a host changes the catalogue owner from the owner to the panel, so windows issued before it would list other chats. Recovery is what the operator does when the owner token leaked, and a leaked token could have minted windows. After either, each browser asks for a new link.

## Known limits

A window can revoke the panel's or the owner's own credential, as the operator can. The desktop window then asks to sign in again; it re-provisions only when its token file is missing. Ended windows stay in the registry, so after many hundreds of sign-ins a claim is refused until the registry has room; compacting the journal is a later change. 

## Failures

| What happens | Outcome |
| --- | --- |
| A product-issued administrator or a member asks for a code | Refused: it does not hold `organization.manage` |
| A code is claimed after its minter was revoked or rotated | 401; the code is spent and no credential is issued |
| A claim | One new credential on the catalogue owner; no other credential changes |
| A claim while 32 windows are live, or with the registry nearly full | Refused; the person revokes a browser first |
| A window credential is revoked | That browser's next use ends its session; the others keep working |
| The operator provisions the panel or recovers the owner | Every window credential ends |
| A window revokes the panel's own credential | The desktop window asks to sign in again (known limit) |

## What the model checks

[BrowserWindowCredential.tla](../../../tla/services/host/startup/BrowserWindowCredential.tla) starts on a host with or without a panel, lets the owner, the panel and windows mint codes, claims or refuses them, provisions the panel, recovers the owner and revokes windows, in any order up to two windows and two offline issues.

| Rule | What it means |
| --- | --- |
| `ClaimNeedsLiveMinter` | Every window came from a code whose minter was live when it was claimed. |
| `WindowNeverEndsOperator` | A claim never ends the owner's or the panel's own credential. |
| `SameChatsAsDesktop` | A live window acts as the principal the desktop window lists chats as. |
| `OfflineIssueEndsWindows` | No window issued before the last provisioning or recovery is still live. |

Four negative controls in `scripts/state-docs/probes/ssh-web.mjs` each remove one guard, and each breaks its rule:

- claiming without checking the minter is live;
- issuing on a path that rotates the principal the window joins;
- always issuing to the panel, also on a host with no panel;
- leaving windows live through provisioning and recovery.

The code's single use, its expiry and the Origin rules are [browser login](browser-login-claim.md)'s and are left out.
