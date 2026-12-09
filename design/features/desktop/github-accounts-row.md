# GitHub account connection row in Settings

## User intent

Settings › Connections › Accounts shows the GitHub row signed out, displays
the device code and GitHub verification URL while connecting, transitions to
connected showing the account login, `"Connected"` status, and avatar image
requested by account ID, keeps row actions hidden at rest and visible on hover,
and returns to signed out on Disconnect.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [GitHub webhooks state](../../../docs/state/services/github-webhooks/README.md)

## Requirements

- **GHACCT-001**: The GitHub row in Settings › Connections › Accounts transitions through signed-out, connecting (showing device code and verification link), connected (showing login, avatar, and hover-revealed actions), and back to signed-out on Disconnect.
  Required scenarios: github-account-connect-hover-and-disconnect

## Plan

- [x] `spec-test` Eval story driving Settings › Connections › Accounts against a scripted `/browser/session` gateway and intercepted avatar route.

## Verification

- `verification/eval/desktop/stories/github-accounts-row.ts`
