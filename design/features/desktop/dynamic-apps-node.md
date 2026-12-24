# Dynamic Node app creation in Settings

## User intent

Adding a dynamic app with a Node server runtime from Settings › Plugins opens
its setup sheet, tells the host what was set up with the app ID and digest,
persists the app package with `review.server.runtime === "node"` and
`review.server.entry === "server/main.mjs"`, and uninstalls cleanly when removed.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Extensions state](../../../docs/state/services/extensions/README.md)

## Requirements

- **DYNAPP-001**: Adding a Node-runtime app from Settings › Plugins tells the host what was set up, installs with `runtime: "node"` and `entry: "server/main.mjs"`, and uninstalls cleanly.
  Required scenarios: dynamic-node-app-install-and-uninstall

## Plan

- [x] `spec-test` Eval story adding a Node-runtime dynamic app via Settings › Plugins, verifying what the host was told and `client.plugins.getPackage` review metadata, and uninstalling cleanly.

## Verification

- `verification/eval/desktop/stories/dynamic-apps-node.ts`
