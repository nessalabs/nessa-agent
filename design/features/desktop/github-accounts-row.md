# GitHub account connection row in Settings

## User intent

Settings › Connections › Accounts shows the GitHub row signed out, displays
the device code and GitHub verification URL while connecting, transitions to
connected showing the account login and avatar image requested by account ID,
with Disconnect and a row to choose repositories, and returns to signed out on Disconnect.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [GitHub webhooks state](../../../docs/state/services/github-webhooks/README.md)

## Requirements

- **GHACCT-001**: The GitHub row in Settings › Connections › Accounts transitions through signed-out, connecting (showing device code and verification link), connected (showing login, avatar, Disconnect, and a row that opens the choice of repositories), and back to signed-out on Disconnect. Every Accounts row that has one button or menu at its end gives it the same size and the same two edges.
  Required scenarios: github-account-connect-and-disconnect

## Plan

- [x] `spec-test` Eval story driving Settings › Connections › Accounts against a scripted `/browser/session` gateway and intercepted avatar route.

## Verification

- `verification/eval/desktop/stories/github-accounts-row.ts`
