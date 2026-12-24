import {
  SessionErrorCode,
  refusalCode,
  sharePage,
  toolPolicyBounds,
  type ClientGroups,
  type SessionCapability,
  type SessionShare,
  type SessionSharesCursor,
  type SessionToolPolicy,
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
const conversationFailure: Record<SessionErrorCode, SharingFailure> = {
  [SessionErrorCode.ShareTargetNotPaired]: "not-paired",
  // Cedar denied the capabilities this share would write. Nothing was
  // written. The dialog has no sentence of its own for which set was refused.
  [SessionErrorCode.CapabilitiesRefused]: "other",
  [SessionErrorCode.SandboxResetDenied]: "other",
  [SessionErrorCode.RevisionMoved]: "changed",
  [SessionErrorCode.ShareCommentOnly]: "other",
  [SessionErrorCode.InvalidRequest]: "invalid",
  [SessionErrorCode.SessionDeleted]: "deleted",
  [SessionErrorCode.SessionNotFound]: "not-found",
  [SessionErrorCode.Busy]: "busy",
  [SessionErrorCode.SessionLimitReached]: "busy",
  [SessionErrorCode.PluginLimitReached]: "busy",
  [SessionErrorCode.Unavailable]: "storage",
  [SessionErrorCode.SessionUnreadable]: "storage",
  [SessionErrorCode.DeferredSourceUnavailable]: "other",
  [SessionErrorCode.DeferredSourceChanged]: "other",
  [SessionErrorCode.AuditUnavailable]: "audit",
  [SessionErrorCode.NotSupported]: "not-configured",
  [SessionErrorCode.DrivePolicyUnenforceable]: "unenforceable",
  // Codes the share methods do not answer with: said as a refusal this
  // dialog has no words of its own for, never as one it does.
  [SessionErrorCode.AgentNotConfigured]: "other",
  [SessionErrorCode.AgentUnsupported]: "other",
  [SessionErrorCode.AgentUnavailable]: "other",
  [SessionErrorCode.ContextNotRestored]: "other",
  [SessionErrorCode.AgentExited]: "other",
  [SessionErrorCode.SandboxUnavailable]: "other",
  [SessionErrorCode.EnvironmentNotConfigured]: "other",
  [SessionErrorCode.EnvironmentUnavailable]: "other",
  [SessionErrorCode.ModelUnavailable]: "other",
  [SessionErrorCode.ModelNotOfferedByProvider]: "other",
  [SessionErrorCode.ApprovalModeUnavailable]: "other",
  [SessionErrorCode.ApprovalModeNotApplied]: "other",
  [SessionErrorCode.ApprovalModeUncertain]: "other",
  [SessionErrorCode.ModelChangeNotApplied]: "other",
  [SessionErrorCode.ModelChangeUncertain]: "other",
  [SessionErrorCode.RequestReused]: "other",
  [SessionErrorCode.TurnRunning]: "other",
  [SessionErrorCode.SelectionChanged]: "other",
  [SessionErrorCode.NotSupported]: "other",
  [SessionErrorCode.SessionClosed]: "other",
  [SessionErrorCode.SessionSetupChanged]: "other",
  [SessionErrorCode.RequestReused]: "other",
  [SessionErrorCode.SubmissionUnresolved]: "other",
  [SessionErrorCode.StalePermission]: "other",
  [SessionErrorCode.AgentStartupDeadline]: "other",
  [SessionErrorCode.AgentSignInRequired]: "other",
  [SessionErrorCode.AgentOperationFailed]: "other",
  [SessionErrorCode.SteeringUnconfirmed]: "other",
  [SessionErrorCode.ImageInputUnsupported]: "other",
  [SessionErrorCode.AttachmentNotFound]: "other",
  [SessionErrorCode.AttachmentUnavailable]: "other",
  [SessionErrorCode.AttachmentLimitReached]: "other",
  [SessionErrorCode.Unavailable]: "other",
  [SessionErrorCode.AttachmentCleanupUnavailable]: "other",
  [SessionErrorCode.UploadTicketInvalid]: "other",
  [SessionErrorCode.UploadFailed]: "other",
  [SessionErrorCode.UnsupportedImage]: "other",
  [SessionErrorCode.ImageTooLarge]: "other",
  [SessionErrorCode.SessionEraseIncomplete]: "other",
  [SessionErrorCode.McpAppUnknown]: "other",
  [SessionErrorCode.McpServerMismatch]: "other",
  [SessionErrorCode.McpToolNotForApp]: "other",
  [SessionErrorCode.McpServerUnavailable]: "other",
  [SessionErrorCode.McpApprovalDenied]: "other",
  [SessionErrorCode.McpApprovalExpired]: "other",
  [SessionErrorCode.McpCancelled]: "other",
  [SessionErrorCode.McpRequestTooLarge]: "other",
  [SessionErrorCode.McpResultTooLarge]: "other",
  [SessionErrorCode.McpTimedOut]: "other",
  [SessionErrorCode.McpRemoteError]: "other",
  [SessionErrorCode.McpUnauthorized]: "other",
  [SessionErrorCode.McpUnreachable]: "other",
  [SessionErrorCode.McpInsufficientScope]: "other",
  [SessionErrorCode.RequestReused]: "other",
  [SessionErrorCode.NoteLimitReached]: "other",
  // A Drive turn's grant moved. Sharing does not send or steer, so these
  // are not a share or an unshare.
  // A channel is named only when a conversation is made.
  [SessionErrorCode.ProjectNotFound]: "other",
  [SessionErrorCode.Revoked]: "other",
  [SessionErrorCode.RevokedAfterSave]: "other",
  [SessionErrorCode.UnavailableAfterSave]: "other",
  [SessionErrorCode.ProfileRequired]: "other",
  [SessionErrorCode.ProfileNotUsable]: "other",
  [SessionErrorCode.ModelAccountMissing]: "other",
  [SessionErrorCode.OwnerRequired]: "other",
  [SessionErrorCode.NotSupported]: "other",
  [SessionErrorCode.ArtifactNotFound]: "other",
  [SessionErrorCode.RevisionMoved]: "other",
  [SessionErrorCode.ReplaceRequired]: "other",
  [SessionErrorCode.EditNotFound]: "other",
  [SessionErrorCode.EditAmbiguous]: "other",
  [SessionErrorCode.NotADocument]: "other",
  [SessionErrorCode.VersionLimitReached]: "other",
  [SessionErrorCode.ArtifactLimitReached]: "other",
  [SessionErrorCode.OutputLimitReached]: "other",
  [SessionErrorCode.CommentTargetGone]: "other",
  [SessionErrorCode.RateLimited]: "other",
  [SessionErrorCode.AskNotSettled]: "other",
  [SessionErrorCode.ExplainWindowExpired]: "other",
  [SessionErrorCode.RuleNotFound]: "other",
  [SessionErrorCode.RevisionMoved]: "other",
  [SessionErrorCode.RuleBasisMoved]: "other",
  [SessionErrorCode.RuleLimitReached]: "other",
  [SessionErrorCode.RuleQuestionNotAllowed]: "other",
  [SessionErrorCode.AskNotReturned]: "other",
}

const sessionFailure = {
  not_allowed: "refused",
  not_signed_in: "signed-out",
} as const satisfies Record<string, SharingFailure>

/** A wire code as sharing's failure; one this build does not know is unanswered. */
function failureOfCode(code: string | undefined): SharingFailure {
  if (code === undefined) return "unanswered"
  if (Object.hasOwn(conversationFailure, code))
    return conversationFailure[code as SessionErrorCode]
  if (Object.hasOwn(sessionFailure, code))
    return sessionFailure[code as keyof typeof sessionFailure]
  return "unanswered"
}

export function failureOf(error: unknown): SharingFailure {
  return error instanceof SharingError ? error.reason : failureOfCode(refusalCode(error))
}

/** A listed policy in the model's words. */
function policyOf(policy: SessionToolPolicy): ToolPolicy {
  return policy.preset !== undefined
    ? { kind: "preset", preset: policy.preset }
    : {
        kind: "rules",
        allow: policy.allow ?? [],
        deny: policy.deny ?? [],
      }
}

/** A policy as the wire takes it. */
export function wirePolicy(policy: ToolPolicy): SessionToolPolicy {
  return policy.kind === "preset"
    ? { preset: policy.preset }
    : { allow: [...policy.allow], deny: [...policy.deny] }
}

/** The wire set for one of the three choices the dialog offers. */
function capabilitiesOf(role: ShareRole): SessionCapability[] {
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

function grantOf(share: SessionShare): ShareGrant {
  return {
    credentialId: share.credentialId,
    role: roleOf(share.capabilities),
    ...(share.policy ? { policy: policyOf(share.policy) } : {}),
    policyRevision: share.revision,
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
          let cursor: SessionSharesCursor | undefined
          let revision: number | undefined
          for (;;) {
            const page = await sharing.listGrants({
              sessionId: sessionId,
              limit: sharePage.pageSize,
              ...(cursor === undefined ? {} : { after: cursor }),
            })
            // This page was sliced with the cursor of another revision, so
            // it is not part of the list that revision names.
            if (revision !== undefined && page.changeRevision !== revision) {
              restarts += 1
              if (restarts > shareWalkRestarts)
                throw new Error("grants.list page did not advance")
              break
            }
            revision = page.changeRevision
            for (const item of page.items) {
              if (seen.has(item.credentialId) || grants.length >= sharePage.grants)
                throw new Error("grants.list page did not advance")
              seen.add(item.credentialId)
              grants.push(grantOf(item))
            }
            if (page.next === undefined) return grants
            cursor = page.next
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
            sessionId: sessionId,
            credentialId: request.credentialId,
            capabilities: capabilitiesOf(request.role),
            ...(request.policy ? { policy: wirePolicy(request.policy) } : {}),
            ifRevision: request.expectedPolicyRevision,
          },
          { requestId },
        ),
      )
      return answer.revision
    },
    unshare: (sessionId, credentialId, expectedPolicyRevision, requestId) =>
      typed(async () => {
        await (
          await connected()
        ).sharing.revokeGrant(
          { sessionId: sessionId, credentialId, ifRevision: expectedPolicyRevision },
          { requestId },
        )
      }),
  }
}
