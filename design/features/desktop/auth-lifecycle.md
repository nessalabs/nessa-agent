# Feature: Gateway auth and credential lifecycle

## User intent

From [bootstrap-and-diagnose-access-through-the-cli.md](../../../docs/state/services/host/startup/bootstrap-and-diagnose-access-through-the-cli.md): the local gateway rejects invalid tokens, authenticates the owner and issued credentials, rejects revoked credentials before and after a gateway restart, and returns 403 for cross-origin browser login requests lacking CSRF headers.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| AUTHSMOKE-001 | The local gateway rejects invalid tokens, authenticates owner and issued credentials, persists revocation across restarts, and returns HTTP 403 for cross-origin `POST /browser/login` without CSRF headers. | `spec-test: verification/eval/desktop/stories/auth-lifecycle.ts` |

## Scenarios

- `gateway-auth-session-credential-lifecycle-and-browser-csrf` (`AUTHSMOKE-001`): verify invalid token rejection, owner `gateway.getHealth()` and `connection.get()`, issuing and connecting with a new credential, revoking and rejecting reconnect, strict 403 on cross-origin `POST /browser/login` with `{ token: "fixture-token" }`, and revocation persistence across `world.server.restart()`.
