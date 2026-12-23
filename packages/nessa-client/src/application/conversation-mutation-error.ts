import { conversationErrorCode } from "./conversation-error-code.js"
import { NessaRequestTooLargeError } from "./request-too-large-error.js"
import { NessaRpcError } from "./rpc-error.js"
import { fitsProductShape } from "../protocol/product-shape.js"
import {
  ConversationErrorCode,
  type ConversationAgentExit,
  type ConversationPermissionSelectionState,
} from "../generated/product.js"

function permissionSelection(
  cause: unknown,
): ConversationPermissionSelectionState | undefined {
  if (
    !(cause instanceof NessaRpcError) ||
    !cause.details ||
    typeof cause.details !== "object" ||
    Array.isArray(cause.details) ||
    Object.keys(cause.details).length !== 1
  )
    return undefined
  const value = (cause.details as Record<string, unknown>).selectionState
  return value === "pending" || value === "consumed" || value === "unknown"
    ? value
    : undefined
}

/** Refusals this gateway states outright, and what each one means to a person.
 *
 * Kept apart from one another rather than sharing a code: "this gateway runs no
 * conversations", "it is not set up for the agent you asked for" and "no build
 * here can open that conversation at all" are three different situations, and
 * only one of them is fixed by configuring anything. A caller told the wrong one
 * goes and changes something that was never the problem. */
const REFUSALS: Partial<Record<ConversationErrorCode, string>> = {
  // Keyed by the wire literal rather than by `ConversationErrorCode.X`, so the
  // gateway's own seam test can read this file and see each code it can send.
  conversations_not_configured: "This gateway is not set up to run conversations.",
  agent_not_configured:
    'This gateway is not set up for the agent this conversation asked for: its config.json names no runtime under that name. Add one under "agents.runtimes" and restart the gateway \u2014 from a Nessa checkout, `just server` writes one.',
  agent_unsupported:
    "This conversation runs on an agent this version of Nessa cannot open.",
  agent_unavailable:
    "This conversation's agent is not offered on this gateway right now: it is not enabled here, its launch changed since it was enabled, the catalog stopped listing it, or its program is not installed. Nothing was sent.",
  model_not_offered_by_provider:
    "The agent's account does not offer this conversation's model, so nothing was sent. Choose a model the picker offers.",
  context_not_restored:
    "The agent could not reopen this chat's saved session, so nothing was sent. Start fresh to carry the chat on in a new session that is given the earlier turns.",
  conversation_deleted:
    "This conversation was deleted. Its identity is never used again, so start a new conversation.",
  // Not a guarantee: a launch whose process could not be confirmed stopped
  // keeps its conversation blocked, and the gateway cannot tell the two apart
  // in this code. Retry is still the right next step, and normally succeeds.
  agent_startup_deadline:
    "The agent was still starting and ran out of time, so nothing was sent. Starting it is slowest the first time after an install or update, while the operating system scans the runtime. Retry normally succeeds once the runtime is warm.",
  sandbox_unavailable:
    "The gateway could not give this conversation's agent the sandbox it runs in, so the agent did not start and nothing was sent.",
  // Every gateway runs only its own agents (ADR 1417). Only a conversation an
  // older build placed on another computer is refused this way; its history
  // stays readable.
  environment_not_configured:
    "This conversation was started on another computer by an older version of Nessa. Every computer now runs its own agents, so nothing was sent. Its history is still here; start a new conversation to carry on.",
  environment_unavailable:
    "The workspace this conversation runs in could not be opened, so nothing was sent. Retry once it is available.",
  deferred_source_unavailable:
    "This conversation’s recorded version is no longer at its source. Other conversations are unchanged.",
  deferred_source_changed:
    "This conversation’s recorded version changed at its source, so it was not restored. Other conversations are unchanged.",
  // Named apart from the two codes below, which say the turn was saved.
  revoked:
    "Access changed before the message was admitted, so nothing was saved. Sending it again needs a new message.",
  revoked_after_save:
    "The message was saved, then refused because its access changed before it reached the agent. Sending it again needs a new message.",
  unavailable_after_save:
    "The message was saved, then could not be checked because its access record could not be read. Sending it again needs a new message.",
  selection_changed: "The model changed in another window.",
  share_comment_only:
    "You can comment on this chat but not send to it. Ask the owner for use access.",
  rule_not_found: "That project rule or proposal could not be found.",
  rule_stale:
    "That project rule changed since you last loaded it. Refresh and try again.",
  stale_rule_basis:
    "A cited project rule changed or was retired since this ask was prepared.",
  rule_limit_reached: "This project reached its rule or proposal limit.",
  rule_question_not_allowed:
    "A rule question cannot be opened right now for this project.",
}

/**
 * What this gateway said, if it said one of these and not something inherited.
 *
 * The code is unvalidated wire text, so it is turned into a known code before
 * it is used as a key: `code in REFUSALS` and `REFUSALS[code]` walk the
 * prototype chain, and a frame answering `toString` or `__proto__` was read as
 * a refusal this gateway had stated \u2014 which made the failure certain when the
 * client knew nothing of the kind, and put a native function where the
 * explanation belongs.
 */
function refusal(cause: unknown): string | undefined {
  const code = rejectionCode(cause)
  if (code === ConversationErrorCode.AgentExited) return exitedRefusal(cause)
  return code === undefined ? undefined : REFUSALS[code]
}

function exitedRefusal(cause: unknown): string {
  const details = cause instanceof NessaRpcError ? cause.details : undefined
  const exit: ConversationAgentExit = fitsProductShape(details, "ConversationAgentExit")
    ? (details as ConversationAgentExit)
    : {}
  const how =
    exit.code !== undefined
      ? ` (exit code ${exit.code})`
      : exit.signal !== undefined
        ? ` (signal ${exit.signal})`
        : ""
  return `Agent stopped at start${how}`
}

/**
 * The narrowed code a rejection carries, or `undefined` when the gateway
 * answered with something this build has no name for. An unknown code is never
 * certain about anything, which is why nothing below is asked about one.
 */
const rejectionCode = (cause: unknown): ConversationErrorCode | undefined =>
  cause instanceof NessaRpcError ? conversationErrorCode(cause.code) : undefined

/**
 * Whether the gateway decided this code before dispatching the command, so the
 * caller certainly still has its message and its control certainly did nothing.
 *
 * One answer for both classes, because both questions have the same answer. A
 * creation asks whether its input could already have been admitted; a control
 * asks whether it could already have been applied \u2014 and a control resolves its
 * conversation before it is dispatched, so it meets exactly the refusals a
 * creation meets and meets them just as early.
 *
 * Answered for every code in the vocabulary rather than looked up in a list of
 * the ones that are certain. The list is how `conversation_state_unreadable`
 * came to be a refusal the gateway makes before it resolves the conversation at
 * all and this client reported as uncertain: adding the code to the vocabulary
 * compiled, nobody was asked what it meant here, and two sentences the panel
 * had written for it became unreachable. A `switch` with a declared return type
 * does not compile until the next code is answered.
 *
 * `false` is the safe reading and is what anything unproven gets: it says only
 * that the outcome is unknown, which costs a caller a read rather than a
 * message. Each `true` is checked against the gateway \u2014 in `submit` the image
 * and attachment codes are all raised before `enqueue` returns a receipt, and
 * startup ends before anything reaches the provider.
 */
export function rejectedBeforeDispatch(code: ConversationErrorCode): boolean {
  switch (code) {
    case ConversationErrorCode.AgentNotConfigured:
    case ConversationErrorCode.AgentUnsupported:
    case ConversationErrorCode.AgentUnavailable:
    case ConversationErrorCode.ContextNotRestored:
    case ConversationErrorCode.ConversationsNotConfigured:
    case ConversationErrorCode.InvalidRequest:
    case ConversationErrorCode.AgentStartupDeadline:
    case ConversationErrorCode.AgentExited:
    case ConversationErrorCode.AgentSignInRequired: // the provider refused a session before any input reached it
    case ConversationErrorCode.ConversationNotFound:
    case ConversationErrorCode.ChannelNotFound:
    case ConversationErrorCode.ConversationCapacity:
    case ConversationErrorCode.ImageInputUnsupported:
    case ConversationErrorCode.AttachmentNotFound:
    case ConversationErrorCode.AttachmentUnavailable:
    case ConversationErrorCode.ModelUnavailable:
    case ConversationErrorCode.ModelNotOfferedByProvider:
    case ConversationErrorCode.ApprovalModeUnavailable:
    case ConversationErrorCode.ApprovalRequestConflict:
    case ConversationErrorCode.ModelChangeNotApplied:
    case ConversationErrorCode.SelectionChanged:
    case ConversationErrorCode.TurnRunning:
      return true
    // No lease was granted for the agent's run, so the gateway never opened a
    // provider: the refusal comes from the same startup that ends before
    // anything reaches one. The same for a conversation an older build placed
    // on another computer, or one of those builds' remote refusals — no
    // lease, nothing opened.
    case ConversationErrorCode.SandboxUnavailable:
    case ConversationErrorCode.EnvironmentNotConfigured:
    case ConversationErrorCode.EnvironmentUnavailable:
      return true
    // The gateway could not read what it saved for this conversation. It caches
    // that and answers every later command from it without opening an agent, so
    // nothing was admitted and nothing can have been applied.
    case ConversationErrorCode.ConversationStateUnreadable:
      return true
    // Opening a restored conversation asks for its recorded version before any
    // agent starts. The source is gone, or it no longer matches, so nothing
    // was fetched and nothing was applied.
    case ConversationErrorCode.DeferredSourceUnavailable:
    case ConversationErrorCode.DeferredSourceChanged:
      return true
    // A deleted conversation's identity is refused from its tombstone, which
    // the gateway reads before it resolves the conversation or admits
    // anything, so nothing was taken and nothing applied.
    case ConversationErrorCode.ConversationDeleted:
      return true
    // A share naming a credential that is not one of the owner's paired
    // devices is refused before the grant table is written. So is a share
    // whose comment or drive Cedar denied: nothing was written.
    case ConversationErrorCode.ShareTargetNotPaired:
    case ConversationErrorCode.CapabilitiesRefused:
      return true
    // A share or revoke whose expected revision the grant no longer holds is
    // refused inside the transaction that would write it, which then writes
    // nothing.
    case ConversationErrorCode.ShareGrantChanged:
    case ConversationErrorCode.ShareCommentOnly:
      return true
    // A note the conversation refused, because its request already left
    // another or its author or the conversation is at its bound, is refused
    // before anything is saved.
    case ConversationErrorCode.IdempotencyConflict:
    case ConversationErrorCode.MessageQuotaExceeded:
      return true
    // A Drive grant's message its tools could not all be checked for is
    // refused before anything of it is saved or sent.
    case ConversationErrorCode.DrivePolicyUnenforceable:
      return true
    // A Drive grant's send, or a steer that is queued rather than injected,
    // whose grant was revoked or changed before the turn was saved. Nothing
    // was saved. The command receipt is settled, so the same request is
    // answered revoked again.
    case ConversationErrorCode.Revoked:
      return true
    // An installed app over what it may keep or run is refused under its
    // gate, before the create writes a record or the message reaches the
    // agent.
    case ConversationErrorCode.AppLimitReached:
      return true
    case ConversationErrorCode.ProfileRequired:
    case ConversationErrorCode.ProfileNotUsable:
    case ConversationErrorCode.ModelAccountMissing:
    case ConversationErrorCode.OwnerRequired:
    case ConversationErrorCode.SandboxResetDenied:
    case ConversationErrorCode.AskNotSettled:
    case ConversationErrorCode.ExplainWindowExpired:
      return true
    case ConversationErrorCode.MethodUnavailable:
      return true
    // `temporarily_unavailable` is the one worth naming: a supervising task
    // also reports it when work it had already admitted was lost, so it is not
    // a refusal at all. The rest are either certainly after dispatch, or not
    // proven to be before it — `conversation_erasure_incomplete` certainly
    // after: the delete happened, and only its erasure did not finish.
    case ConversationErrorCode.UnknownMethod:
    case ConversationErrorCode.ConversationClosed:
    case ConversationErrorCode.ConversationConfigurationChanged:
    case ConversationErrorCode.ConversationStorageUnavailable:
    case ConversationErrorCode.TemporarilyUnavailable:
    case ConversationErrorCode.AuditUnavailable:
    case ConversationErrorCode.SubmissionConflict:
    case ConversationErrorCode.SubmissionUnresolved:
      return false
    // A native steer was saved, then refused because the grant moved before
    // injection. The saved attempt is settled as refused and nothing reached
    // the agent. Retrying that same execution is answered the same way and
    // is not a clean retry of a command that was never saved.
    case ConversationErrorCode.RevokedAfterSave:
      return false
    // A native steer was saved, then could not be checked because the grant
    // record could not be read before injection. The saved attempt is
    // settled as unavailable, and nothing reached the agent. Retrying that
    // same execution is answered the same way and is not a clean retry of a
    // command that was never saved.
    case ConversationErrorCode.UnavailableAfterSave:
      return false
    case ConversationErrorCode.SteeringUnconfirmed:
      return false
    case ConversationErrorCode.ArtifactNotFound:
    case ConversationErrorCode.StaleVersion:
    case ConversationErrorCode.ReplaceRequired:
    case ConversationErrorCode.EditNotFound:
    case ConversationErrorCode.EditAmbiguous:
    case ConversationErrorCode.NotADocument:
    case ConversationErrorCode.VersionCap:
    case ConversationErrorCode.Quota:
    case ConversationErrorCode.OutputsFull:
    case ConversationErrorCode.CommentTargetGone:
    case ConversationErrorCode.RateLimited:
      return false
    case ConversationErrorCode.StalePermission:
    case ConversationErrorCode.AgentOperationFailed:
    case ConversationErrorCode.AttachmentCapacity:
    case ConversationErrorCode.AttachmentStorageUnavailable:
    case ConversationErrorCode.AttachmentCleanupUnavailable:
    case ConversationErrorCode.UploadTicketInvalid:
    case ConversationErrorCode.UploadFailed:
    case ConversationErrorCode.UnsupportedImage:
    case ConversationErrorCode.ImageTooLarge:
    case ConversationErrorCode.ConversationErasureIncomplete:
    case ConversationErrorCode.ApprovalModeNotApplied:
    case ConversationErrorCode.ApprovalModeUncertain:
    case ConversationErrorCode.ModelChangeUncertain:
      return false
    // An MCP App's request refused before it took effect: for a call
    // (mcp.callTool, mcp.readResource), before anything reached its server;
    // for a message (mcp.sendMessage), before it became a turn; for a
    // context (mcp.updateModelContext), before it was held. The app, its
    // server or its tool is not one it may use, its request is too large,
    // the review it needed was denied, expired, or withdrawn while it
    // waited, or — mcp_cancelled with no review — its mount was released or
    // its opening ended first, which for a message sends nothing. The same
    // is true when the remote refused, could not be reached, or the token's
    // scope was not enough: the tool was not run.
    case ConversationErrorCode.McpAppUnknown:
    case ConversationErrorCode.McpServerMismatch:
    case ConversationErrorCode.McpToolNotForApp:
    case ConversationErrorCode.McpRequestTooLarge:
    case ConversationErrorCode.McpApprovalDenied:
    case ConversationErrorCode.McpApprovalExpired:
    case ConversationErrorCode.McpCancelled:
    case ConversationErrorCode.McpUnauthorized:
    case ConversationErrorCode.McpUnreachable:
    case ConversationErrorCode.McpInsufficientScope:
    case ConversationErrorCode.RuleNotFound:
    case ConversationErrorCode.RuleStale:
    case ConversationErrorCode.StaleRuleBasis:
    case ConversationErrorCode.RuleLimitReached:
    case ConversationErrorCode.RuleQuestionNotAllowed:
    case ConversationErrorCode.AskNotReturned:
      return true
    // Possibly after the server was asked: its session ended, it did not
    // answer in time, it answered with an error, or its answer was too large
    // to hand back — so a tool with effects may have had them.
    case ConversationErrorCode.McpSessionUnavailable:
    case ConversationErrorCode.McpTimedOut:
    case ConversationErrorCode.McpRemoteError:
    case ConversationErrorCode.McpResultTooLarge:
      return false
  }
}

const refusedAtTheDoor: ReadonlySet<string> = new Set([
  "forbidden",
  "request_too_large",
  "too_many_requests",
])

function certainlyRefused(cause: unknown): boolean {
  if (cause instanceof NessaRequestTooLargeError) return true
  if (cause instanceof NessaRpcError && refusedAtTheDoor.has(cause.code)) return true
  const code = rejectionCode(cause)
  return code !== undefined && rejectedBeforeDispatch(code)
}

/** Failed conversation creation or message admission with its original identities and a safe same-command retry. No request is replayed automatically. */
export class NessaConversationMutationError<T> extends Error {
  /** False only when the command was certainly refused before admission: by the gateway, by the window a plugin's page runs in, or here because it was too large to send. `code` may still be undefined then; `refusalCode` reads the rest. A rejected create may still have recorded the conversation's ownership; creation is idempotent by conversation ID, so repeating it is safe. */
  readonly uncertain: boolean
  /** Typed conversation rejection code. Undefined for a transport failure, and also for a gateway rejection this build does not know — including the access and routing codes the socket answers with before a conversation command is dispatched. Inspect `cause` for those. Branch on this rather than on the message. */
  readonly code: ConversationErrorCode | undefined

  constructor(
    /** Conversation whose command failed. */
    readonly conversationId: string,
    /** Stable action ID retained across retries. */
    readonly requestId: string,
    /** Stable message ID when this command targets an invocation. */
    readonly executionId: string | undefined,
    cause: unknown,
    private readonly repeat: () => Promise<T>,
    ownerAnswer = false,
  ) {
    super(refusal(cause) ?? "Conversation command failed", { cause })
    this.code = rejectionCode(cause)
    // A refusal is a decision this gateway has already made, so the command
    // never reached an agent and nothing about it is in doubt. Everything else
    // may have been admitted before the failure and is reported as uncertain.
    this.uncertain =
      !(ownerAnswer && this.code === ConversationErrorCode.StalePermission) &&
      !certainlyRefused(cause)
    this.name = "NessaConversationMutationError"
  }

  /** Retry the original immutable command after reconnecting or addressing its cause. Retains both action and execution IDs. */
  retry(): Promise<T> {
    return this.repeat()
  }
}

/** A conversation control failed. Read current state before deliberately choosing another action; replaying close could stop newer work. Permission answers retain the gateway's separate selection-state evidence. */
export class NessaConversationControlError extends Error {
  readonly uncertain: boolean
  /** Typed conversation rejection code, with the same meaning and the same limits as NessaConversationMutationError.code. */
  readonly code: ConversationErrorCode | undefined
  /** Permission-answer state reported by the gateway. Undefined for other controls or failures without trustworthy typed details. */
  readonly permissionSelection: ConversationPermissionSelectionState | undefined

  constructor(
    /** Conversation targeted by the control. */
    readonly conversationId: string,
    /** Original action identity, retained for diagnosis rather than replay. */
    readonly requestId: string,
    /** Invocation targeted by the control, if any. */
    readonly executionId: string | undefined,
    cause: unknown,
    /** Whether this command is a permission answer whose validated error details carry selection state. @internal */
    permissionAnswer = false,
    selectionControl = false,
  ) {
    // The same refusal, said the same way. `close`, `remove`, `answer`,
    // `cancel` and `reorder` all resolve the conversation before the control is
    // dispatched, so they meet exactly the refusals a creation meets — an agent
    // dropped from `config.json`, a record naming an agent this build cannot
    // open — and used to report them as an unknown outcome with no reason
    // given, in the one situation where the reason is the whole fix.
    super(
      refusal(cause) ??
        "Conversation control did not return a trustworthy acknowledgement",
      { cause },
    )
    this.permissionSelection = permissionAnswer ? permissionSelection(cause) : undefined
    this.code = rejectionCode(cause)
    const settledRefusal =
      selectionControl &&
      this.code !== undefined &&
      cause instanceof NessaRpcError &&
      fitsProductShape(cause.details, "ConversationSelectionErrorDetails")
    this.uncertain =
      !settledRefusal &&
      this.permissionSelection !== "pending" &&
      !certainlyRefused(cause)
    this.name = "NessaConversationControlError"
  }
}
