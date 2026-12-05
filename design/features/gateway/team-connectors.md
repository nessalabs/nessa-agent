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
- **CONN-002**: A token is kept only after the admin confirms the account the provider returned, in the browser that opened the attempt's one-time start link; any other browser is refused at the confirm page and nothing is kept.
  Required scenarios: kept-after-confirm, other-session-refused, injected-account-shown
- **CONN-003**: The first callback carrying an attempt's nonce ends the attempt for every later callback, and the first arrival at the confirm page settles it, so a callback refused for its browser burns the attempt.
  Required scenarios: lure-ends-attempt, one-delivery
- **CONN-004**: A state is `<deployment>.<nonce>` and is not signed: a state naming another deployment finds no attempt there, a superseded or expired attempt finds none, and a malformed callback is refused.
  Required scenarios: other-deployment, latest-only, state-parse
- **CONN-005**: Every authorize URL carries PKCE (S256) and asks for `prompt=consent`; a provider that ignores the prompt (GitHub OAuth Apps) is held by CONN-003, not by the prompt.
  Required scenarios: consent-prompt
- **CONN-006**: A refresh writes its claim with a fenced compare-and-set before the POST and publishes only over its own claim; a claim no live flight of this process holds ends in consent, a lost or refused refresh ends in consent, a refresh that was not sent clears its claim, and concurrent callers share one refresh.
  Required scenarios: leader-change, single-flight, lost-refresh, not-sent, rejected-generation, own-claim
- **CONN-007**: The credential row is compared and fenced on every write and sealed at rest, a deleted row keeps its revision, and revoke deletes the row and tells the provider.
  Required scenarios: sqlite-fence, revoke

## Plan

- [x] `domain` `ConnectorRow` (claim, publish, orphaned claim) and `ConsentAttempts` (start, open, deliver, arrive, confirm, cancel, expiry).
- [x] `store` `ConnectorCredentials` over its own fenced SQL store, `connector_credentials`, with the body sealed by a local key file, until P2-3's `SecretStore` replaces it.
- [x] `owner` `TeamConnectorOwner`: authorize (discovery, registration, attempt), the consent pages, confirm, bearer with single-flight refresh, revoke.
- [x] `wire` `connector.authorize` and `connector.revoke` moved out of `pending-wire.json`; `connector.list` reports the credential status and generation; `connector.remove` deletes the credential.
- [x] `stress` `connectorRefresh` drives the consent half end to end in a browser-like cookie jar against a fake HTTPS provider.
- [ ] `relay` Relay admission per profile, `connector.use` at each call, refresh through real turns, GitHub App installation tokens, `teamConnectorsOnly` (next PR).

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

## Verification

- `spec_conn_002_*` to `spec_conn_007_*` in `crates/nessa-mcp-authorization/tests/team/mod.rs`.
- Stress step `connectorRefresh`.
- Model rules checked by the state-models job's negative controls in `scripts/state-docs/probes/connector-refresh.mjs`.
