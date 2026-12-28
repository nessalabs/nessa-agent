import { StageConfigError } from "./stage.js"

export function isLoopbackWebSocketUrl(url: string): boolean {
  let parsed: URL
  try {
    parsed = new URL(url)
  } catch {
    throw new StageConfigError(`invalid WebSocket url: ${url}`)
  }
  if (parsed.protocol !== "ws:" && parsed.protocol !== "wss:") {
    throw new StageConfigError(`url must use ws: or wss: (got ${parsed.protocol})`)
  }
  if (parsed.username || parsed.password) {
    throw new StageConfigError("WebSocket urls must not contain user information")
  }
  const host = parsed.hostname.replace(/^\[|\]$/g, "")
  return host === "127.0.0.1" || host === "::1"
}
