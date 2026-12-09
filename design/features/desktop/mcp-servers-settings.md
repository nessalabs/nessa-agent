# MCP servers settings add, edit with preserved secret, and remove

## User intent

Opening Settings › Connections › MCP servers loads without prompting for a vault
passphrase, allows adding a local MCP server with a secret environment variable
saved to `config.json` without rendering the secret in the page DOM, keeps the
command read-only and preserves the stored secret when Replace is left empty on
Edit, removes the server after confirmation, and leaves chat turns working.

Sources, each quoted where a rule below rests on it:

- [Manage MCP integrations](../../../docs/state/services/desktop/workspace/manage-mcp-integrations.md):
  adding, editing, preserving stored secret values, and removing MCP servers in
  Settings.
- Tracking issue `#1974` (`#2045`, replacing the `mcp` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with mock Codex.

## Requirements

- **MCPSET-001**: Adding a local MCP server with a secret variable persists it to `config.json` without exposing the secret in the page, editing keeps the command read-only and preserves the secret when Replace is left empty, removing deletes it after confirmation, and subsequent chat turns still succeed.
  Required scenarios: mcp-server-add-edit-preserve-secret-and-remove

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/mcp-servers-settings.ts` on
  a local world with the Chromium window and mock Codex. It replaces the stress
  step `mcp`.

## Verification

- `verification/eval/desktop/stories/mcp-servers-settings.ts`
