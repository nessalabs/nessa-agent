# Team connector credentials and consent

## User intent

An admin connects a team's or the organization's remote MCP server once, and
every team chat whose profile attaches it uses that one sign-in. The token
belongs to the team, never to the person who connected it, and only an
account the admin confirmed is ever kept. A refresh never sends the same
refresh token twice, even when the gateway's leader changes in the middle of
one, so the provider never revokes the team's sign-in for reuse.

The [state page](../../../docs/state/services/gateway/connector-refresh.md)
owns the chart and the TLA+ model (ConnectorRefresh). The attempt rules are
`ConsentAttempts` and the row rules are `ConnectorRow`, pure steps in
`nessa-mcp-authorization/src/domain`; `TeamConnectorOwner` runs them against
the `ConnectorCredentials` store, the provider and the clock.

## Requirements

- **CONN-001** [model]: No refresh token reaches the provider twice, a ready row holds the provider's current token, every kept token was consented to by the deployment's own admin, and only the latest attempt completes.
  Model rules: gateway-connector-refresh#NoRefreshReuse, gateway-connector-refresh#ReadyRowIsLive, gateway-connector-refresh#ConsentByOwnAdmin, gateway-connector-refresh#LatestAttemptOnly
- **CONN-002**: A code is exchanged only when the callback comes from the browser that pressed Continue on the attempt's one-time start page, and a token is kept only after that browser confirms the account the provider returned; any other browser, at the callback or at the confirm page, ends the attempt and nothing is kept. The start and confirm pages name the connector, its host and the issuer, Continue and Confirm must come from the gateway's own origin, the account shown is a verified email or the subject (a provider that names neither ends the attempt and its tokens are revoked), and consent and revoke are audited, with who started them, before they write.
  Required scenarios: kept-after-confirm, other-session-refused, injected-account-shown
- **CONN-003**: The first callback carrying an attempt's nonce ends the attempt for every later callback, and the first arrival at the confirm page settles it, so a callback refused for its browser burns the attempt. A callback for an attempt no browser has started is not exchanged. A retry of `connectors.authorize` with the same request id answers the attempt it already opened.
  Required scenarios: lure-ends-attempt, one-delivery
- **CONN-004**: A state is `<deployment>.<nonce>` and is not signed: a state naming another deployment finds no attempt there, a superseded or expired attempt finds none, and a malformed callback is refused.
  Required scenarios: other-deployment, latest-only, state-parse
- **CONN-005**: Every authorize URL carries PKCE (S256) and asks for `prompt=consent`; a provider that ignores the prompt (GitHub OAuth Apps) is held by CONN-003, not by the prompt.
  Required scenarios: consent-prompt
- **CONN-006**: A refresh writes its claim with a fenced compare-and-set before the POST and publishes only over its own claim; a claim no live flight of this process holds ends in consent, a refresh that was sent and did not rotate ends in consent (400/401 refused, any other answer lost), only a refresh that never left the machine clears its claim, concurrent callers share one refresh, a caller leaving does not abandon it (every step that holds a token or a claim runs as its own task), a rejected generation is never handed back, and generations only grow across revoke and re-consent.
  Required scenarios: leader-change, single-flight, lost-refresh, not-sent, rejected-generation, own-claim
- **CONN-007**: The credential row is compared and fenced on every write and sealed at rest, a deleted row keeps its revision, revoke retires the row (keeping its highest generation) and removal deletes it. Every row write happens under the connector's lock and re-checks its own conditions there: a confirm or authorize that raced the connector's removal keeps nothing, and a probe that is not a clear answer never overwrites a sign-in. Every token that leaves the row or an attempt is queued for revocation in the same write (a rotation queues nothing, since its replaced tokens share the grant the row still holds), exchanged tokens are queued (not yet due) before they are shown and released only by the write that stores them, and the queue is retried until the provider answers or the tries run out, so a crash or a refusing provider loses no token that stays live. Removing a connector commits the registry change first; its row is then removed by the removal or by the sweep of rows whose connector is gone. A row that cannot be opened needs consent.
  Required scenarios: sqlite-fence, revoke
- **CONN-008**: A team chat's turns reach its profile's connectors and nothing of its members'. Its provider open is offered a stand-in for each remote connector its profile has then, and the built-in servers that do not act with a person's sign-in; the relay reads the same list at each hello and refuses any other name, a stand-in whose connector moved, and every stand-in until the team relay is wired. A team connector is opened under the team's credential only, one authorization per session. Every request on it that reaches what the server holds (not a listing or a ping) asks `connector.use` first, against the profile read then and the turn running then, and a refusal sends nothing. Cedar decides it from facts: the profile's connectors, the connector's owner, and the chat's owner (it must be a team, and the connector that team's or the root's). Only what leaves Cedar nothing to ask is refused before it: no running turn, no usable profile, or a connector that does not exist. Each decision, allowed or refused, is recorded durably with its chat, connector, method, turn, initiator and policies before it is answered; one that cannot be recorded is refused. A person's chat is never offered a team connector. A connector is offered under its display name made MCP-safe (other characters become `-`, at most 64 bytes, its id when nothing is left or the name starts with `nessa-`, which every built-in server's name starts with; connectors whose names would clash, or a name that is some connector's id, are offered under their ids), and only as many as fit beside the built-in servers under the agent's MCP server limit. When the chat or its profile cannot be read, the chat reaches nothing: the open is offered no stand-ins and each hello and request is refused as unavailable. An idle agent whose offered list differs from what the chat reaches now is closed and opened again before a new message (not before a retry of a message it already has); that ends its MCP Apps, and a close that does not confirm refuses the message. Not gated: a remote session's own recovery (re-initialize and replay of a request already admitted), and a team MCP App's call when no turn is running, which `connector.use` refuses.
  Required scenarios: profile-stand-ins, member-servers-refused, team-credential-only, personal-chat, call-gate, unwired-refused, team-connectors-only-and-mid-turn-detach
- **CONN-009** [model]: An installation token of the organization's GitHub App is minted from the App's key with a JWT the leader signs, one mint per installation at a time however many callers ask together, kept in the leader's memory and handed out only while it has at least five minutes left by GitHub's own clock (a token that leaves less is never handed out). An installation of another App, or none, is refused; without a registered App every token is refused. The JWT is signed on GitHub's clock: when GitHub refuses it and its answer's `Date` is off from ours by more than 30 seconds, the leader keeps that difference and signs once more.
  Model rules: gateway-github-installation-tokens#FreshAtHandout, gateway-github-installation-tokens#OneMintAtATime
  Required scenarios: callers-share-one-mint, near-expiry-minted-again, margin, foreign-installation, jwt-on-githubs-clock
- **CONN-010** [model]: The organization's GitHub App is registered through GitHub's manifest flow by an admin (`githubApp.register`, Cedar `connector.manage` on the organization). The attempt lives only in the leader's memory, is bound to the browser that pressed Continue on its one-time start page, and its callback is taken once: from another browser it ends the attempt and nothing is converted. The converted App (slug and owner) is held until that browser confirms it on a page that names the owner; cancel keeps nothing. A retried `githubApp.register` (same request id, same admin) answers the same attempt. Confirm and cancel are audited with the admin who started it (intent before the write, outcome after; an audit failure answers unavailable), and so is every converted App that is not kept (another browser, expiry, a newer start). The App and its private key are one secrets-store row (org scope `github-app`), written once: a later confirmed registration replaces nothing. A new start supersedes an open attempt, and a conversion that returns after it is dropped.
  Model rules: gateway-github-app-registration#OwnAppOnly, gateway-github-app-registration#RegisteredOnce
  Required scenarios: starting-browser-confirms, other-browser-ends, cancel-and-second-keep-first, new-start-supersedes
- **CONN-011** [model]: git in a team chat's sandbox gets a credential (`gitCredential.mint`) only for the one GitHub App connector the chat's profile has for that host (two on one host are refused until the request names the repository), owned by the chat's team or the organization, and only while Cedar `connector.use` allows the turn running then; it is asked before the token is fetched and again after, so a detach during the mint is refused. Each decision is recorded like CONN-008's, method `git/credential`. The username is `x-access-token`. The sandbox may reach the host of each such connector (its egress allow set), and a github_app connector is created only for an installation of the organization's App. A team chat with no usable profile yet has no such host and its sandbox still starts; the sandbox is sent a new allow set before a turn's input whenever those hosts moved (state page `gateway-sandbox-egress-refresh`). Stress step `sandboxEgress` fetches from a team chat's sandbox with the installation's token.
  Model rules: gateway-github-installation-tokens#AttachedAtIssue
  Required scenarios: asked-before-and-after, github-connectors-of-the-profile

## Plan

- [x] `domain` `ConnectorRow` (claim, publish, orphaned claim) and `ConsentAttempts` (start, open, deliver, arrive, confirm, cancel, expiry).
- [x] `store` `ConnectorCredentials` over its own fenced SQL store, `connector_credentials`, with the body sealed by a local key file, until P2-3's `SecretStore` replaces it.
- [x] `owner` `TeamConnectorOwner`: authorize (discovery, registration, attempt), the consent pages, confirm, bearer with single-flight refresh, revoke.
- [x] `wire` `connectors.authorize` and `connectors.revoke` moved out of `pending-wire.json`; `connectors.list` reports the credential status and generation; `connectors.delete` deletes the credential.
- [x] `eval` `verification/eval/enterprise/stories/team-connector-consent-and-revoke.ts` drives the consent half end to end in a browser-like cookie jar and Chromium against a fake HTTPS provider.
- [x] `relay` Relay admission per profile, `connector.use` at each call, refresh through real turns (the bearer is asked per request), `verification/eval/enterprise/stories/team-connectors-isolation.ts` against the fake provider, now also a minimal streamable-HTTP MCP server.
- [x] `github` Org GitHub App registration (manifest flow), github_app connectors, installation tokens, `gitCredential.mint`, sandbox git hosts, `teamGithubApp` stress step (registration, connector creation, a GitHub outage; `gitCredential.mint` is covered by the Rust tests and by the sandbox thread's `sandboxEgress` git fetch). No chaos action yet: chaos runs on shared replicas, which do not compose the App (nor the consent site).

## Adversarial review

The contract binds an attempt to "the browser session that called it". The
desktop app calls over its own credential and has no browser cookie, so an
attempt is bound when its one-time start link is first opened: that browser
gets an attempt cookie and only it can finish. The start link is handed out
only on the caller's authenticated connection and never reaches the
provider (the redirect sends no referrer), so it is as secret as the
caller's own session; the model's `SessionBound` is this binding.

The model treats the callback and the first arrival at the confirm page as
one step. Built, they are two: the callback ends the attempt for every later
callback and exchanges the code, and the first arrival settles it. A
stranger reaching the confirm page between them ends the attempt (a denial
of service, never a kept token), and the attempt's own browser may reload
the page it was already shown.

A deleted row keeps its revision instead of going back to zero, so a writer
that read "absent" before a create and a delete cannot write over them.
A claim found while this process holds the connector's flight lock was not
made by a live flight of this process, so it ends in consent even at the
same epoch, which is stricter than the model's lower-epoch takeover.

Review round 1 (local: /code-review high and an independent reviewer, as
Codex was out of quota) found that the connector registry, the attempt map
and the credential row each held a fact with no shared fence, and that row
writes trusted checks made before an await: the connector exists, the
attempt is the latest, the probe said no authorization. The structural fix
is that every row write takes the connector's lock and re-checks what it
depends on there, removal ends a retire ticket that authorize took before
reading the connector, and a refresh flight is its own task. Smaller
findings fixed with it: generations restart after revoke, unclear probe
answers overwrote a sign-in, server errors on refresh cost consent, a link
preview used up the start link, dropped tokens stayed live at the provider,
one global attempt cap, missing audit, secrets in `Debug`, and a lock map
that only grew.

Review round 2 found two more shared causes. The browser binding trusted
whoever posted Continue, so another site could press it in the admin's
browser: Continue and Confirm now require the gateway's own `Origin`, and the
confirm page names the issuer and shows only a verified email or the subject.
And an answer from the provider was treated as "not sent", which let the next
caller post the same refresh token again: once a refresh is sent, every
outcome now follows the model (rotated, refused, lost). Fixed with them: the
exchange runs as its own task, revocations happen after the lock is released,
rotated tokens that could not be stored are revoked, sealed rows are bound to
their connector, a ready row is not hidden behind a pending attempt, the
removal record is bounded, and audit records name who started the action.

Review round 3 still found issues, so the design was re-evaluated instead of
patched. The shared cause was that a step holding a token ran on the
caller's request: a caller that went away dropped the token while the
provider still honoured it, and removal and confirm raced through the gap.
The model gained a lifecycle scenario (attempt open, issued, live tokens,
the token in hand, the removal's phases) with `NothingDroppedStaysLive` and
`RemovedHoldsNothing`, and negative controls for steps the caller owns and
for a removal that does not retire. The code then matched it: every step
runs as an owned task, removal retires before and after the registry
change, an unnamed account is refused, and a real browser's `Origin` is
kept by the referrer policy. One residual is accepted: if the retire after a
removal keeps failing and a confirm landed in that window, a sealed row is
left that nothing reads, until the sweep in part 2b.

Review round 4 found no critical bug but a fourth shared cause: "the
provider no longer honours this token" had no durable owner. Revocation was
one POST nobody retried or recorded, exchanged tokens waiting for confirm
lived only in memory, and removal revoked before the registry change could
still be refused. The model's lifecycle scenario now has a crash that loses
memory and a provider that refuses revocations, and `NothingDroppedStaysLive`
asks that every live token be written down (row, parked or queued). The code
matches it: a revocation queue in the credential store, written in the same
transaction as the row, parked exchanged tokens released only by the write
that stores them, a sweep that retries and removes rows of removed
connectors, and removal that commits the registry change first. Fixed with
it: a retried authorize answers its attempt in any stage, the attempt cap is
checked before the old attempt is ended, publishing after a refresh is
retried and lost answers are read back, refresh is audited before its claim,
and `expires_in` is read when it is text.

Review round 5 found one high-severity bug and one race, with a shared
cause: a check made at a different step than the effect it guards. The
callback exchanged a code for any browser and the binding was checked only
later at the confirm page, so the starter could lure a victim's browser
through the consent and win the race to the confirm page; the model checked
the binding at the callback, the code did not. The callback now requires the
attempt's cookie before it exchanges. And "due" compared two clocks read
apart: the sweep now claims entries in a write before it posts and confirm
releases only unclaimed entries, and the sweep never revokes a token the
row holds (`HeldIsLive`, with a negative control). Fixed with them: an
unknown confirm outcome leaves the tokens parked, the access token a
rotation replaces is queued, unreadable queue entries are audited, cancel
answers only for its own attempt, a full attempt table answers
`connector_limit_reached`, request ids are scoped to the caller, and the sweep
runs on the leader's term tasks.

Review round 6 found nothing critical. Round 5 had added revoking the
access token a rotation replaces; at providers that end a whole grant on any
revocation (RFC 7009 allows it) that kills the new pair, so a rotation now
queues nothing. The sweep's "the row still holds this token" check was not
atomic with a token being queued again: queue entries now carry a version,
and the sweep settles only the version it took. Fixed with them: a fallback
revocation checks the row first, a foreign browser at an already shown
confirm page ends the attempt, every attempt that ends holding tokens is audited, authorize
answers `ready` for a kept sign-in, row writes carry their revision in the
statement, and a negative `expires_in` means expired.

Review round 7 (local reviews): the admission hold covered the provider calls
of authorize, revoke and the removal retries, so a slow provider stalled
every change to the organization's access. The hold now covers only the
registry step; the provider steps rely on the retire ticket and the revision
the registry checked. A probe answered 405 counted as "no sign-in needed" and
wrote over a kept grant: only a 2xx does now, and a 405 goes on to discovery.
The sweep still checks only the exact token string: a queued token never
belongs to the sign-in the row holds, because a rotation queues nothing and a
confirm whose parked tokens were already taken keeps nothing, while one
client can hold several sign-ins, so a client-wide check would keep tokens
that must go. Two authorize
calls with the same request could each start an attempt, the second
superseding the first: the attempt is now started under the same lock as the
replay check. Capacity and removal are checked before a client is
registered, so a start refused then registers nothing. A callback for an attempt
whose start page was never opened ends it as "unopened" instead of saying
another browser holds it. A release that finds its revocation claimed is a
typed outcome, not a sentinel message. A revoke whose answer was lost reads
the row back. A negative `expires_in` given as text means expired.

Review round 8 (local reviews) found nothing above low. Fixed: a kept sign-in
that has expired with no way to refresh no longer answers authorize with
`ready`; a queue entry whose row cannot be read is left for its claim to run
out instead of using up one of its tries; queue kicks coalesce so at most one
sweep waits behind a running one. A public server that answers the probe
with 405 (the Streamable HTTP answer when it has no GET stream) needs no
sign-in when it publishes no protected-resource metadata; a 405 from a server
that does publish it goes on to consent. Revoke keeps the admission hold
through its store write, so a demotion cannot land between the role check
and the write; authorize still drops it before the provider calls. Accepted:
the connector probe and discovery reach the URL an admin entered (https
only, no redirects, coarse answers); a consent started just before its
starter is demoted can still be confirmed until it expires, as one started
earlier could; a client registered just before a removal or a full cap is
refused at start stays registered at the provider.

Review round 9 (Saurav's review): five findings, one structural cause: a
step acted on a token or a request without pinning which sign-in it meant.
A revoke sent again after its answer was lost ended a sign-in made in
between; a token the provider handed back on a new sign-in lost the claim of
its revocation already in flight and could be stored as ready; the fallback
revocation decided both tokens by the access token alone. The model gained a
claims scenario (the sweep's claim and POST as separate steps, a provider
handing back a token being revoked, a revoke repeated after a lost answer),
with negative controls for each fix. Fixed: revoke keeps its request id in
the write that retires the row and answers a repeat as applied; queueing a
token again keeps its claim; the fallback checks each token against the row.
Fixed with them: a probe answered 401 never counts as "no sign-in needed",
with or without a challenge header; a token response needs a non-empty
access token and a bearer (or absent) token type, on exchange and refresh.

Review round 10 (Saurav's recheck and Codex): three findings, one structural
cause: an outcome was written down only on the path that changed something.
A revoke that found nothing kept no record of its request, so its repeat
after a later sign-in ended that sign-in; a token answer refused as unusable
dropped the tokens it carried instead of revoking them; an outcome audit
that failed was logged and the step still answered success. The model gained
`RetireEmpty` with the `NoopRemembered` negative control. Fixed: the request
memo keeps the answer it gave and is written on every outcome of a revoke;
token parsing reads every issued token before deciding whether the answer is
usable; success outcomes are audited before the answer and fail it when the
record fails, while the change itself stays, and the sweep keeps an entry
whose outcome it could not record. Background outcomes that end in a
refusal anyway (takeover, unrefreshable, a dropped consent) stay logged.
The memo of a revoke that found nothing is its own fenced write and never
rewrites the row, so an unreadable sealed row keeps its ciphertext. An
authorize answered "already ready" records that outcome too. Accepted, with
reason: when a consent or refresh commits and only its outcome record fails,
the caller gets a failure but the stored sign-in stays, and nothing writes
the missing outcome later; the intent record, the visible failure and the
next step's records carry the generation. A sweep entry kept for a failed
outcome record counts that pass as a try, so a long audit outage can end in
"abandoned" for a token the provider already revoked.
Codex on the same round, twice, one cause: the resource probe was a bare GET,
which is not how an MCP client opens a server. A public server whose GET
opens an event stream timed out, and one that requires a session refused a
GET without one; both read as discovery failures. The probe now does what a
client does first: an `initialize` POST (accepting JSON or an event stream),
answered from its status and headers without reading the body, and it closes
any session the server opened with a DELETE.

Accepted, with reason: whoever can manage a connector can hand its start link
to someone else, who then consents with their own account. The start and
confirm pages say what the account will be used for and ask the reader to
continue only if they started this from Nessa themselves; binding the
Continue press to the starter's signed-in session needs a browser session the
desktop app does not have. On a loopback (http) gateway the cookie cannot be
`__Host-`, so a process on the same machine could plant one; such a process
already has the person's local session. A provider with no verified email
shows its bare subject, which the admin may not recognise.

## Verification

- `spec_conn_002_*` to `spec_conn_007_*` in `crates/nessa-mcp-authorization/tests/team/mod.rs`.
- Eval stories `verification/eval/enterprise/stories/team-connector-consent-and-revoke.ts` and `verification/eval/enterprise/stories/team-connectors-isolation.ts`.
- Model rules checked by the state-models job's negative controls in `scripts/state-docs/probes/connector-refresh.mjs`.
