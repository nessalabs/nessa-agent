# Web login one-time codes, session cookies, shared chats, and revocation

## User intent

The gateway's served web window rejects foreign `Host` headers (403) and redirects
`localhost` (303); one-time login codes from `nessa web link` and
`credentials.loginCode()` each sign in a fresh browser once (stripping `#login`
to `?gateway`, setting a port-scoped `HttpOnly; SameSite=Strict` cookie, and
refusing code reuse), share conversations across browsers and desktop, and revoke
independently per credential.

Sources, each quoted where a rule below rests on it:

- [Gateway entry](../../../docs/state/services/desktop/workspace/gateway-entry.md):
  one-time browser login links, host validation, session cookies, and per-session
  credential revocation.
- Tracking issue `#1974` (`#2045`, replacing the `webLogin` stress step).

## Observations and assumptions

- The test runs against a local gateway with Chromium contexts and mock Codex.

## Requirements

- **WEBLOGIN-001**: The served web window enforces Host checks and security headers, exchanges single-use login codes from `nessa web link` and `credentials.loginCode()` for port-scoped HttpOnly Strict cookies, shares conversations across browsers and desktop, and revokes each browser session independently.
  Required scenarios: web-login-code-cookie-shared-chat-and-revoke

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/web-login.ts` on a local
  world with Chromium and mock Codex. It replaces the stress step `webLogin`.

## Verification

- `verification/eval/desktop/stories/web-login.ts`
