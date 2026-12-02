---
id: host-startup-browser-login-claim
title: Sign in a browser with a one-time login link
kind: statechart
status: proposed
summary: The gateway mints a two-minute, single-use login code with no
  credential. The web app posts it to /browser/claim, which checks the request's
  Origin and Host, consumes the code once, mints the browser credential and sets
  a session.
parent: host-startup
sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
sources:
  - crates/nessa-gateway/src/browser_session/entrypoint/http.rs
  - crates/nessa-gateway/src/browser_session/application/session.rs
  - crates/nessa-gateway/src/browser_session/domain/value_objects/session_state.rs
  - crates/nessa-gateway/src/core/trusted_origin.rs
  - crates/nessa-gateway/src/server/entrypoint/http.rs
  - crates/nessa-gateway/src/server/entrypoint/origin.rs
diagramLinks:
  Active: host-startup-sign-in-restore-renew-and-sign-out-in-the-browser
diagramDetails:
  - diagram: 0
    node: Minted
    section: Minting the code
  - diagram: 0
    node: Claiming
    section: One claim takes the code
  - diagram: 0
    edge:
      from: Minted
      to: Minted
      label: Claim from another page / 403, code untouched
    section: Origin and Host rules by route
  - diagram: 0
    node: Active
    section: Sessions and cookies
model:
  spec: tla/services/host/startup/BrowserLoginClaim.tla
  config: tla/services/host/startup/BrowserLoginClaim.cfg
  steps:
    Init: Gateway A minted the code, unused; no browser credential exists yet.
    Send: A page posts the code; its Origin and Host are checked as it arrives.
    Consume: An admitted request takes the code if it is unused and unexpired, by
      the clock read in the same store step, at gateway A.
    Mint: The claim that took the code mints the browser credential.
    Insert: The session is inserted in A's store, or abandoned when the reply cannot
      be sent.
    Use: A page sends a request with the cookie to a mutating route or an upgrade.
    LoadPage: The browser loads the web app with a GET that carries no Origin.
    PortReused: Another gateway's forward gets the port the browser's origin names.
    Revoke: The browser credential is revoked.
    Tick: Time passes.
modelCheck:
  sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
  checker: tlc-1.7.4
  date: 2026-12-02T20:13:34.582Z
  config: tla/services/host/startup/BrowserLoginClaim.cfg
  modelDigest: c2b014d76d01d6f603e0b71b5bd621927f7718077f90a022f5930fd28ab97027
  states: 371
  held:
    - TypeOK
    - OneSessionPerCode
    - ExpiredYieldsNothing
    - UnclaimedLeavesNoCredential
    - RevokedNeverServes
    - SessionStaysWithGateway
    - RefusedOriginKeepsCode
    - OriginExactEverywhere
    - PageLoads
  broke: []
  unchecked: []
---
# Sign in a browser with a one-time login link

`nessa host open <ssh-name>` makes sure an SSH forward to the gateway is up (the app's, when the app has one) and opens the web app with a one-time login link: `http://127.0.0.1:<pW>/#login=<code>`. It asks the gateway over SSH, through the internal `nessa service` command, for a login code. The code lives two minutes, works once, and carries no credential. The link reaches the browser through a temporary 0600 html file that redirects, so the code is never in a command line. The page posts the code to `POST /browser/claim`, which consumes it, mints a browser credential, and sets a cookie session as [browser sign-in](sign-in-restore-renew-and-sign-out-in-the-browser.md) does after a pasted token. The code is in the fragment, so it never reaches a server log, and the page removes it from history. Pasting a token from `nessa auth token` still works.

Nothing here is built yet. The claim reuses today's sign-in path (`browser_session/entrypoint/http.rs`): the session store's insert and its abandoned-login cleanup, and the credential check on every use.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Minted: nessa host open / new code, no credential
    Minted --> Minted: Claim from another page / 403, code untouched
    Minted --> Claiming: Claim admitted, code unused and unexpired / consume
    Minted --> Expired: Two minutes pass
    Claiming --> Active: Mint the credential, insert the session, set cookie
    Claiming --> Ended: Reply could not be sent / abandon the login
    Active --> Ended: Use finds the credential revoked / remove session
    Active --> Ended: Sign out or idle expiry
    Expired --> [*]
    Ended --> [*]
~~~

## Minting the code

The gateway stores a random code with its expiry, and only the code's digest. No credential is made yet, so a link nobody opens leaves nothing that could sign in. Minting runs on the gateway, asked by `nessa host open` over SSH, so only someone who can already run commands as the gateway's user can mint one.

## Origin and Host rules by route

A browser sets `Origin` from the page that sends a request, and `Host` from where the request goes. The gateway sees only those two headers. Its rule depends on the route:

- A static `GET` (the page and its hashed assets) needs only a loopback `Host`. The page's own GETs carry no `Origin`, so requiring one would stop the app from loading.
- Every mutating route and every WebSocket upgrade (`/browser/*` and `/session`) needs `Origin` to be exactly `http://` followed by `Host`, with `Host` a loopback address and port, or an https loopback origin as today. `/session` is tightened to match: today it admits any loopback port (`server/entrypoint/origin.rs`).

The gateway sees the laptop's forwarded port in `Host`, not its own, so an exact match is the only test that ties the request to the page this gateway served. A loopback prefix is not enough: another local page (`http://127.0.0.1:3000`) would pass it, and the browser attaches the cookie to that page's requests too. A loopback `Host` stops a page whose own name was rebound to `127.0.0.1`. Headers are checked when the request arrives, before the code is read, so a refused request cannot spend it.

## One claim takes the code

Consuming is one store step: it checks that the code is unused and unexpired, by the clock it reads in that step, and marks it used. Two claims racing for one code cannot both pass it. The winner mints the browser credential and inserts the session. If the reply cannot be sent, the session is removed as an abandoned login, and the person runs `nessa host open` again for a new code.

## Sessions and cookies

A session lives in the store of the gateway that made it. Cookies are not separated by port, so the cookie's name carries the port (`nessa-local-session-<port>`): two gateways open in one browser on different ports do not overwrite each other's cookie. When a gateway's forward moves and another gateway's forward later gets the same port, the browser sends the old cookie to the new gateway; its store has no such session, so it refuses it. Each use also verifies the credential again, so revoking the browser credential ends its session at the next use. A revocation between the claim's mint and its insert can leave a session row for a moment; its first use removes it, and nothing is served on it.

## Known risk: the laptop's loopback

The browser's forward is plain http on the laptop's loopback, as with Jupyter or code-server over `ssh -L`. A program on the laptop that takes the browser's port, for example after the forward dies, can read a login code posted to it or a cookie sent to it, and can relay them to the gateway. Origin checks do not help, since the program is not a browser page. The app's own channel is protected by pinned TLS ([the forward page](../../desktop/workspace/ssh-forward.md#the-credential-crosses-only-inside-pinned-tls)); the browser's is not. The browser path is opt-in: it exists only while someone uses `nessa host open`. The model leaves this program out.

## Example

The person runs `nessa host open lab`. The app's forward for `lab` is up with its web port at 51235, and the browser opens `http://127.0.0.1:51235/#login=…`. The page and its assets load with no `Origin`. The page posts the code with `Origin: http://127.0.0.1:51235` and `Host: 127.0.0.1:51235`. The claim is admitted, the code is consumed, a credential is minted, and the response sets `nessa-local-session-51235`. A second tab opened from the same link posts the same code and gets 401. A page on `http://127.0.0.1:3000` that posts to 51235 gets 403. Days later `lab`'s forward takes a new port and another gateway's forward gets 51235; the old tab's next request carries `lab`'s cookie to that gateway, which does not know it.

## Failures

| What happens | Outcome |
| --- | --- |
| A static GET with a non-loopback Host | 403 |
| A mutating request or upgrade whose Origin is not exactly `http://` + Host on loopback | 403; the code is still unused |
| The code is used, unknown or expired | 401; nothing changes |
| Two claims of one code at once | One session; the other gets 401 |
| The link is never opened | The code expires; no credential exists |
| The credential is revoked after the session is made | Its next use removes it with reason `CredentialRevoked` |
| Another gateway now answers at the browser's port | It refuses the cookie; the page asks for a new link |
| A program on the laptop takes the browser's port | Known risk: it can read the code or the cookie |
| The store is unavailable | 503; the page asks for a new link |
| The reply cannot be sent | The session is removed as an abandoned login |

## What the model checks

[BrowserLoginClaim.tla](../../../tla/services/host/startup/BrowserLoginClaim.tla) follows one code with two concurrent claims. Each request comes from one of three pages: the web app itself, another local page, or a page whose name was rebound to `127.0.0.1`. The page decides the request's `Origin` and `Host` strings. The gateway's rule is computed from those strings alone, and the rules below are stated about the pages, so a rule that admitted the wrong page would break them. The clock, a revocation and a reused port can land between any two steps. It checks:

| Rule | What it means |
| --- | --- |
| `OneSessionPerCode` | At most one session comes from the code, made by the claim that consumed it. |
| `ExpiredYieldsNothing` | No session comes from a code taken at or after its expiry. |
| `UnclaimedLeavesNoCredential` | A code nobody claimed leaves no live credential. |
| `RevokedNeverServes` | A session is never used while its credential is revoked. |
| `SessionStaysWithGateway` | A session is never served by another gateway that reused its port. |
| `RefusedOriginKeepsCode` | Only the web app's own page can spend the code. |
| `OriginExactEverywhere` | No mutating route or upgrade is served for a request another page sent, although the browser attaches the cookie to it. |
| `PageLoads` | The web app's own GET, with no Origin, is admitted. |

The canonical run has 371 states. Seven negative controls in `scripts/state-docs/probes/ssh-web.mjs` each remove one guard, and each breaks its rule:

- the store lookup on a reused port;
- the exact Origin test, replaced by a loopback prefix;
- the static-GET exception, by requiring an Origin everywhere;
- minting the credential at claim;
- consuming in the same step as the read;
- the expiry check;
- verifying the credential on each use.

Idle expiry, renewal and sign-out are the existing browser session's rules and are left out.
