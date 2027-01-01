import { maskRustNonCode } from "./rust-boundaries.mjs"

const CRATES = [
  "nessa-account-sign-in",
  "nessa-attachments",
  "nessa-bookmarks-store",
  "nessa-reminders-store",
  "nessa-definitions-store",
  "nessa-definitions-folders",
  "nessa-chat-definitions",
  "nessa-builders",
  "nessa-conversation",
  "nessa-conversation-local",
  "nessa-conversation-stores",
  "nessa-copies",
  "nessa-device-pairing",
  "nessa-gateway",
  "nessa-gateway-cloud",
  "nessa-gateway-desk",
  "nessa-gateway-machines",
  "nessa-gateway-people",
  "nessa-gateway-messages",
  "nessa-gateway-simulators",
  "nessa-gateway-services",
  "nessa-gateway-apis",
  "nessa-gateway-databases",
  "nessa-gateway-readers",
  "nessa-gateway-project-files",
  "nessa-gateway-project-tools",
  "nessa-gateway-chat-work",
  "nessa-gateway-sessions",
  "nessa-gateway-timers",
  "nessa-gateway-definitions",
  "nessa-gateway-work",
  "nessa-browser-session-store",
  "nessa-github-access",
  "nessa-installed-apps",
  "nessa-machine-keys",
  "nessa-mcp-authorization",
  "nessa-peer-gateways",
  "nessa-publish",
  "nessa-server",
  "nessa-services-host",
  "nessa-shared-docs",
]

const LOSES_THE_RUN = /(?<![.\w])spawn_blocking\b/

export function blockingRunViolations(path, text) {
  if (!CRATES.some((crate) => path.startsWith(`crates/${crate}/src/`))) return []
  if (!LOSES_THE_RUN.test(maskRustNonCode(text))) return []
  return [
    "tokio's spawn_blocking loses the run: use nessa_telemetry::blocking (design/features/gateway/runs.md, DEVRUN-002)",
  ]
}
