import { mcpServerInspect } from "@nessa/client/internal"

export const BOAT_POLL_MS = 2_000
export const GITHUB_POLL_MS = 2_000
export const NESSA_CLOUD_POLL_MS = 2_000
export const LINKED_DEVICES_POLL_MS = 4_000
export const LINKED_DEVICES_SWITCH_WAIT_MS = 60_000
export const MCP_SERVERS_LIMITS = {
  inspectDeadlineMs: mcpServerInspect.deadlineMs,
} as const
