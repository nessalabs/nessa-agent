import {
  CallFailed,
  SessionErrorCode,
  mcpAppDeadlines,
  mcpAppRequestProblem,
  mcpRemoteErrorDetails,
  Refusal,
  refusalCode,
  refusalDetails,
  type McpAppsGetResourceResult,
} from "@nessa/client/internal"
import type { AppAddress, McpAppServer, ServerAnswer } from "../../application/ports"
import type { JsonObject } from "../../model/json-rpc"
import type { AppGateway } from "./app-gateway"

type Refused =
  | "declined"
  | "expired"
  | "withdrawn"
  | "not-for-app"
  | "too-large"
  | "invalid"
  | "turn-running"

type Outcome = { readonly refused: Refused } | "busy" | "server-gone" | "failed"

const outcomes: Readonly<Record<SessionErrorCode, Outcome>> = {
  [SessionErrorCode.McpApprovalDenied]: { refused: "declined" },
  [SessionErrorCode.McpApprovalExpired]: { refused: "expired" },
  [SessionErrorCode.McpCancelled]: { refused: "withdrawn" },
  [SessionErrorCode.McpToolNotForApp]: { refused: "not-for-app" },
  [SessionErrorCode.McpServerMismatch]: { refused: "not-for-app" },
  [SessionErrorCode.McpAppUnknown]: { refused: "not-for-app" },
  [SessionErrorCode.McpRequestTooLarge]: { refused: "too-large" },
  [SessionErrorCode.Busy]: "busy",
  [SessionErrorCode.InvalidRequest]: { refused: "invalid" },
  [SessionErrorCode.TurnRunning]: { refused: "turn-running" },
  [SessionErrorCode.SelectionChanged]: "failed",
  [SessionErrorCode.McpServerUnavailable]: "server-gone",
  [SessionErrorCode.SessionNotFound]: "server-gone",
  [SessionErrorCode.SessionDeleted]: "server-gone",
  [SessionErrorCode.SessionClosed]: "server-gone",
  [SessionErrorCode.McpTimedOut]: "failed",
  [SessionErrorCode.McpRemoteError]: "failed",
  [SessionErrorCode.McpResultTooLarge]: "failed",
  [SessionErrorCode.McpUnauthorized]: "failed",
  [SessionErrorCode.McpUnreachable]: "failed",
  [SessionErrorCode.McpInsufficientScope]: "failed",
  [SessionErrorCode.AgentNotConfigured]: "failed",
  [SessionErrorCode.DefinitionNotFound]: "failed",
  [SessionErrorCode.DefinitionNotUsable]: "failed",
  [SessionErrorCode.NotARepository]: "failed",
  [SessionErrorCode.BranchNotFound]: "failed",
  [SessionErrorCode.FolderOnOtherBranch]: "failed",
  [SessionErrorCode.OwnCopyNotMade]: "failed",
  [SessionErrorCode.AgentUnsupported]: "failed",
  [SessionErrorCode.AgentUnavailable]: "failed",
  [SessionErrorCode.ContextNotRestored]: "failed",
  [SessionErrorCode.AgentExited]: "failed",
  [SessionErrorCode.ModelUnavailable]: "failed",
  [SessionErrorCode.ModelNotOfferedByProvider]: "failed",
  [SessionErrorCode.ApprovalModeUnavailable]: "failed",
  [SessionErrorCode.ApprovalModeNotApplied]: "failed",
  [SessionErrorCode.ApprovalModeUncertain]: "failed",
  [SessionErrorCode.ModelChangeNotApplied]: "failed",
  [SessionErrorCode.ModelChangeUncertain]: "failed",
  [SessionErrorCode.RequestReused]: "failed",
  [SessionErrorCode.NotSupported]: "failed",
  [SessionErrorCode.ProjectNotFound]: "failed",
  [SessionErrorCode.DeviceNotPaired]: "failed",
  [SessionErrorCode.RevisionMoved]: "failed",
  [SessionErrorCode.ShareCommentOnly]: "failed",
  [SessionErrorCode.CapabilitiesRefused]: "failed",
  [SessionErrorCode.NoteLimitReached]: "failed",
  [SessionErrorCode.DrivePolicyUnenforceable]: "failed",
  [SessionErrorCode.Revoked]: "failed",
  [SessionErrorCode.RevokedAfterSave]: "failed",
  [SessionErrorCode.UnavailableAfterSave]: "failed",
  [SessionErrorCode.ProfileRequired]: "failed",
  [SessionErrorCode.ProfileNotUsable]: "failed",
  [SessionErrorCode.ModelAccountMissing]: "failed",
  [SessionErrorCode.OwnerRequired]: "failed",
  [SessionErrorCode.SessionLimitReached]: "failed",
  [SessionErrorCode.PluginLimitReached]: "failed",
  [SessionErrorCode.SandboxResetDenied]: "failed",
  [SessionErrorCode.SessionSetupChanged]: "failed",
  [SessionErrorCode.SessionUnreadable]: "failed",
  [SessionErrorCode.DeferredSourceUnavailable]: "failed",
  [SessionErrorCode.DeferredSourceChanged]: "failed",
  [SessionErrorCode.Unavailable]: "failed",
  [SessionErrorCode.AuditUnavailable]: "failed",
  [SessionErrorCode.SubmissionUnresolved]: "failed",
  [SessionErrorCode.StalePermission]: "failed",
  [SessionErrorCode.ViewChanged]: "failed",
  [SessionErrorCode.AgentStartupDeadline]: "failed",
  [SessionErrorCode.AgentSignInRequired]: "failed",
  [SessionErrorCode.SandboxUnavailable]: "failed",
  [SessionErrorCode.EnvironmentNotConfigured]: "failed",
  [SessionErrorCode.EnvironmentUnavailable]: "failed",
  [SessionErrorCode.AgentOperationFailed]: "failed",
  [SessionErrorCode.ArtifactNotFound]: "failed",
  [SessionErrorCode.ReplaceRequired]: "failed",
  [SessionErrorCode.EditNotFound]: "failed",
  [SessionErrorCode.EditAmbiguous]: "failed",
  [SessionErrorCode.NotADocument]: "failed",
  [SessionErrorCode.VersionLimitReached]: "failed",
  [SessionErrorCode.ArtifactLimitReached]: "failed",
  [SessionErrorCode.OutputLimitReached]: "failed",
  [SessionErrorCode.CommentTargetGone]: "failed",
  [SessionErrorCode.RateLimited]: "failed",
  [SessionErrorCode.SteeringUnconfirmed]: "failed",
  [SessionErrorCode.ImageInputUnsupported]: "failed",
  [SessionErrorCode.AttachmentNotFound]: "failed",
  [SessionErrorCode.AttachmentUnavailable]: "failed",
  [SessionErrorCode.AttachmentLimitReached]: "failed",
  [SessionErrorCode.AttachmentCleanupUnavailable]: "failed",
  [SessionErrorCode.UploadTicketInvalid]: "failed",
  [SessionErrorCode.UploadFailed]: "failed",
  [SessionErrorCode.UnsupportedImage]: "failed",
  [SessionErrorCode.ImageTooLarge]: "failed",
  [SessionErrorCode.SessionEraseIncomplete]: "failed",
  [SessionErrorCode.AskNotSettled]: "failed",
  [SessionErrorCode.ExplainWindowExpired]: "failed",
  [SessionErrorCode.RuleNotFound]: "failed",
  [SessionErrorCode.RuleBasisMoved]: "failed",
  [SessionErrorCode.RuleLimitReached]: "failed",
  [SessionErrorCode.RuleQuestionNotAllowed]: "failed",
  [SessionErrorCode.AskNotReturned]: "failed",
  [SessionErrorCode.Moved]: "failed",
}

export type Asked = "tool" | "resource" | "conversation"

const said = (words: string): Record<Asked, string> => ({
  tool: words,
  resource: words,
  conversation: words,
})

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

const conversationGone: ReadonlySet<string | undefined> = new Set([
  SessionErrorCode.SessionNotFound,
  SessionErrorCode.SessionDeleted,
])

const outcomeOf = (code: string | undefined): Outcome | undefined =>
  code !== undefined && Object.hasOwn(outcomes, code)
    ? outcomes[code as SessionErrorCode]
    : undefined

export function answerFor(error: unknown, asked: Asked): ServerAnswer {
  if (error instanceof CallFailed && error.reason === "too_large")
    return { kind: "refused", reason: refusalWords["too-large"][asked] }
  const outcome = outcomeOf(refusalCode(error))
  if (outcome === undefined) {
    console.error("An MCP App call failed", error)
    return failed
  }
  if (outcome === "busy") return { kind: "busy" }
  if (outcome === "server-gone") return { kind: "server-gone" }
  if (outcome === "failed") {
    const said =
      refusalCode(error) === SessionErrorCode.McpRemoteError
        ? mcpRemoteErrorDetails(refusalDetails(error))
        : undefined
    return said
      ? { kind: "failed", error: { code: said.code, message: said.message } }
      : failed
  }
  return { kind: "refused", reason: refusalWords[outcome.refused][asked] }
}

function decoded(bytes: Uint8Array): string | undefined {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes)
  } catch {
    return undefined
  }
}

function readResult(described: McpAppsGetResourceResult, text: string): JsonObject {
  const { csp, permissions, domain, prefersBorder } = described
  return {
    contents: [
      {
        uri: described.uri,
        mimeType: described.mediaType,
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
  return error.applied !== "no" || error.code === SessionErrorCode.Busy
}

export const releaseRetryMs: readonly number[] = Object.freeze([500, 2_000, 8_000])

export function gatewayAppServer(
  gateway: AppGateway,
  after: (ms: number, run: () => void) => () => void,
  newId: () => string,
): McpAppServer {
  return {
    callWithin: mcpAppDeadlines.callToolMs,

    async callTool(address: AppAddress, tool: string, args: JsonObject) {
      const argumentsJson = JSON.stringify(args)
      const problem =
        mcpAppRequestProblem.tool(tool) ??
        mcpAppRequestProblem.argumentsJson(argumentsJson)
      if (problem) return { kind: "refused", reason: problem }
      try {
        const { resultJson } = await gateway.callMcpAppTool({
          sessionId: address.sessionId,
          mountId: address.app,
          server: address.server,
          tool,
          argumentsJson,
        })
        return { kind: "ok", result: JSON.parse(resultJson) as JsonObject }
      } catch (error) {
        return answerFor(error, "tool")
      }
    },

    async readResource(address: AppAddress, uri: string, signal: AbortSignal) {
      const problem = mcpAppRequestProblem.uri(uri)
      if (problem) return { kind: "refused", reason: problem }
      let described: McpAppsGetResourceResult
      try {
        described = await gateway.getMcpAppResource({
          sessionId: address.sessionId,
          mountId: address.app,
          server: address.server,
          uri,
        })
      } catch (error) {
        return answerFor(error, "resource")
      }
      if (signal.aborted) return failed
      let bytes: Uint8Array
      try {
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
      const requestId = newId()
      let mayHaveLanded = false
      for (let tried = 0; ; tried++) {
        try {
          await gateway.releaseMcpApp(
            { sessionId: address.sessionId, mountId: address.app },
            { requestId },
          )
          return
        } catch (error) {
          if (conversationGone.has(refusalCode(error))) return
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
