import { decodeId, encodeId } from "../../model/id-encoding"

export const LOCAL_GATEWAY_ID = "local"

export const DEFAULT_CHANNEL_ID = "gateway-conversations"

const remotePrefix = "gw:"
const rawTerminalId = /^t_[0-9a-f]{32}$/

export interface QualifiedEntityId {
  readonly gatewayId: string
  readonly rawId: string
}

export function qualifyEntityId(gatewayId: string, rawId: string): string {
  if (gatewayId === LOCAL_GATEWAY_ID) return rawId
  if (gatewayId === "") {
    throw new Error("gatewayId must not be empty")
  }
  return `${remotePrefix}${encodeId(gatewayId)}:${encodeId(rawId)}`
}

export function parseQualifiedId(id: string): QualifiedEntityId {
  const remote = parseRemoteQualifiedId(id)
  if (remote !== null) return remote
  return { gatewayId: LOCAL_GATEWAY_ID, rawId: id }
}

export function parseRemoteQualifiedId(id: string): QualifiedEntityId | null {
  if (!id.startsWith(remotePrefix)) return null
  const parts = id.slice(remotePrefix.length).split(":")
  if (parts.length !== 2) return null
  const gatewayId = decodeId(parts[0])
  const rawId = decodeId(parts[1])
  if (
    gatewayId === null ||
    rawId === null ||
    gatewayId === "" ||
    gatewayId === LOCAL_GATEWAY_ID
  ) {
    return null
  }
  return { gatewayId, rawId }
}

export function isTerminalId(id: string): boolean {
  if (rawTerminalId.test(id)) return true
  const remote = parseRemoteQualifiedId(id)
  return remote !== null && rawTerminalId.test(remote.rawId)
}

export type GatewayConnectionState =
  | "connecting"
  | "connected"
  | "reconnecting"
  | "disconnected"
  | "auth-refused"
  | "waking"
  | "refused"

export interface SshHostMetadata {
  readonly alias: string
  readonly registrationId: string
}

export interface CloudBoxMetadata {
  readonly boxId: string
  readonly cloud: "boat" | "agent37"
}

export interface GatewaySnapshot {
  readonly gatewayId: string
  readonly label: string
  readonly url: string
  readonly isLocal: boolean
  readonly status: GatewayConnectionState
  readonly detail?: string
  readonly cloudBox?: CloudBoxMetadata
  readonly sshHost?: SshHostMetadata
  readonly isOrganization?: boolean
  readonly updatedAtMs: number
}

export interface PersistedRemoteGateway {
  readonly gatewayId: string
  readonly label: string
  readonly url: string
  readonly cloudBox?: CloudBoxMetadata
  readonly sshHost?: SshHostMetadata
  readonly isOrganization?: boolean
  readonly addedAtMs: number
}

export function upsertRemoteGateway(
  entries: readonly PersistedRemoteGateway[],
  next: PersistedRemoteGateway,
): readonly PersistedRemoteGateway[] {
  const index = entries.findIndex((entry) => entry.gatewayId === next.gatewayId)
  if (index === -1) return [...entries, next]
  return entries.map((entry, at) => (at === index ? next : entry))
}

export function removeRemoteGateway(
  entries: readonly PersistedRemoteGateway[],
  gatewayId: string,
): readonly PersistedRemoteGateway[] {
  return entries.filter((entry) => entry.gatewayId !== gatewayId)
}

export function normalizeGatewayUrl(input: string): string | null {
  const trimmed = input.trim()
  if (trimmed === "") return null
  let parsed: URL
  try {
    parsed = new URL(trimmed)
  } catch {
    return null
  }
  if (parsed.username !== "" || parsed.password !== "") return null
  if (parsed.protocol === "wss:") {
    return parsed.toString()
  }
  if (parsed.protocol === "ws:") {
    const host = parsed.hostname.toLowerCase()
    if (host === "127.0.0.1" || host === "::1" || host === "[::1]") {
      return parsed.toString()
    }
    return null
  }
  return null
}

const statusLabels: Readonly<Record<GatewayConnectionState, string>> = {
  connecting: "Connecting",
  connected: "Connected",
  reconnecting: "Reconnecting",
  disconnected: "Offline",
  "auth-refused": "Re-pair required",
  waking: "Waking",
  refused: "Unavailable",
}

export function gatewayStatusLabel(status: GatewayConnectionState): string {
  return statusLabels[status]
}

export function canReconnect(
  gateway: Pick<GatewaySnapshot, "isLocal" | "status">,
): boolean {
  return (
    !gateway.isLocal &&
    gateway.status !== "connected" &&
    gateway.status !== "auth-refused"
  )
}

export function readsFrom(gateway: {
  readonly gatewayId: string
  readonly status: string
}): boolean {
  return gateway.gatewayId === LOCAL_GATEWAY_ID || gateway.status === "connected"
}

export function isDefaultChannel(channelId: string): boolean {
  return parseQualifiedId(channelId).rawId === DEFAULT_CHANNEL_ID
}
