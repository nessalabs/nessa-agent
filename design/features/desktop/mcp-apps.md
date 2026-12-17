# MCP Apps sandbox host view

## User intent

Opening a conversation containing an MCP App renders its `[data-app-view]` host
container cleanly without page or console errors. When a sandbox proxy is
present, its `[data-app-frame]` mounts on a distinct origin from the desktop
window; when no sandbox proxy is attached, the view surfaces an explicit status
notice rather than mounting a same-origin frame.

Sources:

- [MCP sessions state](../../../docs/state/services/mcp/sessions.md)
- [MCP App view lifecycle](../../../docs/state/services/desktop/workspace/mcp-app-view-lifecycle.md)

## Requirements

- **MCPHOST-001**: Opening the MCP App sandbox session mounts `[data-app-view]` with either cross-origin `[data-app-frame]` isolation or an explicit status notice when no sandbox proxy is attached, with zero page or console errors.
  Required scenarios: mcp-app-sandbox-view-and-origin-isolation
- **MCPHOST-002**: An app view loads with the app's first use, not with the window: while its code loads the place shows the app's name, a failed load shows the window's failure card with Try again, and Try again opens a fresh window where the app view loads, in Chromium and WebKit.
  Required scenarios: mcp-app-view-cold-load, mcp-app-view-cold-load-webkit

## Plan

- [x] `spec-test` Eval story verifying `[data-app-view]` rendering, cross-origin `[data-app-frame]` isolation (or status notice fallback), and clean error logs in the sample sandbox session.

## Verification

- `verification/eval/desktop/stories/mcp-apps.ts`
- MCPHOST-002: `verification/eval/desktop/stories/mcp-app-view-cold-load.ts` (Chromium) and `mcp-app-view-cold-load-webkit.ts` (WebKit, full tier), flow in `verification/eval/desktop/cold-load.ts`: the app view's chunk is held, then refused, then let through, and Try again's fresh window loads it.
