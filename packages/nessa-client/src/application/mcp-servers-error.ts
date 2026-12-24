import {
  McpServersErrorCode,
  type McpRemoteErrorDetails,
  type McpServersAuditUnavailableDetails,
  type McpServersConfigTooLargeDetails,
  type McpServersInvalidDetails,
  type McpServersRevisionConflictDetails,
  type McpServersStorageUnavailableDetails,
} from "../generated/product.js"
import { refusalCode, refusalDetails } from "./refusal-code.js"
import { mcpRemoteErrorDetails } from "../protocol/mcp-app-validate.js"
import {
  mcpServersAuditUnavailableDetails,
  mcpServersConfigTooLargeDetails,
  mcpServersErrorCode,
  mcpServersInvalidDetails,
  mcpServersRevisionConflictDetails,
  mcpServersStorageUnavailableDetails,
} from "../protocol/mcp-servers-validate.js"

/**
 * What the gateway refused an mcpServers method with: its code, and for the
 * codes that carry them, their details, typed for that code. Details that are
 * not their code's shape are `undefined` — the refusal without its
 * explanation, not a different refusal.
 */
export type McpServersRefusal =
  | {
      code: typeof McpServersErrorCode.McpServerInvalid
      details: McpServersInvalidDetails | undefined
    }
  | {
      code: typeof McpServersErrorCode.McpConfigMoved
      details: McpServersRevisionConflictDetails | undefined
    }
  | {
      code: typeof McpServersErrorCode.AuditUnavailable
      details: McpServersAuditUnavailableDetails | undefined
    }
  | {
      code: typeof McpServersErrorCode.McpConfigUnavailable
      details: McpServersStorageUnavailableDetails | undefined
    }
  | {
      code: typeof McpServersErrorCode.McpServerRemoteError
      details: McpRemoteErrorDetails | undefined
    }
  | {
      /**
       * Details only on `mcpServers.list`, whose stored list would not fit one
       * frame: the revision a remove by name needs. A save refused so, or a
       * config.json that itself passes 64 KiB, carries none.
       */
      code: typeof McpServersErrorCode.McpConfigTooLarge
      details: McpServersConfigTooLargeDetails | undefined
    }
  | {
      code: Exclude<
        McpServersErrorCode,
        | typeof McpServersErrorCode.McpServerInvalid
        | typeof McpServersErrorCode.McpConfigMoved
        | typeof McpServersErrorCode.AuditUnavailable
        | typeof McpServersErrorCode.McpConfigUnavailable
        | typeof McpServersErrorCode.McpServerRemoteError
        | typeof McpServersErrorCode.McpConfigTooLarge
      >
      details?: undefined
    }

export function mcpServersRefusal(error: unknown): McpServersRefusal | undefined {
  const code = mcpServersErrorCode(refusalCode(error))
  const details = refusalDetails(error)
  switch (code) {
    case undefined:
      return undefined
    case McpServersErrorCode.McpServerInvalid:
      return { code, details: mcpServersInvalidDetails(details) }
    case McpServersErrorCode.McpConfigMoved:
      return { code, details: mcpServersRevisionConflictDetails(details) }
    case McpServersErrorCode.AuditUnavailable:
      return { code, details: mcpServersAuditUnavailableDetails(details) }
    case McpServersErrorCode.McpConfigUnavailable:
      return { code, details: mcpServersStorageUnavailableDetails(details) }
    case McpServersErrorCode.McpServerRemoteError:
      return { code, details: mcpRemoteErrorDetails(details) }
    case McpServersErrorCode.McpConfigTooLarge:
      return { code, details: mcpServersConfigTooLargeDetails(details) }
    default:
      return { code }
  }
}
