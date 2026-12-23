import {
  ConversationErrorCode,
  refusalCode,
  sharePage,
  toolPolicyBounds,
  type ClientGroups,
  type ConversationCapability,
  type ConversationShare,
  type ConversationSharesCursor,
  type ConversationToolPolicy,
} from "@nessa/client/internal"
import { everyCredential, linkedDeviceOf } from "../../../adapters/linked-device"
import { SharingError, type SharingSource } from "../../application/ports"
import type {
  ShareGrant,
  ShareRequest,
  ShareRole,
  SharingChoices,
  SharingFailure,
  ToolPolicy,
} from "../../model/sharing"

/**
 * How many times a walk may start again after a later page names another
 * catalogue revision. The next drift is unanswered.
 */
const shareWalkRestarts = 2

export type SharingCalls = {
  readonly sharing: Pick<
    ClientGroups["sharing"],
    "listGrants" | "setGrant" | "revokeGrant"
  >
} & Pick<ClientGroups, "connection" | "organization">

/** Every conversation code, as what it means to sharing. */
const conversationFailure: Record<ConversationErrorCode, SharingFailure> = {
  [ConversationErrorCode.ShareTargetNotPaired]: "not-paired",
  // Cedar denied the capabilities this share would write. Nothing was
  // written. The dialog has no sentence of its own for which set was refused.
  [ConversationErrorCode.CapabilitiesRefused]: "other",
  [ConversationErrorCode.SandboxResetDenied]: "other",
  [ConversationErrorCode.ShareGrantChanged]: "changed",
  [ConversationErrorCode.ShareCommentOnly]: "other",
  [ConversationErrorCode.InvalidRequest]: "invalid",
  [ConversationErrorCode.ConversationDeleted]: "deleted",
  [ConversationErrorCode.ConversationNotFound]: "not-found",
  [ConversationErrorCode.TemporarilyUnavailable]: "busy",
  [ConversationErrorCode.ConversationCapacity]: "busy",
  [ConversationErrorCode.AppLimitReached]: "busy",
  [ConversationErrorCode.ConversationStorageUnavailable]: "storage",
  [ConversationErrorCode.ConversationStateUnreadable]: "storage",
  [ConversationErrorCode.DeferredSourceUnavailable]: "other",
  [ConversationErrorCode.DeferredSourceChanged]: "other",
  [ConversationErrorCode.AuditUnavailable]: "audit",
  [ConversationErrorCode.ConversationsNotConfigured]: "not-configured",
  [ConversationErrorCode.DrivePolicyUnenforceable]: "unenforceable",
  // Codes the share methods do not answer with: said as a refusal this
  // dialog has no words of its own for, never as one it does.
  [ConversationErrorCode.AgentNotConfigured]: "other",
  [ConversationErrorCode.AgentUnsupported]: "other",
  [ConversationErrorCode.AgentUnavailable]: "other",
  [ConversationErrorCode.ContextNotRestored]: "other",
  [ConversationErrorCode.AgentExited]: "other",
  [ConversationErrorCode.SandboxUnavailable]: "other",
  [ConversationErrorCode.EnvironmentNotConfigured]: "other",
  [ConversationErrorCode.EnvironmentUnavailable]: "other",
  [ConversationErrorCode.ModelUnavailable]: "other",
  [ConversationErrorCode.ModelNotOfferedByProvider]: "other",
  [ConversationErrorCode.ApprovalModeUnavailable]: "other",
  [ConversationErrorCode.ApprovalModeNotApplied]: "other",
  [ConversationErrorCode.ApprovalModeUncertain]: "other",
  [ConversationErrorCode.ModelChangeNotApplied]: "other",
  [ConversationErrorCode.ModelChangeUncertain]: "other",
  [ConversationErrorCode.ApprovalRequestConflict]: "other",
  [ConversationErrorCode.TurnRunning]: "other",
  [ConversationErrorCode.SelectionChanged]: "other",
  [ConversationErrorCode.UnknownMethod]: "other",
  [ConversationErrorCode.ConversationClosed]: "other",
  [ConversationErrorCode.ConversationConfigurationChanged]: "other",
  [ConversationErrorCode.SubmissionConflict]: "other",
  [ConversationErrorCode.SubmissionUnresolved]: "other",
  [ConversationErrorCode.StalePermission]: "other",
  [ConversationErrorCode.AgentStartupDeadline]: "other",
  [ConversationErrorCode.AgentSignInRequired]: "other",
  [ConversationErrorCode.AgentOperationFailed]: "other",
  [ConversationErrorCode.SteeringUnconfirmed]: "other",
  [ConversationErrorCode.ImageInputUnsupported]: "other",
  [ConversationErrorCode.AttachmentNotFound]: "other",
  [ConversationErrorCode.AttachmentUnavailable]: "other",
  [ConversationErrorCode.AttachmentCapacity]: "other",
  [ConversationErrorCode.AttachmentStorageUnavailable]: "other",
  [ConversationErrorCode.AttachmentCleanupUnavailable]: "other",
  [ConversationErrorCode.UploadTicketInvalid]: "other",
  [ConversationErrorCode.UploadFailed]: "other",
  [ConversationErrorCode.UnsupportedImage]: "other",
  [ConversationErrorCode.ImageTooLarge]: "other",
  [ConversationErrorCode.ConversationErasureIncomplete]: "other",
  [ConversationErrorCode.McpAppUnknown]: "other",
  [ConversationErrorCode.McpServerMismatch]: "other",
  [ConversationErrorCode.McpToolNotForApp]: "other",
  [ConversationErrorCode.McpSessionUnavailable]: "other",
  [ConversationErrorCode.McpApprovalDenied]: "other",
  [ConversationErrorCode.McpApprovalExpired]: "other",
  [ConversationErrorCode.McpCancelled]: "other",
  [ConversationErrorCode.McpRequestTooLarge]: "other",
  [ConversationErrorCode.McpResultTooLarge]: "other",
  [ConversationErrorCode.McpTimedOut]: "other",
  [ConversationErrorCode.McpRemoteError]: "other",
  [ConversationErrorCode.McpUnauthorized]: "other",
  [ConversationErrorCode.McpUnreachable]: "other",
  [ConversationErrorCode.McpInsufficientScope]: "other",
  [ConversationErrorCode.IdempotencyConflict]: "other",
  [ConversationErrorCode.MessageQuotaExceeded]: "other",
  // A Drive turn's grant moved. Sharing does not send or steer, so these
  // are not a share or an unshare.
  // A channel is named only when a conversation is made.
  [ConversationErrorCode.ChannelNotFound]: "other",
  [ConversationErrorCode.Revoked]: "other",
  [ConversationErrorCode.RevokedAfterSave]: "other",
  [ConversationErrorCode.UnavailableAfterSave]: "other",
  [ConversationErrorCode.ProfileRequired]: "other",
  [ConversationErrorCode.ProfileNotUsable]: "other",
  [ConversationErrorCode.ModelAccountMissing]: "other",
  [ConversationErrorCode.OwnerRequired]: "other",
  [ConversationErrorCode.MethodUnavailable]: "other",
  [ConversationErrorCode.ArtifactNotFound]: "other",
  [ConversationErrorCode.StaleVersion]: "other",
  [ConversationErrorCode.ReplaceRequired]: "other",
  [ConversationErrorCode.EditNotFound]: "other",
  [ConversationErrorCode.EditAmbiguous]: "other",
  [ConversationErrorCode.NotADocument]: "other",
  [ConversationErrorCode.VersionCap]: "other",
  [ConversationErrorCode.Quota]: "other",
  [ConversationErrorCode.OutputsFull]: "other",
  [ConversationErrorCode.CommentTargetGone]: "other",
  [ConversationErrorCode.RateLimited]: "other",
  [ConversationErrorCode.AskNotSettled]: "other",
  [ConversationErrorCode.ExplainWindowExpired]: "other",
  [ConversationErrorCode.RuleNotFound]: "other",
  [ConversationErrorCode.RuleStale]: "other",
  [ConversationErrorCode.StaleRuleBasis]: "other",
  [ConversationErrorCode.RuleLimitReached]: "other",
  [ConversationErrorCode.RuleQuestionNotAllowed]: "other",
  [ConversationErrorCode.AskNotReturned]: "other",
}

/**
 * The codes the session answers with before a share method is dispatched
 * (`credential.manage` refused, the sign-in no longer accepted), and that
 * `credential.list` and `auth.session` answer with, which are not
 * conversation codes. Those that are (`invalid_request`,
 * `temporarily_unavailable`) are the table above's.
 */
const sessionFailure = {
  forbidden: "refused",
  unauthorized: "signed-out",
} as const satisfies Record<string, SharingFailure>

/** A wire code as sharing's failure; one this build does not know is unanswered. */
function failureOfCode(code: string | undefined): SharingFailure {
  if (code === undefined) return "unanswered"
  if (Object.hasOwn(conversationFailure, code))
    return conversationFailure[code as ConversationErrorCode]
  if (Object.hasOwn(sessionFailure, code))
    return sessionFailure[code as keyof typeof sessionFailure]
  return "unanswered"
}

export function failureOf(error: unknown): SharingFailure {
  return error instanceof SharingError ? error.reason : failureOfCode(refusalCode(error))
}

/** A listed policy in the model's words. */
function policyOf(policy: ConversationToolPolicy): ToolPolicy {
  return policy.preset !== undefined
    ? { kind: "preset", preset: policy.preset }
    : {
        kind: "rules",
        allow: policy.allow ?? [],
        deny: policy.deny ?? [],
      }
}

/** A policy as the wire takes it. */
export function wirePolicy(policy: ToolPolicy): ConversationToolPolicy {
  return policy.kind === "preset"
    ? { preset: policy.preset }
    : { allow: [...policy.allow], deny: [...policy.deny] }
}

/** The wire set for one of the three choices the dialog offers. */
function capabilitiesOf(role: ShareRole): ConversationCapability[] {
  switch (role) {
    case "read":
      return ["read"]
    case "comment":
      return ["read", "comment"]
    case "drive":
      return ["read", "comment", "drive"]
  }
}

/** The dialog's choice for a wire set. Any other set is not a grant this build reads. */
function roleOf(capabilities: readonly string[]): ShareRole {
  const names = [...capabilities].sort().join("+")
  switch (names) {
    case "read":
      return "read"
    case "comment+read":
      return "comment"
    case "comment+drive+read":
      return "drive"
    default:
      throw new Error("Invalid conversation share capabilities")
  }
}

function grantOf(share: ConversationShare): ShareGrant {
  return {
    credentialId: share.credentialId,
    role: roleOf(share.capabilities),
    ...(share.policy ? { policy: policyOf(share.policy) } : {}),
    policyRevision: share.policyRevision,
    grantedAtMs: share.grantedAtMs,
  }
}

const choicesFor = (calls: SharingCalls) =>
  Promise.all([calls.connection.get(), everyCredential(calls)])

function choicesOf(
  ownCredentialId: string,
  { credentials, outdated }: Awaited<ReturnType<typeof everyCredential>>,
): SharingChoices {
  return {
    targets: credentials.flatMap((credential) => {
      const device = linkedDeviceOf(credential, ownCredentialId, outdated)
      return device?.access === "shared" ? [device] : []
    }),
    limits: toolPolicyBounds,
  }
}

/**
 * Run `call` — the connection and the gateway's calls only — its refusal as
 * a typed `SharingError`. What the window makes of an answer runs outside
 * it, so a fault of this build reaches `sharingFailure` as one and is logged.
 * An `unanswered` is logged here, with what made it so: no connection, an
 * answer the client's own validation refused, or a code this build does not
 * know. The dialog says only that no answer came.
 */
async function typed<T>(call: () => Promise<T>): Promise<T> {
  try {
    return await call()
  } catch (error) {
    const reason = failureOf(error)
    if (reason === "unanswered")
      console.warn("Sharing got no answer it could read", error)
    throw new SharingError(reason)
  }
}

export function sharingGateway(options: {
  readonly connected: () => Promise<SharingCalls>
}): SharingSource {
  const { connected } = options
  return {
    grants: (sessionId) =>
      typed(async () => {
        const { sharing } = await connected()
        let restarts = 0
        for (;;) {
          const grants: ShareGrant[] = []
          const seen = new Set<string>()
          let cursor: ConversationSharesCursor | undefined
          let revision: number | undefined
          for (;;) {
            const page = await sharing.listGrants({
              conversationId: sessionId,
              pageSize: sharePage.pageSize,
              ...(cursor === undefined ? {} : { cursor }),
            })
            // This page was sliced with the cursor of another revision, so
            // it is not part of the list that revision names.
            if (revision !== undefined && page.changeRevision !== revision) {
              restarts += 1
              if (restarts > shareWalkRestarts)
                throw new Error("conversation.shares page did not advance")
              break
            }
            revision = page.changeRevision
            for (const item of page.items) {
              if (seen.has(item.credentialId) || grants.length >= sharePage.grants)
                throw new Error("conversation.shares page did not advance")
              seen.add(item.credentialId)
              grants.push(grantOf(item))
            }
            if (page.cursor === undefined) return grants
            cursor = page.cursor
          }
        }
      }),
    async choices() {
      const [session, credentials] = await typed(async () =>
        choicesFor(await connected()),
      )
      return choicesOf(session.credentialId, credentials)
    },
    share: async (sessionId, request: ShareRequest, requestId) => {
      const answer = await typed(async () =>
        (await connected()).sharing.setGrant(
          {
            conversationId: sessionId,
            credentialId: request.credentialId,
            capabilities: capabilitiesOf(request.role),
            ...(request.policy ? { policy: wirePolicy(request.policy) } : {}),
            expectedPolicyRevision: request.expectedPolicyRevision,
          },
          { requestId },
        ),
      )
      return answer.policyRevision
    },
    unshare: (sessionId, credentialId, expectedPolicyRevision, requestId) =>
      typed(async () => {
        await (
          await connected()
        ).sharing.revokeGrant(
          { conversationId: sessionId, credentialId, expectedPolicyRevision },
          { requestId },
        )
      }),
  }
}
