import type { ServerHealthResult, ConnectionReady } from "@nessa/client/internal"

export type SessionPhase = "idle" | "connecting" | "reconnecting" | "ready" | "error"

export type SessionState = {
  retryRequest: number
  phase: SessionPhase
  detail: string
  hello: ConnectionReady | null
  health: ServerHealthResult | null
}

type GatewayReadySession = SessionState & {
  phase: "ready"
  hello: ConnectionReady
}

export function canUseGateway(session: SessionState): session is GatewayReadySession {
  return session.phase === "ready" && session.hello !== null
}

export function initialSessionState(): SessionState {
  return {
    retryRequest: 0,
    phase: "idle",
    detail: "Starting…",
    hello: null,
    health: null,
  }
}

export function statusLabel(state: SessionState): string {
  switch (state.phase) {
    case "idle":
    case "connecting":
      return "Connecting to the local server…"
    case "reconnecting":
      return "Reconnecting to the local server…"
    case "ready":
      return "Connected"
    case "error":
      return "Not connected"
  }
}
