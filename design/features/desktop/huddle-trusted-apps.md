# Trusted MCP Apps approval and revocation

## User intent

Answering an MCP App message review with "Always allow this app" records the
choice on the gateway, lands the app-authored message in the transcript, lists
the trusted server under Settings › Access › Apps you always allow, and
revoking it sends `plugins.revokeTrust` and clears the list.

Sources:

- [MCP sessions state](../../../docs/state/services/mcp/sessions.md)
- [Desktop workspace state](../../../docs/state/services/desktop/README.md)

## Requirements

- **HUDDLE-001**: Choosing "Always allow this app" on an MCP App message review records trust, lands the app message, lists the server under Settings › Access › Apps you always allow, and revoking it removes it cleanly.
  Required scenarios: app-always-allow-and-settings-revoke

## Plan

- [x] `spec-test` Eval story verifying Always allow this app on an MCP App review and revoking the trusted server from Settings › Access.

## Verification

- `verification/eval/desktop/stories/huddle-trusted-apps.ts`
