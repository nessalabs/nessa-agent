import { conversationErrorCode } from "../domain/conversation-error-code.js"
import { appliedByCause } from "./applied-by-cause.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import {
  ConversationErrorCode,
  type McpAppReference,
  type McpRemoteErrorDetails,
} from "../generated/product.js"
import { mcpRemoteErrorDetails } from "../protocol/mcp-app-validate.js"

export class NessaMcpAppError extends Error {
  /** Typed conversation rejection code, or undefined for a transport failure, a malformed answer, or a code this build does not know. Inspect `cause` for those. */
  readonly code: ConversationErrorCode | undefined
  readonly uncertain: boolean
  /** The server's own JSON-RPC error, when `code` is `mcp_remote_error` and it sent one. Absent for an answer that was no MCP answer at all. */
  readonly remoteError: McpRemoteErrorDetails | undefined

  constructor(
    /** Conversation the app is in. */
    readonly conversationId: string,
    /** Action identity the call was sent with. */
    readonly requestId: string,
    /** The app that asked. */
    readonly app: McpAppReference,
    cause: unknown,
    inDoubt = false,
  ) {
    const code =
      cause instanceof NessaRpcError ? conversationErrorCode(cause.code) : undefined
    super(code ? `MCP App call was refused (${code})` : "MCP App call failed", { cause })
    this.code = code
    this.uncertain = inDoubt || appliedByCause(cause) !== "no"
    this.remoteError =
      code === ConversationErrorCode.McpRemoteError
        ? mcpRemoteErrorDetails((cause as NessaRpcError).details)
        : undefined
    this.name = "NessaMcpAppError"
  }
}
