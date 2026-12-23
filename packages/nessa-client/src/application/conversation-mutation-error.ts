import { conversationErrorCode } from "../domain/conversation-error-code.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { appliedByCause } from "./applied-by-cause.js"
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

/** Failed conversation creation or message admission with its original identities and a safe same-command retry. No request is replayed automatically. */
export class NessaConversationMutationError<T> extends Error {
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
    inDoubt = false,
  ) {
    super(refusal(cause) ?? "Conversation command failed", { cause })
    this.code = rejectionCode(cause)
    this.uncertain = inDoubt || appliedByCause(cause) !== "no"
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
    inDoubt = false,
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
    const settled =
      this.permissionSelection === "pending" ||
      (cause instanceof NessaRpcError &&
        fitsProductShape(cause.details, "ConversationSelectionErrorDetails"))
    this.uncertain = appliedByCause(cause) !== "no" || (inDoubt && !settled)
    this.name = "NessaConversationControlError"
  }
}
