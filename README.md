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

Open the desktop app’s right sidebar and choose **+** to add a browser tab, or choose **Pane actions → Open browser tab** from a conversation. Enter an address such as `localhost:3000` and press Return. **Open in browser** opens the current URL in your default browser. Tabs show the site’s favicon when available. Hiding the sidebar or switching tabs keeps the page live for up to five minutes. With more than ten live views, the least recently hidden ones park first. Returning to a parked tab reloads its last URL with fresh page state and history. Closing a tab releases its webview immediately.

## Optional Nessa Cloud sign-in (free, zero telemetry)

You can use Nessa completely locally without signing in or creating an account.

**Nessa Cloud** (`Settings › Connections › Accounts › Nessa Cloud`) is an optional, free sign-in provided so you can get a seamless, zero-setup experience when:

- **Connecting your phone or paired devices across networks** over the hosted relay (`relay.nessalabs.ai:443`) without port forwarding or manual tunnels (you can also self-host a relay or opt out with `"relay": null`).
- **Receiving incoming webhook events** so your local agents can react and respond to GitHub, Linear, Stripe, Sentry, or custom HTTP webhooks—even if your Mac was temporarily asleep—without exposing a public port.

**Privacy & why sign-in is asked:**

- **Zero telemetry:** Nessa sends no usage analytics or telemetry to Nessa Cloud, and never your chats with agents or your prompts. Your files and documents go there only when you publish a page or turn on copies yourself. A copy also carries, encrypted, its comments with their authors' names, and the title and id of the chat it was made in. Signing in gives this device a token of its own, stored encrypted in your local Nessa vault. The device also signs every request with its own key, so a copied token is worth nothing without it.
- **End-to-end sealed between your devices:** Paired device traffic is end-to-end encrypted between your devices, and Nessa Cloud locks each incoming webhook for your Mac's own key as it arrives (it never stores one unlocked, and deletes it once your Mac has saved it, or after 14 days).
- **Per-account limits to prevent fraud and abuse:** Sign-in is asked on hosted endpoints solely to enforce sensible per-user limits on shared infrastructure. For webhooks, each account starts with:
  - **10,000** incoming webhooks a day (**1,000** in the first 7 days)
  - **1 MiB** for each webhook, of which at most 16 KiB go into the message
  - **50 MiB** waiting while your Mac is off, for up to **14 days**
  - about **14** webhook addresses for each account on a Mac

**Nessa Cloud and your devices.** When you sign in to Nessa Cloud on a Mac or an iPhone, Nessa Cloud keeps a short list of your signed-in devices so they can find each other: each device's public key, the relay it can be reached through, and its name and platform. Names, relays and platforms are encrypted at rest; public keys are public by design. Of your work, Nessa Cloud stores only what you publish or copy there. It keeps that encrypted at rest and opens it with its own keys, for you and the people you let in, so you can't lose it over a forgotten code. If you don't want that, keep copies off and don't publish: then it stays on your Mac. Anyone can read a public page. Your iPhone talks to your Mac end-to-end encrypted, and the relay cannot read it. Being on the list never gives a device access: your Mac asks you before any iPhone can use it. Signing out removes that device from the list, and deleting your Nessa Cloud account removes all of them. While you're signed out, Nessa makes no requests to Nessa Cloud.

## Useful commands

| Command | What it does |
| --- | --- |
| `just dev` | Start local gateway and desktop app |
| `just server` | Start local gateway only |
| `just web` | Run the UI in a browser without Tauri |
| `just release` | Build a shipping desktop bundle |
| `just specs` | Check written requirements against executed evidence with spec-test (requires uv) |
| `pnpm check` | Run formatting, lint, and test suites |

## Learn more

- [Architecture](docs/ARCHITECTURE.md)
- [Codebase structure](docs/codebase-structure.md)
- [System state atlas](docs/state/README.md)
- [Protocol & MCP catalog](protocol/README.md)
- [Contributor guide](AGENTS.md)
