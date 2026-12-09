# Dynamic Node app creation in Settings

## User intent

Creating a dynamic app with a Node server runtime in Settings › Workspace ›
Apps prompts the host Install confirmation dialog with the app ID and manifest,
persists the app package with `review.server.runtime === "node"` and
`review.server.entry === "server/main.mjs"`, and uninstalls cleanly when removed.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Extensions state](../../../docs/state/services/extensions/README.md)

## Requirements

- **DYNAPP-001**: Creating a Node-runtime app in Settings › Workspace › Apps confirms through the host dialog, installs with `runtime: "node"` and `entry: "server/main.mjs"`, and uninstalls cleanly.
  Required scenarios: dynamic-node-app-install-and-uninstall

## Plan

- [x] `spec-test` Eval story creating a Node-runtime dynamic app via Settings › Workspace › Apps, verifying the host confirmation dialog and `client.apps.read` review metadata, and uninstalling cleanly.

## Verification

- `verification/eval/desktop/stories/dynamic-apps-node.ts`
