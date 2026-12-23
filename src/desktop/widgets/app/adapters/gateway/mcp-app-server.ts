import {
  CallFailed,
  ConversationErrorCode,
  mcpAppDeadlines,
  mcpAppRequestProblem,
  mcpRemoteErrorDetails,
  Refusal,
  refusalCode,
  refusalDetails,
  type McpReadResourceResult,
} from "@nessa/client/internal"
import type { AppAddress, McpAppServer, ServerAnswer } from "../../application/ports"
import type { JsonObject } from "../../model/json-rpc"
import type { AppGateway } from "./app-gateway"

/** What the gateway refused, in words the app is shown. */
type Refused =
  | "declined"
  | "expired"
  | "withdrawn"
  | "not-for-app"
  | "too-large"
  | "invalid"
  | "turn-running"

/** What one of the gateway's codes comes to (gate 11: every code is placed). */
type Outcome = { readonly refused: Refused } | "busy" | "server-gone" | "failed"

/**
 * Each of the gateway's codes, as an app is answered for it: the one table,
 * for its calls to its server here and, through `answerFor`, for its
 * conversation's messages and context (`app-messages.ts`, #390).
 */
const outcomes: Readonly<Record<ConversationErrorCode, Outcome>> = {
  [ConversationErrorCode.McpApprovalDenied]: { refused: "declined" },
  [ConversationErrorCode.McpApprovalExpired]: { refused: "expired" },
  [ConversationErrorCode.McpCancelled]: { refused: "withdrawn" },
  [ConversationErrorCode.McpToolNotForApp]: { refused: "not-for-app" },
  [ConversationErrorCode.McpServerMismatch]: { refused: "not-for-app" },
  [ConversationErrorCode.McpAppUnknown]: { refused: "not-for-app" },
  [ConversationErrorCode.McpRequestTooLarge]: { refused: "too-large" },
  // No room on the app lane; nothing reached the server (L1b, A8).
  [ConversationErrorCode.TemporarilyUnavailable]: "busy",
  // The gateway judged the request itself — arguments that are no JSON
  // object, a URI that is no app's — before dispatch: the app's to fix.
  [ConversationErrorCode.InvalidRequest]: { refused: "invalid" },
  // An app's message while the agent is at work, or input waits: nothing
  // was sent, and the app may send it again once the turn is done (M11).
  [ConversationErrorCode.TurnRunning]: { refused: "turn-running" },
  [ConversationErrorCode.SelectionChanged]: "failed",
  // The server's session, or the conversation it belongs to, is gone.
  [ConversationErrorCode.McpSessionUnavailable]: "server-gone",
  [ConversationErrorCode.ConversationNotFound]: "server-gone",
  [ConversationErrorCode.ConversationDeleted]: "server-gone",
  [ConversationErrorCode.ConversationClosed]: "server-gone",
  // The server was asked and did not answer with a result; `mcp_remote_error`
  // passes on its own error when it sent one (`answerFor`).
  [ConversationErrorCode.McpTimedOut]: "failed",
  [ConversationErrorCode.McpRemoteError]: "failed",
  [ConversationErrorCode.McpResultTooLarge]: "failed",
  // The session was not reported as ended. These are a refusal, a miss, or a
  // scope the token does not carry — never "the server stopped".
  [ConversationErrorCode.McpUnauthorized]: "failed",
  [ConversationErrorCode.McpUnreachable]: "failed",
  [ConversationErrorCode.McpInsufficientScope]: "failed",
  // Nothing an app's call is answered with; failed if a gateway ever does.
  [ConversationErrorCode.AgentNotConfigured]: "failed",
  [ConversationErrorCode.AgentUnsupported]: "failed",
  [ConversationErrorCode.AgentUnavailable]: "failed",
  [ConversationErrorCode.ContextNotRestored]: "failed",
  [ConversationErrorCode.AgentExited]: "failed",
  [ConversationErrorCode.ModelUnavailable]: "failed",
  [ConversationErrorCode.ModelNotOfferedByProvider]: "failed",
  [ConversationErrorCode.ApprovalModeUnavailable]: "failed",
  [ConversationErrorCode.ApprovalModeNotApplied]: "failed",
  [ConversationErrorCode.ApprovalModeUncertain]: "failed",
  [ConversationErrorCode.ModelChangeNotApplied]: "failed",
  [ConversationErrorCode.ModelChangeUncertain]: "failed",
  [ConversationErrorCode.ApprovalRequestConflict]: "failed",
  [ConversationErrorCode.ConversationsNotConfigured]: "failed",
  [ConversationErrorCode.ChannelNotFound]: "failed",
  [ConversationErrorCode.UnknownMethod]: "failed",
  [ConversationErrorCode.ShareTargetNotPaired]: "failed",
  [ConversationErrorCode.ShareGrantChanged]: "failed",
  [ConversationErrorCode.ShareCommentOnly]: "failed",
  [ConversationErrorCode.CapabilitiesRefused]: "failed",
  [ConversationErrorCode.IdempotencyConflict]: "failed",
  [ConversationErrorCode.MessageQuotaExceeded]: "failed",
  [ConversationErrorCode.DrivePolicyUnenforceable]: "failed",
  [ConversationErrorCode.Revoked]: "failed",
  [ConversationErrorCode.RevokedAfterSave]: "failed",
  [ConversationErrorCode.UnavailableAfterSave]: "failed",
  [ConversationErrorCode.ProfileRequired]: "failed",
  [ConversationErrorCode.ProfileNotUsable]: "failed",
  [ConversationErrorCode.ModelAccountMissing]: "failed",
  [ConversationErrorCode.OwnerRequired]: "failed",
  [ConversationErrorCode.ConversationCapacity]: "failed",
  // An installed app over what it may keep or run, refused before anything
  // was written: not this lane's room, so not "busy".
  [ConversationErrorCode.AppLimitReached]: "failed",
  [ConversationErrorCode.SandboxResetDenied]: "failed",
  [ConversationErrorCode.ConversationConfigurationChanged]: "failed",
  [ConversationErrorCode.ConversationStateUnreadable]: "failed",
  [ConversationErrorCode.DeferredSourceUnavailable]: "failed",
  [ConversationErrorCode.DeferredSourceChanged]: "failed",
  [ConversationErrorCode.ConversationStorageUnavailable]: "failed",
  [ConversationErrorCode.AuditUnavailable]: "failed",
  [ConversationErrorCode.SubmissionConflict]: "failed",
  [ConversationErrorCode.SubmissionUnresolved]: "failed",
  [ConversationErrorCode.StalePermission]: "failed",
  [ConversationErrorCode.AgentStartupDeadline]: "failed",
  [ConversationErrorCode.AgentSignInRequired]: "failed",
  [ConversationErrorCode.SandboxUnavailable]: "failed",
  [ConversationErrorCode.EnvironmentNotConfigured]: "failed",
  [ConversationErrorCode.EnvironmentUnavailable]: "failed",
  [ConversationErrorCode.AgentOperationFailed]: "failed",
  [ConversationErrorCode.MethodUnavailable]: "failed",
  [ConversationErrorCode.ArtifactNotFound]: "failed",
  [ConversationErrorCode.StaleVersion]: "failed",
  [ConversationErrorCode.ReplaceRequired]: "failed",
  [ConversationErrorCode.EditNotFound]: "failed",
  [ConversationErrorCode.EditAmbiguous]: "failed",
  [ConversationErrorCode.NotADocument]: "failed",
  [ConversationErrorCode.VersionCap]: "failed",
  [ConversationErrorCode.Quota]: "failed",
  [ConversationErrorCode.OutputsFull]: "failed",
  [ConversationErrorCode.CommentTargetGone]: "failed",
  [ConversationErrorCode.RateLimited]: "failed",
  [ConversationErrorCode.SteeringUnconfirmed]: "failed",
  [ConversationErrorCode.ImageInputUnsupported]: "failed",
  [ConversationErrorCode.AttachmentNotFound]: "failed",
  [ConversationErrorCode.AttachmentUnavailable]: "failed",
  [ConversationErrorCode.AttachmentCapacity]: "failed",
  [ConversationErrorCode.AttachmentStorageUnavailable]: "failed",
  [ConversationErrorCode.AttachmentCleanupUnavailable]: "failed",
  [ConversationErrorCode.UploadTicketInvalid]: "failed",
  [ConversationErrorCode.UploadFailed]: "failed",
  [ConversationErrorCode.UnsupportedImage]: "failed",
  [ConversationErrorCode.ImageTooLarge]: "failed",
  [ConversationErrorCode.ConversationErasureIncomplete]: "failed",
  [ConversationErrorCode.AskNotSettled]: "failed",
  [ConversationErrorCode.ExplainWindowExpired]: "failed",
  [ConversationErrorCode.RuleNotFound]: "failed",
  [ConversationErrorCode.RuleStale]: "failed",
  [ConversationErrorCode.StaleRuleBasis]: "failed",
  [ConversationErrorCode.RuleLimitReached]: "failed",
  [ConversationErrorCode.RuleQuestionNotAllowed]: "failed",
  [ConversationErrorCode.AskNotReturned]: "failed",
}

/** What an app asked for: its server's tool or resource, or its conversation. */
export type Asked = "tool" | "resource" | "conversation"

/** The same words, whatever the app asked for. */
const said = (words: string): Record<Asked, string> => ({
  tool: words,
  resource: words,
  conversation: words,
})

/** What an app is told for each refusal, by what it asked for. */
const refusalWords: Record<Refused, Record<Asked, string>> = {
  declined: said("The person declined this action"),
  expired: said("No one answered in time"),
  withdrawn: said("The request was withdrawn"),
  "not-for-app": {
    tool: "This app may not use that tool",
    resource: "This app may not read that resource",
    conversation: "This app may not speak in this chat",
  },
  "too-large": said("The request is larger than the gateway accepts"),
  invalid: said("The gateway refused the request as invalid"),
  "turn-running": said("The chat is busy"),
}

const failed: ServerAnswer = { kind: "failed" }

/** The conversation is gone: a release finds nothing left to let go (M5). */
const conversationGone: ReadonlySet<string | undefined> = new Set([
  ConversationErrorCode.ConversationNotFound,
  ConversationErrorCode.ConversationDeleted,
])

const outcomeOf = (code: string | undefined): Outcome | undefined =>
  code !== undefined && Object.hasOwn(outcomes, code)
    ? outcomes[code as ConversationErrorCode]
    : undefined

/**
 * The port's answer for what a call threw: a refusal, a server gone, or a
 * failure, which is logged. Shared with the conversation's port
 * (`app-messages.ts`), so a code means one thing to an app whatever it asked.
 */
export function answerFor(error: unknown, asked: Asked): ServerAnswer {
  // Too large to send at all: the client refused it, and nothing was sent.
  if (error instanceof CallFailed && error.reason === "too_large")
    return { kind: "refused", reason: refusalWords["too-large"][asked] }
  const outcome = outcomeOf(refusalCode(error))
  if (outcome === undefined) {
    // No answer, one the client did not believe, or a fault around the call.
    // Logged as the error alone: the arguments and any ticket are not in it.
    console.error("An MCP App call failed", error)
    return failed
  }
  if (outcome === "busy") return { kind: "busy" }
  if (outcome === "server-gone") return { kind: "server-gone" }
  if (outcome === "failed") {
    const said =
      refusalCode(error) === ConversationErrorCode.McpRemoteError
        ? mcpRemoteErrorDetails(refusalDetails(error))
        : undefined
    return said
      ? { kind: "failed", error: { code: said.code, message: said.message } }
      : failed
  }
  return { kind: "refused", reason: refusalWords[outcome.refused][asked] }
}

/** The bytes as text, or `undefined` when they are not UTF-8. */
function decoded(bytes: Uint8Array): string | undefined {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes)
  } catch {
    return undefined
  }
}

/** The `ReadResourceResult` the bridge reads an app from (`model/resource.ts`): no ticket in it. */
function readResult(described: McpReadResourceResult, text: string): JsonObject {
  const { csp, permissions, domain, prefersBorder } = described
  return {
    contents: [
      {
        uri: described.uri,
        mimeType: described.mimeType,
        text,
        _meta: {
          ui: {
            csp: {
              connectDomains: [...csp.connectDomains],
              resourceDomains: [...csp.resourceDomains],
              frameDomains: [...csp.frameDomains],
              baseUriDomains: [...csp.baseUriDomains],
            },
            permissions: { ...permissions },
            ...(domain === undefined ? {} : { domain }),
            ...(prefersBorder === undefined ? {} : { prefersBorder }),
          },
        },
      },
    ],
  }
}

function releaseMayLand(error: unknown): boolean {
  if (error instanceof CallFailed) return error.reason !== "too_large"
  if (!(error instanceof Refusal)) return !(error instanceof TypeError)
  return (
    error.applied !== "no" || error.code === ConversationErrorCode.TemporarilyUnavailable
  )
}

/**
 * How long to wait before each try of a release after the first: 10.5 s of
 * waiting in all, plus each try's own request timeout. A release is
 * idempotent, so a lost or busy answer is asked again. A review the person
 * has not answered expires on its own deadline whatever happens here, and the
 * gateway withdraws a mount's reviews when its socket closes.
 */
export const releaseRetryMs: readonly number[] = Object.freeze([500, 2_000, 8_000])

export function gatewayAppServer(
  gateway: AppGateway,
  after: (ms: number, run: () => void) => () => void,
  newId: () => string,
): McpAppServer {
  return {
    // The longest the client waits for `mcp.callTool`: a review, then the call.
    callWithin: mcpAppDeadlines.callToolMs,

    async callTool(address: AppAddress, tool: string, args: JsonObject) {
      const argumentsJson = JSON.stringify(args)
      // Asked of the client, the bounds' owner, before anything is sent (A2).
      const problem =
        mcpAppRequestProblem.tool(tool) ??
        mcpAppRequestProblem.argumentsJson(argumentsJson)
      if (problem) return { kind: "refused", reason: problem }
      try {
        const { resultJson } = await gateway.callMcpAppTool({
          conversationId: address.sessionId,
          app: address.app,
          server: address.server,
          tool,
          argumentsJson,
        })
        // The client believes only one JSON object here (`mcpCallToolResult`).
        return { kind: "ok", result: JSON.parse(resultJson) as JsonObject }
      } catch (error) {
        return answerFor(error, "tool")
      }
    },

    async readResource(address: AppAddress, uri: string, signal: AbortSignal) {
      const problem = mcpAppRequestProblem.uri(uri)
      if (problem) return { kind: "refused", reason: problem }
      let described: McpReadResourceResult
      try {
        described = await gateway.getMcpAppResource({
          conversationId: address.sessionId,
          app: address.app,
          server: address.server,
          uri,
        })
      } catch (error) {
        return answerFor(error, "resource")
      }
      // The mount was released while the read was out: nothing to fetch for (R6).
      if (signal.aborted) return failed
      let bytes: Uint8Array
      try {
        // Redeemed at once, and only here: the ticket is spent whatever happens.
        bytes = await gateway.readAppResource(
          { ticket: described.ticket, size: described.size, sha256: described.sha256 },
          { signal },
        )
      } catch (error) {
        if (!(error instanceof CallFailed && error.reason === "cancelled"))
          console.error("An MCP App's resource was not fetched", error)
        return failed
      }
      const text = decoded(bytes)
      return text === undefined
        ? failed
        : { kind: "ok", result: readResult(described, text) }
    },

    async release(address: AppAddress) {
      // One teardown, one action: every try carries the same request id.
      const requestId = newId()
      let mayHaveLanded = false
      for (let tried = 0; ; tried++) {
        try {
          await gateway.releaseMcpApp(
            { conversationId: address.sessionId, app: address.app },
            { requestId },
          )
          return
        } catch (error) {
          // A conversation that is gone has no mount left to release: the
          // expected end of one, not a fault.
          if (conversationGone.has(refusalCode(error))) return
          // Until the gateway has taken it, the mount's reviews stay open,
          // so a release that may not have landed is asked again (#384's
          // rows M5 to M5e).
          mayHaveLanded ||=
            (error instanceof CallFailed || error instanceof Refusal) &&
            error.applied !== "no"
          const wait = releaseRetryMs[tried]
          if (!(mayHaveLanded || releaseMayLand(error)) || wait === undefined) throw error
          await new Promise<void>((resolve) => after(wait, resolve))
        }
      }
    },
  }
}
