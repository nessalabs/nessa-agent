---
id: host-startup-browser-login-claim
title: Sign in a browser with a one-time login link
kind: statechart
status: implemented
summary: The gateway mints a two-minute, single-use login code with no
  credential. The web app posts it to /browser/claim, which checks the request's
  Origin and Host by the cookie rule, consumes the code once, mints the browser
  credential and sets a session. Bearer clients keep today's Origin rule.
parent: host-startup
sourceRevision: "c0e293ec3d3ac5b54454cd06144626fe213ff89c"
sources:
  - crates/nessa-gateway/src/browser_session/entrypoint/http.rs
  - crates/nessa-gateway/src/browser_session/entrypoint/page_origin.rs
  - crates/nessa-browser-sessions/src/application/login_codes.rs
  - crates/nessa-browser-sessions/src/domain/value_objects/login_code.rs
  - crates/nessa-gateway/src/product/socket.rs
  - crates/nessa-gateway-people/src/credentials/login_code.rs
  - crates/nessa-gateway-people/src/credentials/revoking.rs
  - crates/nessa-gateway/src/product/socket/sign_in.rs
  - crates/nessa-gateway/src/web_app/entrypoint/http.rs
  - src/session/adapters/client/browser-auth.ts
  - crates/nessa-browser-sessions/src/application/session.rs
  - crates/nessa-browser-sessions/src/domain/value_objects/session_state.rs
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
    section: Origin and Host rules by kind of authentication
  - diagram: 0
    node: Active
    section: Sessions and cookies
model:
  spec: tla/services/host/startup/BrowserLoginClaim.tla
  config: tla/services/host/startup/BrowserLoginClaim.cfg
  steps:
    Init: Gateway A minted the code, unused; no browser credential exists yet.
    Send: A page posts the code; its Origin and Host are checked by the cookie rule
      as it arrives.
    Consume: An admitted request takes the code if it is unused and unexpired, by
      the clock read in the same store step, at gateway A.
    Mint: The claim that took the code mints the browser credential.
    Insert: The session is inserted in A's store, or abandoned when the reply cannot
      be sent.
    Use: A page sends a request with the cookie to a mutating route or an upgrade.
    LoadPage: The browser loads the web app with a GET that carries no Origin.
    BearerConnect: A client of today (the CLI, the desktop app, a loopback page)
      opens /connection with its bearer token.
    PortReused: The nessa host open process ends and another gateway's browser
      listener later gets the port the browser's origin names.
    Revoke: The browser credential is revoked.
    Tick: Time passes.
modelCheck:
  sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
  checker: tlc-1.7.4
  date: 2026-12-02T21:26:16.579Z
  config: tla/services/host/startup/BrowserLoginClaim.cfg
  modelDigest: 203a199be43b50be026c2dedc1ab2e752836b0028adc5fd153af2cbd3fa39c42
  states: 469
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
    - ClientsConnect
  broke: []
  unchecked: []
---
# Sign in a browser with a one-time login link

`nessa host open <ssh-name>` binds the gateway's browser listener and opens the web app with a one-time login link: `http://127.0.0.1:<pB>/#login=<code>`. The listener has one owner, the `nessa host open` process, for as long as it runs; the app does not open browser listeners. It joins connections through its own master to the gateway's unix socket, as [the app's forward](../../desktop/workspace/ssh-forward.md) does, using the same `nessa-ssh-forward` module, so both ends are sockets only it or the gateway can bind. Its port is freed when the gateway is removed, when the process exits (the person stops it, or the app that started it quits), and on reboot. It asks the gateway over SSH, through the internal `nessa service` command, for a login code. The code lives two minutes, works once, and carries no credential. The link reaches the browser through a temporary 0600 html file that redirects, so the code is never in a command line, where `ps` would show it to other users on the laptop. The page posts the code to `POST /browser/claim`, which consumes it, mints a browser credential, and sets a cookie session as [browser sign-in](sign-in-restore-renew-and-sign-out-in-the-browser.md) does after a pasted token. The code is in the fragment, so it never reaches a server log, and the page removes it from history. Pasting a token from `nessa auth token` still works.

The gateway side is built. `nessa server --web DIR` (or a runtime's `web/` folder) serves the window at `/` and its hashed assets (`web_app/`). The owner mints a code with the product method `credentials.createLoginCode`, which answers the code, the browser credential's id and the code's expiry. The codes wait in memory, at most 16 at a time (`LoginCodes`), each as its digest with the grant it will mint. The claim reuses today's sign-in path (`browser_session/entrypoint/http.rs`): the session store's insert and its abandoned-login cleanup, and the credential check on every use. Who the browser is, and when its credential ends, is [the browser window's credential](browser-window-credential.md): it acts as the principal the desktop window lists chats as. `credentials.revoke` with the id from the mint revokes it. The window reads the code from `#login=` and removes it from history before it claims (`browser-auth.ts`). `nessa host open` and the `nessa service` command that asks for the code over SSH are [the SSH host pages](../../desktop/workspace/ssh-forward.md)' part. Until then a code can be minted with `nessa call credentials.createLoginCode --params '{}'`. An `https` page must have a loopback `Host` too, which is narrower than the table below and keeps today's rule. A loopback `Host` here means a numeric one, `127.0.0.1` or `[::1]`, the hosts the SDK lets a cookie session use plain WS on in every stage; a page opened at `localhost` is sent to the same port on `127.0.0.1`, keeping its fragment.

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

On the host itself, two commands hand the person a link they only click. `nessa web link` asks the running gateway for a code with the CLI's own credential (the owner's: by default `auth/surfaces/nessa-cli.token`, which `nessa auth init` and `nessa server --provision-local` both write) and prints `http://127.0.0.1:<port>/#login=<code>`. `nessa server`, when it serves the window on loopback without a hosted identity provider and its stderr is a terminal, does the same once it listens and prints the link there. A gateway run as a service writes no link to its log, so a code never lands in a file. Through a port forward to the same port, the printed link opens as it is. Both go through `credentials.createLoginCode`, so the code is minted by a live operator session as above, and the claim checks that session again.

## Origin and Host rules by kind of authentication

A browser sets `Origin` from the page that sends a request, and `Host` from where the request goes. The gateway sees only those two headers. Which rule applies depends on what authenticates the request:

| Request | Rule |
| --- | --- |
| A static `GET` (the page and its hashed assets) | A loopback `Host`. The page's own GETs carry no `Origin`, so requiring one would stop the app from loading. |
| Authenticated by the cookie: every mutating `/browser/*` route, the cookie upgrade (`/browser/session`), and `/browser/claim`, which sets the cookie | `Origin` is exactly `scheme://` followed by `Host`; for `http`, `Host` must also be loopback. |
| Authenticated by a bearer token: `/connection` | Today's rule, unchanged: no `Origin` (the CLI), `tauri://localhost` (the desktop app), or any loopback origin. |

The browser attaches the cookie to a request whatever page sends it, so a cookie request must prove it came from the page this gateway served. The gateway sees the laptop's port in `Host`, not its own, so an exact match is the only test that does that. A loopback prefix is not enough: another local page (`http://127.0.0.1:3000`) would pass it. An `https` origin is not enough either: a remote https page that sends to `127.0.0.1` would pass. A loopback `Host` stops a page whose own name was rebound to `127.0.0.1`. A bearer token is different: a page cannot read it, so the browser cannot ride it, and the clients that use it today keep working. Headers are checked when the request arrives, before the code is read, so a refused request cannot spend it.

## One claim takes the code

Consuming is one store step: it checks that the code is unused and unexpired, by the clock it reads in that step, and marks it used. Two claims racing for one code cannot both pass it. The winner mints the browser credential and inserts the session. If the reply cannot be sent, the session is removed as an abandoned login, and the person runs `nessa host open` again for a new code.

A claim (take the code, issue its credential) and a withdrawal are ordered by one lock. `credentials.revoke` of a browser credential first withdraws any waiting code the caller minted for it, after a claim already under way has issued that credential, so the revoke then finds it. A code withdrawn this way is never claimed, and a credential issued just before is revoked. `nessa host open` relies on this when it closes.

## Sessions and cookies

A session lives in the store of the gateway that made it. Cookies are not separated by port, so the cookie's name carries the port (`nessa-local-session-<port>`): two gateways open in one browser on different ports do not overwrite each other's cookie. When a `nessa host open` process ends and another gateway's browser listener later gets the same port, the browser sends the old cookie to the new gateway; its store has no such session, so it refuses it. Each use also verifies the credential again, so revoking the browser credential ends its session at the next use. A revocation between the claim's mint and its insert can leave a session row for a moment; its first use removes it, and nothing is served on it.

## Known risk: the laptop's loopback

Other OS users on the laptop and on the host are in scope. Loopback is shared, so any of them can connect to the browser's listener, or to the app's, and they are not browsers: they can send any `Origin` and `Host`, so the Origin rules do not stop them. What stops them is that they never see a code or a cookie. The code reaches the browser only through the 0600 redirect file and the URL fragment. The listener is held by `nessa host open` while it runs, and its forward ends at the gateway's unix socket, so no other user can take either end and read what is sent through it. One gap remains. After `nessa host open` exits the port is free, and another user who binds it can read the cookie an open tab still sends. That cookie works: they can replay it through any listener that reaches the gateway, until the session ends by sign-out, idle expiry or revocation. The model leaves other users out; this risk is stated here, not checked.

## Example

The person runs `nessa host open lab`. The command binds `lab`'s browser listener at 51235, and the browser opens `http://127.0.0.1:51235/#login=…`. The page and its assets load with no `Origin`. The page posts the code with `Origin: http://127.0.0.1:51235` and `Host: 127.0.0.1:51235`. The claim is admitted, the code is consumed, a credential is minted, and the response sets `nessa-local-session-51235`. A second tab opened from the same link posts the same code and gets 401. A page on `http://127.0.0.1:3000` that posts to 51235 gets 403, and so does a page on `https://example.com`. The desktop app's `/connection` connection with `Origin: tauri://localhost` and its bearer token is admitted as today. The person stops the command; days later `nessa host open` for another gateway gets 51235; the old tab's next request carries `lab`'s cookie to that gateway, which does not know it.

## Failures

| What happens | Outcome |
| --- | --- |
| A static GET with a non-loopback Host | 403 |
| A cookie request whose Origin is not exactly `scheme://` + Host (loopback for http) | 403; the code is still unused |
| A bearer request from the CLI, the desktop app or a loopback page | Admitted as today |
| The code is used, unknown or expired | 401; nothing changes |
| Two claims of one code at once | One session; the other gets 401 |
| The link is never opened | The code expires; no credential exists |
| The credential is revoked after the session is made | Its next use removes it with reason `CredentialRevoked` |
| Another gateway now answers at the browser's port | It refuses the cookie; the page asks for a new link |
| Another laptop user takes the browser's port after `nessa host open` exits | Known risk: it can read and replay the cookie an open tab sends, until the session ends |
| Another laptop user connects to a listener with forged headers | Admitted to the listener, but it has no code or cookie to send |
| The store is unavailable | 503; the page asks for a new link |
| The reply cannot be sent | The session is removed as an abandoned login |

## What the model checks

[BrowserLoginClaim.tla](../../../tla/services/host/startup/BrowserLoginClaim.tla) follows one code with two concurrent claims. Each browser request comes from one of four pages: the web app itself, another local page, a page whose name was rebound to `127.0.0.1`, or a remote https page that sends to `127.0.0.1`. Bearer requests come from the clients of today: no Origin, `tauri://localhost`, and a loopback page. The page decides the request's `Origin` and `Host` strings. The gateway's rule is computed from those strings alone, and the rules below are stated about the pages, so a rule that admitted the wrong page would break them. The clock, a revocation and a reused port can land between any two steps. It checks:

| Rule | What it means |
| --- | --- |
| `OneSessionPerCode` | At most one session comes from the code, made by the claim that consumed it. |
| `ExpiredYieldsNothing` | No session comes from a code taken at or after its expiry. |
| `UnclaimedLeavesNoCredential` | A code nobody claimed leaves no live credential. |
| `RevokedNeverServes` | A session is never used while its credential is revoked. |
| `SessionStaysWithGateway` | A session is never served by another gateway that reused its port. |
| `RefusedOriginKeepsCode` | Only the web app's own page can spend the code. |
| `OriginExactEverywhere` | No cookie request is served for a request another page sent, although the browser attaches the cookie to it. |
| `PageLoads` | The web app's own GET, with no Origin, is admitted. |
| `ClientsConnect` | The clients that open `/connection` with a bearer token today still connect. |

Nine negative controls in `scripts/state-docs/probes/ssh-web.mjs` each remove one guard, and each breaks its rule:

- the store lookup on a reused port;
- the exact Origin test, replaced by a loopback prefix;
- the exact Origin test, replaced by letting any `https` origin through;
- the bearer rule, replaced by the exact cookie rule (`ClientsConnect`);
- the static-GET exception, by requiring an Origin everywhere;
- minting the credential at claim;
- consuming in the same step as the read;
- the expiry check;
- verifying the credential on each use.

Idle expiry, renewal and sign-out are the existing browser session's rules and are left out.
