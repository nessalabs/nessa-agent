import {
  McpServerKind,
  McpServersErrorCode,
  type McpServerListEntry,
  type McpServersAuthorizeResult,
  type McpServersRevokeResult,
  type McpServersAuditUnavailableDetails,
  type McpServersConfigTooLargeDetails,
  type McpServersInspectResult,
  type McpServersInvalidDetails,
  type McpServersListResult,
  type McpServersRevisionConflictDetails,
  type McpServersStorageUnavailableDetails,
  type McpServersWriteResult,
} from "../generated/product.js"
import { fitsProductShape } from "./product-shape.js"
import type { ProductShapeName } from "../generated/product-shapes.js"

/**
 * The answers of `mcpServers.list`, `.save`, `.remove` and `.inspect`, and
 * the details of their refusals. An answer's shape is checked against the
 * product schema where it arrives; what is left here are the rules between
 * its fields. What a server may be called, run or given is the gateway's
 * rule, and is not checked again here.
 */

/**
 * Membership of a closed set of wire codes, the one way a raw code becomes
 * one of them: `Object.values` is the set's own members, so an inherited name
 * such as `constructor` is never one.
 */
function member<T extends string>(
  table: Record<string, T>,
  value: unknown,
): T | undefined {
  return typeof value === "string" && (Object.values(table) as string[]).includes(value)
    ? (value as T)
    : undefined
}

/**
 * The mcpServers refusal code this build knows by that name, or `undefined`
 * for any other string — including codes refused before dispatch, such as
 * `forbidden`, which are the session's and not these methods'.
 */
export const mcpServersErrorCode = (code: unknown): McpServersErrorCode | undefined =>
  member(McpServersErrorCode, code)

/** The kind decides which fields an entry carries. */
function entry(item: McpServerListEntry): McpServerListEntry {
  const stdio = item.kind === McpServerKind.Stdio
  const local = [item.command, item.args, item.envNames]
  const remote = [item.id, item.url]
  if (
    (stdio ? local : remote).some((field) => field === undefined) ||
    (stdio ? remote : local).some((field) => field !== undefined)
  )
    throw new Error("Invalid MCP server entry")
  return item
}

/** The answer to `mcpServers.list`: a revision, and each server in the gateway's order. */
export function mcpServersListResult(value: unknown): McpServersListResult {
  const list = value as McpServersListResult
  list.servers.forEach(entry)
  return list
}

/** The answer to `mcpServers.authorize`. No token is in it. */
export function mcpServersAuthorizeResult(value: unknown): McpServersAuthorizeResult {
  return value as McpServersAuthorizeResult
}

/** The answer to `mcpServers.revoke`. `settled` is false while work remains. */
export function mcpServersRevokeResult(value: unknown): McpServersRevokeResult {
  return value as McpServersRevokeResult
}

/** The answer to `mcpServers.save` and `.remove`. */
export function mcpServersWriteResult(value: unknown): McpServersWriteResult {
  return value as McpServersWriteResult
}

/** The answer to `mcpServers.inspect`. `cut` is present exactly when `complete` is false. */
export function mcpServersInspectResult(value: unknown): McpServersInspectResult {
  const inspection = value as McpServersInspectResult
  if ((inspection.cut === undefined) !== inspection.complete)
    throw new Error("An inspection names a cut exactly when it is incomplete")
  return inspection
}

function details<T>(value: unknown, shape: ProductShapeName): T | undefined {
  return fitsProductShape(value, shape) ? (value as T) : undefined
}

/** `mcp_servers_invalid`'s details, or undefined when they are not that shape. */
export const mcpServersInvalidDetails = (value: unknown) =>
  details<McpServersInvalidDetails>(value, "McpServersInvalidDetails")

/** `mcp_servers_revision_conflict`'s details, or undefined when they are not that shape. */
export const mcpServersRevisionConflictDetails = (value: unknown) =>
  details<McpServersRevisionConflictDetails>(value, "McpServersRevisionConflictDetails")

/**
 * `mcp_servers_config_too_large`'s details from `mcpServers.list`, or
 * undefined when they are not that shape. A save refused on the same code
 * carries none, and neither does a config.json that itself passes 64 KiB.
 */
export const mcpServersConfigTooLargeDetails = (value: unknown) =>
  details<McpServersConfigTooLargeDetails>(value, "McpServersConfigTooLargeDetails")

/**
 * `audit_unavailable`'s details from an mcpServers method, or undefined when
 * they are not that shape. A code this build does not know, or one that is
 * audit_unavailable (never the cause of itself), leaves the details without
 * it rather than wrong.
 */
export function mcpServersAuditUnavailableDetails(
  value: unknown,
): McpServersAuditUnavailableDetails | undefined {
  const shape = "McpServersAuditUnavailableDetails"
  const whole = details<McpServersAuditUnavailableDetails>(value, shape)
  if (whole && whole.code !== McpServersErrorCode.AuditUnavailable) return whole
  if (!value || typeof value !== "object" || !("code" in value)) return whole
  const { code: _dropped, ...rest } = value as Record<string, unknown>
  return details<McpServersAuditUnavailableDetails>(rest, shape)
}

/** `mcp_servers_storage_unavailable`'s details, or undefined when they are not that shape. */
export const mcpServersStorageUnavailableDetails = (value: unknown) =>
  details<McpServersStorageUnavailableDetails>(
    value,
    "McpServersStorageUnavailableDetails",
  )
