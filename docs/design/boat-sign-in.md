# Sign in with Boat

A person connects Boat to Nessa by signing in to Boat in their browser, from
Settings › Connections › Accounts › Boat, from a Boat page in Devices, or
from a message refused because Boat is not connected. There is no token to
paste: Sign in with Boat is the one way in the window. The gateway keeps the
sign-in in its encrypted vault and renews it itself.

It uses Boat's OAuth apps (<https://docs.boat.dev/oauth-apps>): an
authorization-code grant with PKCE (S256), for an app registered without a
secret (`boat app create --no-secret`), as Boat asks of desktop apps, with a
loopback redirect URI. Boat matches redirect URIs exactly except the port of
an `http://localhost` one, so the app is registered with
`http://localhost/boat/callback` and each sign-in names its own port.

## Who owns what

| Fact | Owner | Kept in |
| --- | --- | --- |
| Which Boat app, and where Boat is | `workspaces/infrastructure/boat_oauth.rs` (`BoatApp`) | `protocol/defaults/boat-app.json`, or the file `NESSA_BOAT_APP` names (the stress check's fake Boat). Released with Nessa's app, `boatapp_EykQMCwgQazcrGDdL3zh0YNC`; an empty `clientId` would mean a build offers no sign-in (`signInAvailable: false`) |
| The one sign-in in progress: its state, verifier and listener | `BoatSignIn` (`workspaces/application/boat_sign_in.rs`) | memory only; a gateway restart ends it |
| Where the browser comes back to | `LoopbackCallbacks` (`boat_callback.rs`) | a listener on 127.0.0.1 (and ::1 when present), one port per sign-in, answering only `GET /boat/callback` |
| The access token, the refresh token, when the access token ends, and whose account | `RenewedBoatSettings` over `VaultSettings` | the `boat.connection` vault entry, with a `grant` beside the token |
| Spending a refresh token | `RenewedBoatSettings`, alone | every reader of Boat's connection reads through it |
| What the person sees | `src/desktop/settings/ui/boat-row.tsx` | nothing: it reads `boat.getStatus` |

## The flow

```mermaid
sequenceDiagram
    participant P as Person
    participant W as Window (boat-row)
    participant G as Gateway (BoatSignIn)
    participant L as Loopback callback
    participant B as Boat
    P->>W: Sign in with Boat
    W->>G: boat.signIn
    G->>L: listen on 127.0.0.1:port
    G-->>W: signIn {waiting, url}
    W->>B: open authorize URL in the browser (client_id, redirect_uri, scope, state, S256 challenge)
    loop every 2 s and on focus, while waiting
        W->>G: boat.getStatus
    end
    P->>B: approves Nessa
    B->>L: 302 to http://localhost:port/boat/callback?code&state&iss
    L->>G: the visit (state checked, iss checked)
    G->>B: POST token (authorization_code, code_verifier)
    B-->>G: access (1 h), refresh
    G->>B: GET /api/v1/me
    G->>G: Workspaces::save_signed_in: validate like boat.connect, then the vault
    G-->>L: page "Nessa is connected to Boat"
    W->>G: boat.getStatus
    G-->>W: connected {via: signIn, login}
```

Validation is `BoatProvider::validate`, which runs workspace-sdk's
`Account::prepare`. A new account has no `nessa` environment: `prepare`
makes it and sets it to the one posture Nessa admits (agent credentials
only, nothing else injected, open access). An account that already has
`nessa` keeps it as it is: in that posture it is used, in any other the
sign-in fails `boat_environment_blocks_credentials` and the row says to
allow connected agents there. Boat's `network: null` (its default network)
is admitted; any other network is not.

Both pages the loopback answers end with **Open Nessa**, a `nessa://open`
link. The macOS app registers the `nessa` scheme (`src-tauri/Info.plist`)
and brings its window forward on any `nessa://` link; the link carries
nothing to act on.

A visit with another sign-in's `state` is answered with the failure page and
the sign-in keeps waiting: it is a stale tab or someone else's page. A
redirect naming another issuer, Cancel on Boat (`access_denied`), a refused
code, ten minutes without an answer, or a connection that fails validation
each end the sign-in as `signIn {failed, cause}`; a grant that could not be
saved is revoked in Boat. The ten minutes bound only the wait for the
browser: once this sign-in's visit arrives, the exchange and the save run to
their end, so a grant is always either saved or revoked.

## Renewal

Boat's access token lasts an hour; each refresh returns a new refresh token,
ends the old access token at once, and disconnects the app if an old refresh
token is used again. So:

```mermaid
sequenceDiagram
    participant R as Any reader (VMs, Cloud Boxes, status)
    participant S as RenewedBoatSettings
    participant V as Vault
    participant B as Boat
    R->>S: read
    S->>S: lock (readers wait for a renewal in progress)
    S->>V: read
    alt access token has more than 5 minutes left
        S-->>R: the saved connection
    else due
        S->>B: refresh_token (one retry within the minute Boat replays answers)
        B-->>S: new access + refresh
        S->>V: save the new grant
        S-->>R: the renewed connection
    end
```

- A renewal the vault refuses is kept in memory with the refresh token it
  replaced, handed out, and saved on the next read; the spent refresh token is
  never sent again.
- `invalid_grant` on refresh means the sign-in was revoked or disconnected in
  Boat: the connection is removed and Settings offers Sign in with Boat again.
- Boat unreachable while the access token still works keeps using it; once it
  has ended, the read fails as Boat unreachable.
- Disconnect clears the vault entry, then revokes the refresh token in Boat.

## Scopes

`account.read environment.read environment.write snapshot.read sandbox.read
sandbox.create sandbox.resume sandbox.stop sandbox.delete-own exec ssh`:
reading the account, keeping the `nessa` environment in the posture Nessa
admits (created with it if absent), making, waking, stopping and rolling back
its own VMs, and reaching them. `sandbox.delete-own` is enough because Nessa
only ever removes a VM its own creation just made.

## What changed for a pasted token

The window no longer offers one. `boat.connect` is still a gateway method, for
scripts against a real account (`scripts/workspaces/boat-e2e.mjs`), and a
connection saved from a token before keeps working: it has no grant, so it is
never renewed. Signing in replaces it.

## Limits

- The browser must run on the machine the gateway runs on: the redirect goes
  to `localhost`. That is the desktop app's own gateway. A gateway on another
  machine cannot be signed in from a browser elsewhere.
- One sign-in at a time per gateway; starting another ends the first. Cancel
  or a new sign-in stops one only before it starts saving; a save that has
  started always finishes and is reported.

## Checks

- `crates/nessa-gateway-machines/tests/workspaces/boat_sign_in.rs`: the PKCE
  exchange, stale tabs, cancel, issuer, expiry, a locked vault, one renewal
  for many readers, an unsaved renewal, refused and unreachable renewals, and
  revoke on disconnect.
- `boat_oauth.rs` and `boat_callback.rs` unit tests: Boat's documented
  shapes, and a real loopback visit.
- Stress step `boatSignIn` (knob `boatSignIns`), against
  `verification/desktop/scripts/lib/fake-boat.mjs`: a Cancel on Boat, a
  sign-in through a real popup and the real loopback callback, renewals on
  later reads, no token in the page or log, and Disconnect revoking it.
