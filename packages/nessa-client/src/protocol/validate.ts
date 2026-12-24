import { hasUniqueObjectKeys } from "./unique-json.js"
import { bounds } from "../generated/product.js"
import { frameScalars, responsePresence } from "../generated/protocol.js"
import type { EventFrame, Frame, ResFrame } from "./types.js"
import type { ConnectionReady, ConnectionChallenge } from "./product-types.js"

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

function isNonEmptyString(value: unknown): value is string {
  return typeof value === "string" && value.length > 0
}

function isPositiveInteger(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 1
}

function isNonNegativeInteger(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0
}

export function assertSessionChallenge(value: unknown): ConnectionChallenge {
  if (
    !isRecord(value) ||
    !isPositiveInteger(value.minVersion) ||
    !isPositiveInteger(value.maxVersion)
  ) {
    throw new Error("connection.challenged has invalid version range")
  }
  if (value.minVersion > value.maxVersion || !isNonEmptyString(value.nonce)) {
    throw new Error("connection.challenged is invalid")
  }
  if (!isNonNegativeInteger(value.expiresAtSeconds)) {
    throw new Error("connection.challenged has invalid expiresAtSeconds")
  }
  return value as unknown as ConnectionChallenge
}

export function assertProductSessionReady(value: unknown): ConnectionReady {
  if (!isRecord(value) || value.version !== 1) {
    throw new Error("session response has unsupported version")
  }
  for (const field of [
    "gatewayId",
    "buildVersion",
    "principalId",
    "organizationId",
    "membershipId",
    "credentialId",
    "audienceId",
  ] as const) {
    if (!isNonEmptyString(value[field]))
      throw new Error(`session response missing ${field}`)
  }
  if (value.expiresAtSeconds !== null && !isNonNegativeInteger(value.expiresAtSeconds)) {
    throw new Error("session response has invalid expiresAtSeconds")
  }
  if (value.complete !== true || !Array.isArray(value.grants)) {
    throw new Error("session response has invalid grants")
  }
  for (const grantValue of value.grants) {
    if (!isRecord(grantValue) || !isNonEmptyString(grantValue.action)) {
      throw new Error("session response has invalid grant")
    }
    const resource = grantValue.resource
    if (
      !isRecord(resource) ||
      !isNonEmptyString(resource.organizationId) ||
      resource.organizationId !== value.organizationId ||
      !isNonEmptyString(resource.id)
    ) {
      throw new Error("session response has invalid grant resource")
    }
  }
  if (!Array.isArray(value.methods) || value.methods.length > bounds.maxReadyMethods) {
    throw new Error("session response has invalid methods")
  }
  const methods = new Set<string>()
  for (const method of value.methods) {
    if (!isNonEmptyString(method) || methods.has(method)) {
      throw new Error("session response has invalid methods")
    }
    methods.add(method)
  }
  return value as unknown as ConnectionReady
}

function hasOnlyKeys(
  value: Record<string, unknown>,
  allowed: readonly string[],
): boolean {
  const keys = Object.keys(value)
  return keys.length <= allowed.length && keys.every((key) => allowed.includes(key))
}

/** Parse and validate a response frame from untrusted wire JSON. */
export function parseResponseFrame(value: unknown): ResFrame | null {
  if (!isRecord(value) || value.type !== "res") return null
  if (!hasOnlyKeys(value, ["type", "id", "ok", "payload", "error"])) return null
  if (
    typeof value.id !== "string" ||
    [...value.id].length < frameScalars.responseIdMinLength ||
    typeof value.ok !== "boolean"
  )
    return null

  const presence =
    Number(value.ok) * 4 +
    Number(Object.hasOwn(value, "payload")) * 2 +
    Number(Object.hasOwn(value, "error"))
  if (!responsePresence[presence]) return null
  if (value.ok) return value as unknown as ResFrame

  if (!isRecord(value.error)) return null
  if (
    typeof value.error.code !== "string" ||
    [...value.error.code].length < frameScalars.errorCodeMinLength
  )
    return null
  if (typeof value.error.message !== "string") return null
  return value as unknown as ResFrame
}

/** Parse and validate an event frame from untrusted wire JSON. */
export function parseEventFrame(value: unknown): EventFrame | null {
  if (!isRecord(value) || value.type !== "event") return null
  if (!hasOnlyKeys(value, ["type", "event", "payload", "seq", "stateVersion"]))
    return null
  if (
    typeof value.event !== "string" ||
    [...value.event].length < frameScalars.eventNameMinLength
  )
    return null
  if (!Object.hasOwn(value, "payload")) return null
  if (typeof value.seq !== "number" || value.seq < 0 || !Number.isInteger(value.seq)) {
    return null
  }
  if (
    typeof value.stateVersion !== "number" ||
    value.stateVersion < 0 ||
    !Number.isInteger(value.stateVersion)
  ) {
    return null
  }
  return value as unknown as EventFrame
}

/** Parse WebSocket text into a validated frame, or null when invalid. */
export function parseWireMessage(raw: string): Frame | null {
  let value: unknown
  try {
    if (!hasUniqueObjectKeys(raw)) return null
    value = JSON.parse(raw)
  } catch {
    return null
  }

  return parseResponseFrame(value) ?? parseEventFrame(value)
}
