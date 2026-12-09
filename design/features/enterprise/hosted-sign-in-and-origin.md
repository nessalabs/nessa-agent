# Hosted sign-in revocation bounds and public origin

## User intent

A hosted organization gateway closes removed members' live sessions within the
directory-event bound (including after the provider forgets its event cursor
and the leader rebuilds from the member list), ends unrefreshed sessions at
token expiry while keeping refreshed sessions alive, and when served behind a
TLS front at `NESSA_PUBLIC_ORIGIN`, enforces HSTS, a `wss://` CSP, `__Host-`
Secure cookies, Host/Origin rejection (421/403), and browser sign-in over the
public origin.

Sources:
- [Hosted sign-in](../../../docs/state/services/auth/auth-hosted-sign-in.md)
- [Hosted sign-in TLA+ model](../../../docs/state/tla/services/auth/HostedSignIn.tla)

## Requirements

- **HOSTED-001**: While a burst of concurrent sign-ins runs against a hosted gateway, removing a member at the identity provider closes their session with `authorization_lost` within the event bound (both on the normal event stream and after an expired cursor forces a full membership resync) without closing unrelated sessions; an unrefreshed session ends with `credential_expired` at token expiry while a session kept fresh outlives its first token (`docs/state/services/auth/auth-hosted-sign-in.md`).
  Required scenarios: revocation-and-token-expiry-bounds
- **HOSTED-002**: With `NESSA_PUBLIC_ORIGIN` configured behind a TLS front, the gateway serves the window with HSTS and a `wss://` CSP (redirecting `/` to `/?gateway`), rejects mismatched `Host` and loopback requests with `421` (except `/health`), ignores spoofed `X-Forwarded-*`/`Forwarded` headers, issues a `__Host-` Secure `Path=/` cookie on `/browser/login` while rejecting cross-origin logins with `403`, upgrades `/browser/session` on the public origin, and completes browser sign-in at `https://<origin>/` (`docs/state/services/auth/auth-hosted-sign-in.md`).
  Required scenarios: public-origin-tls-cookies-and-window

## Plan

- [x] `eval` `hosted-revocation-delay.ts` and `hosted-public-origin.ts` in `verification/eval/enterprise/stories/` replace `revocationDelay.mjs`, `publicOrigin.mjs`, and `stress-fixtures/publicOrigin.mjs`.

## Verification

- `verification/eval/enterprise/stories/hosted-revocation-delay.ts`
- `verification/eval/enterprise/stories/hosted-public-origin.ts`
