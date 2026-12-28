import type { SessionLease } from "../generated/product.js"

export function conversationLeaseStatus(
  lease: Pick<SessionLease, "state" | "cause" | "refusal" | "environment">,
): string {
  switch (lease.state) {
    case "live":
      return "Allowed to run"
    case "ending":
      return "Stopping"
    case "ended":
      switch (lease.cause) {
        case "closed":
          return "Closed"
        case "revoked":
          return "Access withdrawn"
        case "expired":
          return "Timed out"
        case "lost":
          return lease.environment === "ssh" ||
            lease.environment === "peer" ||
            lease.environment === "boat" ||
            lease.environment === "org_sandbox"
            ? "Ended when the connection to its host was lost"
            : "Ended when Nessa restarted"
        case "stopped":
          return "Stopped"
        case "idle":
          return "Paused while idle"
        case undefined:
          return "Ended"
        default: {
          const exhaustive: never = lease.cause
          return exhaustive
        }
      }
    case "interrupted":
      return "Cleanup not confirmed"
    case "refused":
      switch (lease.refusal) {
        case "sandbox_unavailable":
          return "Couldn't start: sandbox not available"
        case "environment_unreachable":
          return "Couldn't start: host not reachable"
        case "environment_version_mismatch":
          return "Couldn't start: host runs another version of Nessa"
        case "environment_busy":
          return "Couldn't start: host is serving another gateway"
        case "agent_unavailable":
          return "Couldn't start: host can't run this agent"
        case "environment_platform_unsupported":
          return "Couldn't start: Nessa can't install itself on this host's system"
        case "environment_install_failed":
          return "Couldn't start: installing Nessa on the host failed"
        case undefined:
          return "Couldn't start"
        default: {
          const exhaustive: never = lease.refusal
          return exhaustive
        }
      }
    case "unreadable":
      return "Not known"
    default: {
      const exhaustive: never = lease.state
      return exhaustive
    }
  }
}

const PEER = "peer:"

export function environmentPlace(name: string): string {
  if (name === "boat:thread") return "Cloud workspace"
  return isPairedEnvironment(name)
    ? `Paired machine ${name.slice(PEER.length, PEER.length + 8)}`
    : name
}

export function isPairedEnvironment(name: string): boolean {
  return name.startsWith(PEER)
}

export function conversationLeasePlace(
  lease: Pick<SessionLease, "environment" | "host">,
): string | undefined {
  switch (lease.environment) {
    case "boat":
      return "Cloud workspace"
    case "org_sandbox":
      return "Team sandbox"
    case "here":
      return "This computer"
    case "ssh":
      return lease.host
    case "peer":
      return lease.host === undefined ? undefined : environmentPlace(lease.host)
    case undefined:
      return undefined
    default: {
      const exhaustive: never = lease.environment
      return exhaustive
    }
  }
}
