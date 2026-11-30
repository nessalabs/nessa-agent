# Nessa

A desktop and gateway app for running AI coding agents across local, SSH, and paired machines.

Nessa gives you a fast floating chat panel (macOS menu bar or Linux floating window) backed by a local WebSocket gateway, Cedar authorization, and MCP tool/skill servers.

## What's inside

- **Desktop panel** — Tauri 2 + React 19 floating chat surface with tabs, Markdown composer, and frosted or clear modes.
- **Gateway (`nessa server`)** — owns conversations, agent sessions, workspaces, environments, and Cedar policy.
- **CLI & MCP (`nessa call`, `nessa mcp`)** — drive Nessa from scripts or external agents over MCP (with built-in SEP-2640 skills).
- **SDK (`nessa-sdk`)** — reusable Rust contracts for agent execution, MCP apps, and MCP skills.

## Quick start

Requires Node 22+, `pnpm`, Rust 1.89+, and [`just`](https://just.systems).

```bash
pnpm install
just dev
```

`just dev` starts the local gateway (provisioning local dev credentials automatically) and opens the desktop panel. To install the local Claude ACP harness once:

```bash
(cd crates/nessa-sdk/harnesses/claude-acp && npm ci --omit=dev)
```

## Browser pane

Open the desktop app’s right sidebar and choose **+** to add a browser tab, or choose **Pane Actions → Open Browser Tab** from a conversation. Enter an address such as `localhost:3000` and press Return. **Open in browser** opens the current URL in your default browser. Tabs show the site’s favicon when available. Hiding the sidebar or switching tabs keeps the page live for up to five minutes. With more than ten live views, the least recently hidden ones park first. Returning to a parked tab reloads its last URL with fresh page state and history. Closing a tab releases its webview immediately.

## Useful commands

| Command | What it does |
| --- | --- |
| `just dev` | Start local gateway and desktop app |
| `just server` | Start local gateway only |
| `just web` | Run the UI in a browser without Tauri |
| `just release` | Build a shipping desktop bundle |
| `just specs` | Check written requirements against executed evidence with spec-test (requires uv) |
| `just browser-specs` | Verify the pane and default browser on macOS with a temporary local server (requires screen recording access) |
| `pnpm check` | Run formatting, lint, and test suites |

## Learn more

- [Architecture](docs/ARCHITECTURE.md)
- [Codebase structure](docs/codebase-structure.md)
- [System state atlas](docs/state/README.md)
- [Protocol & MCP catalog](protocol/README.md)
- [Contributor guide](AGENTS.md)
