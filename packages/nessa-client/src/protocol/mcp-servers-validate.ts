import {
  McpServerKind,
  McpServersErrorCode,
  type McpServerListEntry,
  type McpServersAuditUnavailableDetails,
  type McpServersConfigTooLargeDetails,
  type McpServersCheckResult,
  type McpServersInvalidDetails,
  type McpServersListResult,
  type McpServersRevisionConflictDetails,
  type McpServersStorageUnavailableDetails,
} from "../generated/product.js"
import { fitsProductShape } from "./product-shape.js"
import type { ProductShapeName } from "../generated/product-shapes.js"

function member<T extends string>(
  table: Record<string, T>,
  value: unknown,
): T | undefined {
  return typeof value === "string" && (Object.values(table) as string[]).includes(value)
    ? (value as T)
    : undefined
}

export const mcpServersErrorCode = (code: unknown): McpServersErrorCode | undefined =>
  member(McpServersErrorCode, code)

function entry(item: McpServerListEntry): McpServerListEntry {
  const stdio = item.kind === McpServerKind.Stdio
  const local = [item.command, item.args, item.envNames]
  const remote = [item.mcpServerId, item.url]
  if (
    (stdio ? local : remote).some((field) => field === undefined) ||
    (stdio ? remote : local).some((field) => field !== undefined)
  )
    throw new Error("Invalid MCP server entry")
  return item
}

export function mcpServersListResult(value: unknown): McpServersListResult {
  const list = value as McpServersListResult
  list.items.forEach(entry)
  return list
}

export function mcpServersInspectResult(value: unknown): McpServersCheckResult {
  const inspection = value as McpServersCheckResult
  if ((inspection.cut === undefined) !== inspection.complete)
    throw new Error("An inspection names a cut exactly when it is incomplete")
  return inspection
}

function details<T>(value: unknown, shape: ProductShapeName): T | undefined {
  return fitsProductShape(value, shape) ? (value as T) : undefined
}

export const mcpServersInvalidDetails = (value: unknown) =>
  details<McpServersInvalidDetails>(value, "McpServersInvalidDetails")

export const mcpServersRevisionConflictDetails = (value: unknown) =>
  details<McpServersRevisionConflictDetails>(value, "McpServersRevisionConflictDetails")

export const mcpServersConfigTooLargeDetails = (value: unknown) =>
  details<McpServersConfigTooLargeDetails>(value, "McpServersConfigTooLargeDetails")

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

export const mcpServersStorageUnavailableDetails = (value: unknown) =>
  details<McpServersStorageUnavailableDetails>(
    value,
    "McpServersStorageUnavailableDetails",
  )
