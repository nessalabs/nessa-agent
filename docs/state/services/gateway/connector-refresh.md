---
id: gateway-connector-refresh
title: "Refresh a team connector's token once, and bind consent to its attempt"
kind: statechart
status: proposed
sourceRevision: "1c72a0afe6e0f797d189053b42c5fcf0eae292ad"
parent: gateway
summary: "A team- or org-owned connector's token lives in one SecretStore row. A
  refresh persists a claim before it sends the refresh token, so no refresh
  token reaches the authorization server twice, even across a leader change with
  a zombie; a claim a deposed leader made ends in a consent request. Consent
  completes only for the latest attempt, in the browser session of the admin who
  started it, with that attempt's PKCE verifier, through one central callback
  host, and is stored only after that admin confirms the consented account on
  the completion page. The first callback for an attempt ends it, whichever
  session delivered it. The state is not signed."
sources:
  - docs/state/tla/services/gateway/ConnectorRefresh.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-mcp-authorization/src/application/owner.rs
  - crates/nessa-mcp-authorization/src/infrastructure/callback.rs
  - crates/nessa-mcp-authorization/src/domain/connector_row.rs
  - crates/nessa-mcp-authorization/src/domain/consent_attempt.rs
  - crates/nessa-mcp-authorization/src/application/team_owner.rs
  - crates/nessa-gateway/src/mcp_servers/entrypoint/consent.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ConnectorRefresh.tla
  config: tla/services/gateway/ConnectorRefresh.cfg
  steps:
    Read: "A refresh flight reads the row (only an unclaimed, ready row)."
    Claim: "The flight writes 'refresh dispatched for generation g' with a fenced
      compare-and-set."
    Takeover: "The new leader finds a claim a lower epoch made and marks the
      connector for consent."
    Post: "The refresh token is sent; the server rotates it, or revokes the family
      on reuse; the answer may be lost."
    Publish: "The new pair, or a consent mark, is written with a fenced
      compare-and-set on the flight's own claim."
    Acquire: "A new leader takes the lease and raises the SecretStore fence."
    Start: "An admin starts a consent attempt (new verifier, state = deployment and
      a random nonce) and consents."
    Inject: "The adversary opens another deployment's leaked consent URL and
      consents with its own account."
    Callback: "A callback with some state and some code reaches the central host
      from some browser session. It ends the attempt; if it passes every check
      it becomes a pending result."
    Lure: "The victim admin's browser loads the adversary's consent URL and delivers
      a code for the victim's own account, which leaks afterwards."
    Confirm: "The person of the session that holds a pending result confirms the
      shown account; the token is stored."
    Begin: "An authorize opens an attempt, unless a removal has retired it."
    Issue: "The code exchange: the provider issues a token (perhaps one being
      revoked), parked in the revocation queue before it is shown, and parking a
      token again keeps its claim."
    ConfirmTake: "Confirm takes the attempt's token under the connector's lock."
    ConfirmStore: "One write stores the token, releases it from the queue only if it
      is not yet due, and queues the token it replaces."
    ConfirmLost: "The store wrote the token but its answer was lost, and the tokens
      were queued as if not stored."
    Expire: "An attempt ends or its deadline passes: its parked token comes due."
    Retire: "Revoke retires the row and queues its tokens in one write."
    RevokeRemote: "The sweep takes a queued token and revokes it, unless the row
      holds it; a refusal leaves it queued."
    RetireEmpty: "A revoke that finds no sign-in still records its request."
    RetryRevoke: "A revoke whose answer was lost is sent again; the store gives the
      answer it gave the first time."
    SweepTake: "The sweep claims a queued token, dropping it if the row holds it."
    SweepPost: "The revocation POST of a claimed token lands at the provider."
    Crash: "The process loses its memory; the registry, the row and the queue
      survive."
    RemoveCommit: "The registry removes the connector first; the open attempt is forgotten."
    SweepRemoved: "The removal, or after a crash the sweep, retires the row of a
      connector the registry no longer holds."
    RemovalDone: "The removal finishes once nothing is held."
modelCheck:
  sourceRevision: "1c72a0afe6e0f797d189053b42c5fcf0eae292ad"
  checker: tlc-1.7.4
  date: 2026-12-06T12:27:45.508Z
  config: tla/services/gateway/ConnectorRefresh.cfg
  modelDigest: 3f1083260a32993cbb01297d49cb024031a176c38347c135ee5038805ce3ba41
  states: 1964
  held:
    - TypeOK
    - NoRefreshReuse
    - ReadyRowIsLive
    - ConsentByOwnAdmin
    - LatestAttemptOnly
    - NothingDroppedStaysLive
    - RemovedHoldsNothing
    - HeldIsLive
    - RetryKeepsLaterSignIn
    - Witness
  broke: []
  unchecked: []
---
# Refresh a team connector's token once, and bind consent to its attempt

A team chat calls connectors only with a credential its team or the org owns
(owner decision 2026-12-03 20:26). That credential is one row in the
`SecretStore` (scope org, subject `connector:<id>`), and the row is the one
authority on which token generation is current and whether a refresh is in
flight. The leader holds the only refresh flight per connector in memory
(today's `flights` map, `nessa-mcp-authorization/src/application/owner.rs:113-114`);
what the model adds is what happens across a leader change.

## One refresh

1. The flight reads the row: generation g, revision r, no claim.
2. It writes the claim `(epoch, g)` with `apply(scope, expected r, write_set)`
   under the leader's epoch. Today's code already persists
   `refresh_dispatched = true` before the POST (`owner.rs:918-923`); this is
   that write, now fenced.
3. It sends refresh token g. The server rotates to g+1, or, if g was used
   before, revokes the whole family.
4. It writes g+1 (or a consent mark when the server refused or the answer was
   lost) with a compare-and-set that requires its own claim to still be there.

```mermaid
stateDiagram-v2
    [*] --> Ready
    Ready --> Claimed: Claim (fenced CAS on revision)
    Claimed --> Posted: Post refresh token g
    Posted --> Ready: Publish g+1 (own claim still there)
    Posted --> NeedsConsent: refused or answer lost
    Claimed --> NeedsConsent: new leader finds a lower epoch's claim (Takeover)
    Ready --> NeedsConsent: the connector answers 403 insufficient_scope to the row's own generation, no claim held (ScopeRefused)
    NeedsConsent --> Pending: first callback of the attempt (latest attempt, PKCE, starting session)
    Pending --> Ready: the starting admin confirms the shown account
```

## What the model shows about the design

- **The claim must be persisted before the POST.** A single flight held only
  in memory lets a paused zombie and the new leader both send generation g;
  reuse detection then revokes the family (`NoRefreshReuse`). It also leaves
  a ready row holding a dead token whenever an answer is lost
  (`ReadyRowIsLive`).
- **A claim a deposed leader made must end in consent, never a re-send.**
  The new leader cannot tell a zombie that is about to publish from one that
  died; re-sending g is reuse. The cost is one consent request when a leader
  changes inside a refresh, which is rare and safe.
- **The fence or the compare-and-set alone is enough for the refresh path**
  (checked: turning off either one alone holds; turning off both breaks
  `NoRefreshReuse`). The plan keeps both because the fence also protects the
  other writes of this row (revoke, consent).
- **Four bindings, each against a different attack.** Every state and
  every consent URL is assumed to leak, and the adversary is the admin of
  another deployment on the same callback host.
  - *Code theft.* PKCE binds a code to the attempt whose challenge it was
    issued for. Without it, the adversary redeems a code it saw from another
    deployment's admin with the state of its own deployment, in its own
    session, and confirms it (`ConsentByOwnAdmin` breaks).
  - *Account injection.* PKCE does not stop this: the adversary opens the
    victim deployment's leaked consent URL, consents with its own account,
    and gets a code that carries the victim attempt's challenge. When the
    adversary completes it in its own browser, the session check stops it:
    the central host redirects to the deployment's own origin, and the
    attempt completes only for the session cookie of the admin who started
    it (`SessionBound`; without it `ConsentByOwnAdmin` breaks).
  - *Login CSRF.* The adversary can make the victim admin's own browser
    present that injected code (a link or an image), and the session check
    then passes. The confirm step stops this: a completed callback is only a
    pending result; the completion page shows the consented account and the
    admin confirms it, which an honest admin does only for an account they
    control. Storing the token at the callback breaks `ConsentByOwnAdmin`;
    the witness shows the injected code reaching the admin's session and
    waiting there.
  - *Consent lure.* The callback host serves every deployment of the cell,
    so one OAuth client is shared. The adversary makes the victim admin's
    browser load the adversary's own consent URL. A provider that does not
    force a prompt (GitHub OAuth Apps do not) issues a code for the victim's
    account on the adversary's attempt, and the victim's browser delivers
    it in the victim's session, which the session check refuses. If the
    attempt stayed open, the adversary would present the leaked code in its
    own session, pass the session check and PKCE, and confirm it
    (`ConsentByOwnAdmin` breaks). So the first callback carrying an
    attempt's nonce ends the attempt, whatever its session, and a replay
    finds `NoSuchAttempt`. Every authorize URL also asks for
    `prompt=consent` where the provider supports it; the model does not
    count on that.
- **The state is not signed.** It is `(deployment, attempt nonce)`. The
  central host routes on the deployment field; that deployment's leader
  completes only a nonce of its own live attempt, so a forged deployment
  field reaches a leader that does not know the nonce. Signing would add a
  key that no checked property needs.
- **Only the latest attempt completes** (`LatestAttemptOnly`): a superseded
  attempt's callback must not overwrite the newer consent.

## Bounded rule model

Scenario `refresh`: one connector, generations 0..2, one leader change with
a zombie, at most two refresh POSTs. The POST log is a log, not a set: each
entry carries its position, so a second POST of the same token by the same
leader is caught by `NoRefreshReuse` alone. Scenario `consent`: two
deployments on one callback host, two attempts each, an adversary that
holds every code, may consent with its own account, may lure the victim
admin onto its own consent URL and may deliver any code to any browser
session, one stored token. Scenario `lifecycle`: one connector's tokens
through consent, confirm, expiry, revoke, removal, the sweep and a crash.
Scenario `claims`: the sweep's claim and its POST as separate steps, a
provider that hands back a token being revoked, and a revoke sent again
after its answer was lost, whether or not it found a sign-in. 1944 distinct
states in all.

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Acquire`: a new leader takes the lease while the deposed one keeps refreshing | `ClaimBeforePost` | Keep the single flight in memory only: nothing is persisted before the POST | `NoRefreshReuse` |
| `Post`: the authorization server's answer is lost | `ClaimBeforePost` | Keep the single flight in memory only: nothing is persisted before the POST | `ReadyRowIsLive` |
| `Claim`: the deposed leader claims after the new leader read the row | `CasClaim`, `StoreFence` | Claim with a blind write on a store with no fence | `NoRefreshReuse` |
| `Takeover`: the new leader finds a claim whose flight may still be running | `StaleClaimToConsent` | Re-send the refresh token of a claim a deposed leader made | `NoRefreshReuse` |
| `Callback`: the adversary redeems another admin's leaked code with its own state, in its own session (code theft) | `Pkce` | Exchange a code without the attempt's PKCE verifier (the adversary redeems a stolen code of another deployment's admin in its own session) | `ConsentByOwnAdmin` |
| `Inject`: the adversary consents with its own account on a leaked consent URL (account injection) | `SessionBound` | Complete an attempt in any browser session, not only the one that started it (account injection) | `ConsentByOwnAdmin` |
| `Callback`: the victim admin's browser presents an injected code (login CSRF) | `ConfirmStep` | Store the token as soon as the callback completes, with no confirmation of the shown account (login CSRF) | `ConsentByOwnAdmin` |
| `Callback`: a superseded attempt's leaked state is presented | `LatestOnly` | Complete a superseded consent attempt | `LatestAttemptOnly` |
| `Lure`: the victim admin's browser loads the adversary's consent URL and delivers a code for the victim's account (consent lure) | `OneDelivery` | Keep the attempt open after a callback from another session (consent lure) | `ConsentByOwnAdmin` |

## Negative controls and witnesses

`scripts/state-docs/probes/connector-refresh.mjs`:

| Scenario | Probe | Expected to break |
| --- | --- | --- |
| `refresh` | Keep the single flight in memory only | `ReadyRowIsLive`, `NoRefreshReuse` |
| `refresh` | Same, with `ReadyRowIsLive` set aside (the POST log alone) | `NoRefreshReuse` |
| `refresh` | Claim with a blind write on a store with no fence | `NoRefreshReuse` |
| `refresh` | Re-send the refresh token of a claim a deposed leader made | `NoRefreshReuse` |
| `consent` | Exchange a code without the attempt's PKCE verifier (code theft) | `ConsentByOwnAdmin` |
| `consent` | Complete an attempt in any browser session (account injection) | `ConsentByOwnAdmin` |
| `consent` | Witness: the adversary consents with its own account on a leaked consent URL | `Witness` |
| `consent` | Complete a superseded consent attempt | `LatestAttemptOnly` |
| `consent` | Store the token at the callback with no confirmation (login CSRF) | `ConsentByOwnAdmin` |
| `consent` | Witness: the admin's own browser presents an injected code, which waits for a confirmation it never gets | `Witness` |
| `consent` | Keep the attempt open after a callback from another session (consent lure) | `ConsentByOwnAdmin` |
| `consent` | Witness: the victim admin's browser delivers a code for its own account on the adversary's attempt | `Witness` |
| `refresh` | Witness: the new leader completes a refresh at epoch 2 | `Witness` |
| `refresh` | Witness: a zombie's refresh ends in a consent request | `Witness` |
| `refresh` | Witness: two rotations in a row | `Witness` |
| `consent` | Witness: a consent completes | `Witness` |
| `claims` | Let parking a token again clear the claim of its revocation in flight | `HeldIsLive` |
| `claims` | Answer a repeated revoke by retiring whatever the row holds now | `RetryKeepsLaterSignIn` |
| `claims` | Keep no record of a revoke that found nothing to retire, so its repeat retires a later sign-in | `RetryKeepsLaterSignIn` |

## As built (P2-5b, consent half)

`ConnectorRow` is the row of the model and `ConsentAttempts` holds the
attempts; both are pure. `TeamConnectorOwner` runs them.

- **Claim, Post, Publish.** A flight takes the connector's lock in this
  process, re-reads the row, writes its claim with the row's revision
  (`ConnectorCredentials::apply`, fenced by the store's epoch), sends the
  refresh token, and publishes over the revision its claim wrote. The flight
  runs as its own task, so a caller that goes away cannot leave a claim
  behind. Only a refresh that never left the machine clears the claim and
  keeps the row ready. Once it was sent, the outcomes are the model's: a
  token rotates, a 400/401 is refused, and any other answer counts as lost,
  because the provider may have spent the refresh token; refused and lost
  both end in consent, so no waiter sends the same token again. A rotation
  that could not be stored is revoked at the provider. A row that cannot be
  refreshed at all is moved to consent. A caller that reported a generation
  as rejected is never handed that generation back.
- **Takeover.** A claim found while the flight lock is held was not made by a
  live flight of this process, whatever its epoch, so it ends in consent.
  That is stricter than the model, which takes over only a lower epoch's
  claim.
- **Start and SessionBound.** `connector.authorize` answers a one-time start
  link on the gateway's own origin, not the provider's URL. Opening it shows
  which connector, at which host, and which provider it signs in to; a link
  preview that only fetches it binds nothing. Continue and Confirm are POSTs
  that must carry this gateway's own `Origin`, so another site cannot press
  them in the admin's browser. The browser that presses Continue first gets
  an attempt cookie (`HttpOnly`, `SameSite=Lax`, path
  `/oauth`) and is sent on to the provider; a second open finds nothing. The
  start link travels only on the caller's authenticated connection and the
  redirect sends no referrer, so the browser holding the cookie is the
  admin's: that is the session the model binds to. The desktop app has no
  browser cookie of its own, which is why the binding is made here.
- **Callback and first arrival.** The callback is where the model's
  `SessionBound` is checked: it exchanges the code only when the request
  carries the attempt's browser cookie (the provider's redirect is a
  top-level navigation, so the `SameSite=Lax` cookie comes with it). Any
  other browser ends the attempt with nothing exchanged, so a victim lured
  onto the starter's consent URL delivers a code that is never redeemed.
  The first callback ends the attempt for every later one (`OneDelivery`).
  The confirm page then shows, to the bound browser only, the issuer and the
  account the provider named (a verified email from the `id_token`, else its
  subject); any other browser arriving there, before or after the page was
  shown, ends the attempt. Every way an attempt ends with tokens in hand
  (cancel, another browser, an unnamed account, expiry, supersession,
  removal) is audited with the principal who started it and the cause. On an https
  origin the cookie is `__Host-` (Secure, `Path=/`), so a sibling host
  cannot plant one.
- **Confirm.** Only a POST from the bound browser with the page's one-time
  confirm value writes the row. Cancel drops the result.
- **One lock per connector for every row write.** Confirm, revoke, the
  not-required write and a refresh each take the connector's lock and re-read
  what they depend on under it. Confirm takes its attempt under the lock, so
  a revoke either ends the attempt first or deletes the row confirm wrote.
  Removing a connector revokes after the registry commit, and revoke ends a
  retire ticket that `connector.authorize` took before it read the
  connector, so an authorize that raced the removal cannot start an attempt.
- **Generations only grow.** A revoked row keeps the highest generation it
  issued, so a consent after it continues the count and an old "rejected"
  generation cannot force a refresh of a newer token.
- **Nothing dropped stays live.** Tokens an attempt drops (cancel, another
  browser, expiry, supersession, a failed store) and tokens a new consent
  replaces are revoked at the provider. A 2xx probe, or a 405 whose resource
  publishes no protected-resource metadata (every well-known URL answers
  404), means "no authorization"; any other answer but 401 fails discovery
  and never overwrites a sign-in. A "no authorization" probe keeps a sign-in
  that still works; an expired one with no way to refresh is replaced and
  its tokens queued for revocation.
- **Audit.** Consent, revoke and refresh record their intent, with the principal who
  started them, before they write and refuse when the audit cannot be
  written; every write's outcome, takeovers and refreshes included, is
  recorded after it.
- **Work that must finish.** `TeamConnectorOwner` is a handle on one shared
  core, and every step that holds a token or a claim runs as its own task,
  so a caller that goes away cannot drop it halfway.
- **Nothing dropped is forgotten.** A token that leaves the row (revoke,
  removal, a replacing consent, not-required) is queued for revocation in
  the same transaction that changes the row. A rotation queues nothing: the
  tokens it replaces belong to the grant the row still holds, and RFC 7009
  lets a provider end the whole grant when any of its tokens is revoked. Exchanged tokens are parked in
  the queue, due at the attempt's deadline, before the confirm page shows
  them; confirm releases them in the write that stores them, and only while
  they are unclaimed and not yet due. The sweep claims what it takes in a
  write before it posts, so a confirm and the sweep never both win, whatever
  each one's clock says. Every entry carries a version that queueing it
  again bumps, and the sweep settles only the version it took, so a token
  queued again while the sweep held an older claim is handled again rather
  than forgotten. Queueing it again never clears a claim: a provider may
  hand back, on a new sign-in, a token whose revocation is already on its
  way, and that sign-in must not release and store it (the claims
  scenario's `ParkKeepsClaim`, guarding `HeldIsLive`). Before posting, the sweep reads the row and drops an
  entry whose token the row holds (the model's `SweepChecksRow`, guarding
  `HeldIsLive`), so a write whose answer was lost and whose tokens were then
  queued cannot revoke what the row stores. Tokens
  that could not be stored are queued due now. The sweep (every 60 s from
  boot, and right after each write that queues) posts each due revocation:
  a 2xx or `unsupported_token_type` ends it, anything else retries with
  backoff (30 s doubling to an hour) and is abandoned after 24 tries with an
  audit record. A crash loses nothing that stays live: that is the model's
  `NothingDroppedStaysLive`, with negative controls for a queue held in
  memory and for tokens kept only in the attempt.
- **Revoke requests.** `connector.revoke` keeps its request id (scoped to
  the caller, kept 24 hours) with the answer it gave, in the same write that
  retires the row; a revoke that finds nothing to retire records its request
  in a write fenced to the row it read. A repeat gets the first answer
  without touching the row or the open attempt. Otherwise a revoke whose
  answer was lost, sent again after someone signed in, would end that newer
  sign-in (the claims scenario's `RetryDeduped` and `NoopRemembered`,
  guarding `RetryKeepsLaterSignIn`).
- **Outcome records.** A step answers success only once its outcome is
  audited. When that record fails, the change stays (revoke still retires,
  consent still stores) and the caller gets a failure; a repeat of the
  revoke records a `replayed` outcome. The sweep keeps a queue entry whose
  outcome it could not record and posts again later (a provider answers a
  second revocation of the same token with success).
- **Unusable token answers.** A 200 token answer without a non-empty bearer
  access token is refused, but any token it carries, access or refresh, is
  queued for revocation first, on exchange and on refresh alike.
- **Removal.** The registry change commits first; then the removal retires
  with a removal ticket (forgets the attempt, deletes the row, queues its
  tokens), retried with backoff. A removal that could not retire, or a
  crash, is finished by the sweep, which removes every row whose connector
  the registry no longer holds. Authorize takes a ticket before it reads the
  connector, and an attempt whose ticket a removal passed cannot start. A
  plain revoke keeps the row with its highest generation and does not
  refuse an authorize already in flight. A retry of authorize with the same
  request id answers the attempt it already opened, in any stage.
- **Ambiguous writes.** A write whose answer was lost is read back: if the
  row is the one written, it counts as stored. A confirm whose outcome stays
  unknown leaves its tokens parked: the write either released them or they
  come due at the deadline. A queue entry that cannot be opened is dropped
  with an audit record. When tokens cannot be queued at all, they are revoked
  once only if the row can be read and does not hold them; otherwise they
  are left to expire. Row writes are conditional on the revision in the
  statement itself, not only on the read before it.
- **The account must be named.** A provider that names no account (no
  verified email and no subject in an `id_token`) ends the attempt and its
  tokens are revoked: an admin cannot confirm an account they cannot see.
  `openid` is asked for whenever the authorization server offers it. This
  fails closed for providers that never send an `id_token`.
- **Pages keep their origin.** Pages send `Referrer-Policy: same-origin`, so a
  real browser's Continue and Confirm carry the gateway's `Origin` (under
  `no-referrer` Chromium sends `Origin: null`); redirects to the provider
  send no referrer. The stress step drives this path in Chromium.
- **Unreadable rows.** A row that cannot be opened (a different key, a
  different connector) loads as needing consent at its stored revision, so a
  new consent writes over it instead of failing forever.
- **Sealed rows name their connector.** The sealed body carries its
  organization and connector, so a row copied to another key does not open.
- **Bounds.** At most 32 open attempts per organization and 1024 in all.
  A removal is remembered for one attempt lifetime, longer than any
  authorize takes.
- **Not covered.** A crash between a provider's answer (an exchange or a
  rotation) and the single write that records it leaves that pair live
  until it expires. A refresh whose answer was lost leaves the rotated pair,
  which nothing saw, to the provider; the spent refresh token is queued when
  the row is retired or replaced, which revokes the family at providers
  that do so.
- **Kept sign-in.** When the server answers an unauthenticated probe but the
  row already holds a ready sign-in, `connector.authorize` answers `ready`
  with that generation, not `not_required`.
- **Store.** Until P2-3's `SecretStore` lands, the row lives in its own
  fenced SQL store, `connector_credentials`, sealed with a key file beside
  it. A deleted row keeps its revision. A shared (Postgres) deployment does
  not compose team connectors yet, so its methods answer
  `connector_store_unavailable` until KeyWrap and the cell's callback host
  (P2-H) exist.

