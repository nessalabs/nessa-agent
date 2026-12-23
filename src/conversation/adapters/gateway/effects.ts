import {
  clientDueAtMs,
  executionTargetConversation,
  conversationErrorCode,
  CallFailed,
  conversationCommandFailed,
  conversationControlUnanswered,
  conversationRefusalText,
  endedCall,
  NessaRpcError,
  type Refusal,
  refusalCode,
  reviewSelection,
  questionDetails,
  reviewDetails,
  type ConversationErrorCode,
  type ConversationView as GatewayConversationView,
  type ConversationViewCursor,
  type NessaClient,
  type QuestionDetail,
  type ReviewDetail,
} from "@nessa/client/internal"
import type { ConversationView } from "../../application/view"
import {
  ControlFailedError,
  ConversationReadFailedError,
  ConversationUnavailableError,
  SubmissionRefusedError,
  type ControlOutcome,
  type ConversationEffects,
} from "../../application/ports"
import {
  usageLimitOnClientClock,
  type CommandFailure,
  type ConversationSelection,
  type ReadFailure,
} from "../../model"
import { heldFileReader } from "./held-files"
import { stageImage } from "./stage-image"
import { shownNote } from "./notes"
import { sharedListFollows } from "./shared-list-follow"

export { BUSY_RETRY_DELAYS_MS } from "./stage-image"

export type ChatConnection = Pick<
  NessaClient,
  "calls" | "chat" | "files" | "connectionState"
> & {
  readonly subscriptions: Pick<NessaClient["subscriptions"], "list" | "view">
}

/**
 * The gateway's view as the panel's own, received at `receivedAtMs` on the
 * panel's clock. Each deadline's `dueAtMs` is the gateway's clock's; here, and
 * only here, it becomes the panel's (`clientDueAtMs`), so a countdown read
 * against the panel's clock does not move with the difference between the two
 * machines' clocks.
 */
export function conversationView(
  {
    serverNowMs,
    permissions: listed,
    questions: listedQuestions,
    ...value
  }: GatewayConversationView,
  receivedAtMs: number,
  details: readonly ReviewDetail[] = [],
  questionDetails: readonly QuestionDetail[] = [],
): ConversationView {
  const features = value.capabilities.agentFeatures
  // A listed review or question is shown once what it shows has been read
  // whole from its live owner (`reviewDetails`, `questionDetails`); until
  // then it waits, offering no answer.
  const read = new Map(details.map((detail) => [detail.entry.review, detail]))
  const loaded = listed.flatMap((entry) => {
    const detail = read.get(entry.review)
    return detail?.state === "loaded" ? [detail.shown] : []
  })
  const asked = new Map(questionDetails.map((detail) => [detail.entry.question, detail]))
  return {
    ...value,
    messages: value.messages.map((message) => {
      const limit = message.usageLimit
      if (limit?.resetsAtMs === undefined) return message
      return {
        ...message,
        usageLimit: usageLimitOnClientClock(limit, serverNowMs, receivedAtMs),
      }
    }),
    questionsWaiting: listedQuestions.flatMap((entry) => {
      const detail = asked.get(entry.question)
      return detail?.state === "loaded"
        ? []
        : [
            {
              question: entry.question,
              message: entry.message,
              failed: detail?.state === "failed",
            },
          ]
    }),
    questions: listedQuestions.flatMap((entry) => {
      const detail = asked.get(entry.question)
      return detail?.state === "loaded" ? [detail.shown] : []
    }),
    reviewsWaiting: listed.flatMap((entry) => {
      const detail = read.get(entry.review)
      return detail?.state === "loaded"
        ? []
        : [
            {
              review: entry.review,
              toolName: entry.toolName,
              failed: detail?.state === "failed",
            },
          ]
    }),
    permissions: loaded.map((permission) =>
      permission.deadline === undefined
        ? permission
        : {
            ...permission,
            deadline: {
              ...permission.deadline,
              dueAtMs: clientDueAtMs(
                permission.deadline.dueAtMs,
                serverNowMs,
                receivedAtMs,
              ),
            },
          },
    ),
    // What a person is shown of each, and what reads its bytes back; the
    // lease it was published under is the gateway's record, not the panel's.
    artifacts: value.artifacts.map((artifact) => ({
      name: artifact.name,
      digest: artifact.digest,
      mimeType: artifact.mimeType,
      size: artifact.size,
      ...(artifact.executionId === undefined
        ? {}
        : { executionId: artifact.executionId }),
    })),
    notes: value.notes.map(shownNote),
    unreadable: value.unreadable.map((part) => ({
      id: part.id,
      ...(part.afterExecutionId === undefined
        ? {}
        : { afterExecutionId: part.afterExecutionId }),
    })),
    unreadableTruncated: value.unreadableTruncated,
    capabilities: {
      queue: value.capabilities.queue,
      steer: value.capabilities.steer,
      resume: value.capabilities.resume,
      permissions: value.capabilities.permissions,
      imageInput: value.capabilities.imageInput,
      agentFeatures: {
        permissionDenial: features.permissionDenial,
        nativeHookSuppression: features.nativeHookSuppression,
        nativeHooks: features.nativeHooks,
        compactionReporting: features.compactionReporting,
        modelSwitchReporting: features.modelSwitchReporting,
        permissionDeferral: features.permissionDeferral,
        elicitationForwarding: features.elicitationForwarding,
        preToolPolicy: features.preToolPolicy,
        policyEndTurn: features.policyEndTurn,
        policyCloseSession: features.policyCloseSession,
        incomingElicitation: features.incomingElicitation,
      },
    },
  }
}

/**
 * The gateway's codes, as the words this panel has for them. One table for
 * every conversation command, because a code means the same thing whichever
 * command met it — except where a command's own contract says more: `delete`
 * reads its own codes (see `delete` below), which only it raises.
 *
 * A code that is not here keeps the client's own sentence and reaches the panel
 * with no typed reason at all, which is what an unknown answer deserves: only
 * these change what the panel says or does about a failure.
 *
 * "Whichever command" is about meaning, not reach: `attachment_cleanup_unavailable`
 * means the same thing wherever it appears, and the gateway raises it only when
 * closing a conversation — `ConversationError::AttachmentRelease` is built in
 * the close path alone, from the arm where the close itself succeeded.
 */
const failures: Partial<Record<ConversationErrorCode, CommandFailure>> = {
  image_input_unsupported: "image-input-unsupported",
  attachment_not_found: "attachment-not-found",
  attachment_unavailable: "attachment-unavailable",
  attachment_cleanup_unavailable: "attachment-cleanup-unavailable",
  conversation_not_found: "conversation-not-found",
  conversation_capacity: "conversation-capacity",
  app_limit_reached: "app-limit-reached",
  sandbox_reset_denied: "invalid-request",
  agent_not_configured: "agent-not-configured",
  agent_unsupported: "agent-unsupported",
  agent_unavailable: "agent-unavailable",
  context_not_restored: "context-not-restored",
  model_unavailable: "model-unavailable",
  model_not_offered_by_provider: "model-not-offered",
  selection_changed: "selection-changed",
  approval_mode_unavailable: "approval-mode-unavailable",
  approval_mode_not_applied: "approval-mode-not-applied",
  approval_mode_uncertain: "approval-mode-uncertain",
  // A model-control refusal never answers submit; that is a different command.
  model_change_not_applied: "invalid-request",
  explain_window_expired: "invalid-request",
  ask_not_settled: "invalid-request",
  rule_not_found: "invalid-request",
  rule_stale: "invalid-request",
  stale_rule_basis: "invalid-request",
  rule_limit_reached: "invalid-request",
  rule_question_not_allowed: "invalid-request",
  ask_not_returned: "invalid-request",
  approval_request_conflict: "approval-request-conflict",
  turn_running: "turn-running",
  conversations_not_configured: "conversations-not-configured",
  channel_not_found: "channel-not-found",
  agent_startup_deadline: "agent-startup-deadline",
  agent_exited: "agent-exited",
  agent_sign_in_required: "agent-sign-in-required",
  sandbox_unavailable: "sandbox-unavailable",
  environment_not_configured: "environment-not-configured",
  environment_unavailable: "environment-unavailable",
  conversation_state_unreadable: "conversation-state-unreadable",
  // Opening a restored conversation asks for its recorded version before any
  // message is taken. The source is gone, or it no longer matches, so the
  // command was not admitted.
  deferred_source_unavailable: "source-gone",
  deferred_source_changed: "source-changed",
  invalid_request: "invalid-request",
  conversation_deleted: "conversation-deleted",
  // Answer only `conversation.share` and `.unshare`, which the panel never
  // sends; one that met a command would be a request this panel had no
  // business making.
  share_target_not_paired: "invalid-request",
  share_grant_changed: "invalid-request",
  share_comment_only: "share-comment-only",
  // Cedar denied the capabilities a share would write. Nothing was written.
  // The panel does not send that share; one that met another command is a
  // request it had no business making.
  capabilities_refused: "invalid-request",
  // Answer only `conversation.message`, which the panel does not send yet;
  // either meeting another command is a request it had no business making.
  idempotency_conflict: "invalid-request",
  message_quota_exceeded: "invalid-request",
  // Answers only a Drive grant's send or steer, which the panel, as the
  // owner, never makes.
  drive_policy_unenforceable: "invalid-request",
  // A Drive grant's send or steer refused because the grant was revoked or
  // changed before the turn was saved. The panel, as the owner, never sends one.
  revoked: "invalid-request",
  // A native steer saved, then refused because the grant moved before
  // injection. The panel, as the owner, never sends one.
  revoked_after_save: "invalid-request",
  // A native steer saved, then unchecked because the grant record could not
  // be read. The panel, as the owner, never sends one.
  unavailable_after_save: "invalid-request",
  profile_required: "invalid-request",
  profile_not_usable: "invalid-request",
  model_account_missing: "invalid-request",
  owner_required: "invalid-request",
  method_unavailable: "invalid-request",
  artifact_not_found: "invalid-request",
  stale_version: "invalid-request",
  replace_required: "invalid-request",
  edit_not_found: "invalid-request",
  edit_ambiguous: "invalid-request",
  not_a_document: "invalid-request",
  version_cap: "invalid-request",
  quota: "invalid-request",
  outputs_full: "invalid-request",
  comment_target_gone: "invalid-request",
  rate_limited: "invalid-request",
}

/**
 * The gateway's codes, as the words this panel has for a failed *read*.
 *
 * A separate table from `failures` because a read asks a different question of
 * the same codes. Nothing was submitted and nothing was changed, so "was it
 * applied" has no meaning here; all that is left is whether the gateway will
 * ever serve this conversation again, which is what {@link ReadFailure} answers.
 * The codes that decide it are named; everything else — every other
 * code the read path can raise, the socket's own access and routing codes, a
 * transport failure, a view the client would not validate, and any code this
 * build has never heard of — is `unavailable`.
 *
 * `temporarily_unavailable` and `agent_startup_deadline` are deliberately not
 * here, although both read as "not yet". The gateway retains a conversation's
 * slot when a failed launch could not be confirmed stopped, and answers every
 * later read from the cached failure without attempting the provider again, so
 * the same two codes also carry "blocked until this gateway restarts" — and the
 * gateway cannot tell the two apart in the code it sends. See {@link
 * ReadFailure} for the evidence. Nothing here may promise a recovery on their
 * behalf.
 */
const readFailures: Record<ConversationErrorCode, ReadFailure> = {
  conversation_configuration_changed: "configuration-changed",
  // Listed for the same reason as the one above it, and not for the reason the
  // two named below the table are left out: the gateway is certain about this
  // one. It could not read the saved state, it caches that, and every later
  // read is answered from the cache — so "it keeps trying" would be false and
  // the refresh it offers could only ever return this again.
  conversation_state_unreadable: "state-unreadable",
  deferred_source_unavailable: "source-gone",
  deferred_source_changed: "source-changed",
  // Deleted, whether or not its erasure finished: the identity is refused for
  // good either way, so a read has nothing to wait for.
  conversation_deleted: "deleted",
  conversation_erasure_incomplete: "deleted",
  // Every other code, written out rather than defaulted. `Partial` would let
  // the next permanent failure join the vocabulary and land silently on "Nessa
  // keeps trying", which is the shape of the defect this very word caused a
  // layer above: a member added, nobody asked, and a refresh offered for a
  // conversation that will never answer differently. A total map asks.
  agent_not_configured: "unavailable",
  agent_operation_failed: "unavailable",
  steering_unconfirmed: "unavailable",
  // These two are arguably permanent — a gateway running no conversations, and
  // a conversation naming an agent this build cannot open — and "Nessa keeps
  // trying" is not quite true of either. `unavailable` is what they already got
  // by falling through a partial table, so this changes nothing; what it does
  // is put the choice where somebody can disagree with it. Giving them a word
  // of their own means a new `ReadFailure` member and a notice, which belongs
  // to whoever owns those codes.
  agent_unsupported: "unavailable",
  agent_unavailable: "unavailable",
  context_not_restored: "unavailable",
  conversations_not_configured: "unavailable",
  agent_startup_deadline: "unavailable",
  agent_exited: "unavailable",
  // No lease was granted for the agent's run. Whether one will be later
  // depends on the machine, not on this conversation, so nothing is promised.
  sandbox_unavailable: "unavailable",
  // The same for an SSH host: whether it answers later is the host's matter.
  environment_not_configured: "unavailable",
  environment_unavailable: "unavailable",
  attachment_capacity: "unavailable",
  attachment_cleanup_unavailable: "unavailable",
  attachment_not_found: "unavailable",
  attachment_storage_unavailable: "unavailable",
  attachment_unavailable: "unavailable",
  // An upload's pieces' refusals; no read is ever answered with them.
  upload_ticket_invalid: "unavailable",
  upload_failed: "unavailable",
  unsupported_image: "unavailable",
  image_too_large: "unavailable",
  audit_unavailable: "unavailable",
  conversation_capacity: "unavailable",
  app_limit_reached: "unavailable",
  profile_required: "unavailable",
  profile_not_usable: "unavailable",
  model_account_missing: "unavailable",
  owner_required: "unavailable",
  sandbox_reset_denied: "unavailable",
  conversation_closed: "unavailable",
  conversation_not_found: "unavailable",
  // A creation's refusal; no read is ever answered with it.
  channel_not_found: "unavailable",
  conversation_storage_unavailable: "unavailable",
  image_input_unsupported: "unavailable",
  invalid_request: "unavailable",
  stale_permission: "unavailable",
  submission_conflict: "unavailable",
  submission_unresolved: "unavailable",
  temporarily_unavailable: "unavailable",
  unknown_method: "unavailable",
  // A share is never a read; a read that met it would be no answer it knows.
  share_target_not_paired: "unavailable",
  share_grant_changed: "unavailable",
  share_comment_only: "unavailable",
  capabilities_refused: "unavailable",
  // A note's refusals; no read is ever answered with them.
  idempotency_conflict: "unavailable",
  message_quota_exceeded: "unavailable",
  method_unavailable: "unavailable",
  artifact_not_found: "unavailable",
  stale_version: "unavailable",
  replace_required: "unavailable",
  edit_not_found: "unavailable",
  edit_ambiguous: "unavailable",
  not_a_document: "unavailable",
  version_cap: "unavailable",
  quota: "unavailable",
  outputs_full: "unavailable",
  comment_target_gone: "unavailable",
  rate_limited: "unavailable",
  // A Drive turn's refusal; no read is ever answered with it.
  drive_policy_unenforceable: "unavailable",
  revoked: "unavailable",
  revoked_after_save: "unavailable",
  unavailable_after_save: "unavailable",
  model_unavailable: "unavailable",
  model_not_offered_by_provider: "unavailable",
  approval_mode_unavailable: "unavailable",
  approval_mode_not_applied: "unavailable",
  approval_mode_uncertain: "unavailable",
  model_change_not_applied: "unavailable",
  model_change_uncertain: "unavailable",
  agent_sign_in_required: "unavailable",
  approval_request_conflict: "unavailable",
  turn_running: "unavailable",
  selection_changed: "unavailable",
  ask_not_settled: "unavailable",
  explain_window_expired: "unavailable",
  rule_not_found: "unavailable",
  rule_stale: "unavailable",
  stale_rule_basis: "unavailable",
  rule_limit_reached: "unavailable",
  rule_question_not_allowed: "unavailable",
  ask_not_returned: "unavailable",
  // An MCP App's calls answer these, never a read; written out so the table
  // stays total.
  mcp_app_unknown: "unavailable",
  mcp_server_mismatch: "unavailable",
  mcp_tool_not_for_app: "unavailable",
  mcp_session_unavailable: "unavailable",
  mcp_unauthorized: "unavailable",
  mcp_unreachable: "unavailable",
  mcp_insufficient_scope: "unavailable",
  mcp_approval_denied: "unavailable",
  mcp_approval_expired: "unavailable",
  mcp_cancelled: "unavailable",
  mcp_request_too_large: "unavailable",
  mcp_result_too_large: "unavailable",
  mcp_timed_out: "unavailable",
  mcp_remote_error: "unavailable",
}

function codeOf(error: unknown): ConversationErrorCode | undefined {
  const code = refusalCode(error)
  return code === undefined ? undefined : conversationErrorCode(code)
}

function wordFor(error: unknown): CommandFailure | undefined {
  const code = codeOf(error)
  return code === undefined ? undefined : failures[code]
}

const said = (error: Refusal | CallFailed, otherwise: string): Error =>
  new Error(conversationRefusalText(error) ?? otherwise, { cause: error })

function readFailure(error: unknown): ConversationReadFailedError {
  const code = codeOf(error)
  const named = code === undefined ? undefined : readFailures[code]
  return new ConversationReadFailedError(named ?? "unavailable", error)
}

function submissionFailure(error: unknown, agent?: string): unknown {
  if (error instanceof TypeError)
    return new SubmissionRefusedError("invalid-request", error)
  if (!endedCall(error)) return error
  if (
    error instanceof CallFailed &&
    error.reason === "not_connected" &&
    error.applied === "no"
  )
    return new ConversationUnavailableError()
  const cause = said(error, conversationCommandFailed)
  const named = error.applied === "no" ? wordFor(error) : undefined
  return named ? new SubmissionRefusedError(named, cause, codeOf(error), agent) : cause
}

const controlOutcome = (error: Refusal | CallFailed): ControlOutcome =>
  error.applied === "no" ? "refused" : "unknown"

const answerOutcome = (error: Refusal | CallFailed): ControlOutcome =>
  reviewSelection(error) === "consumed" ? "applied" : controlOutcome(error)

function controlFailure(error: unknown, outcomeOf = controlOutcome): unknown {
  if (!endedCall(error)) return error
  const cause = said(error, conversationControlUnanswered)
  const named = wordFor(error)
  const outcome = outcomeOf(error)
  if (!named && outcome === "unknown") return cause
  const failed = new ControlFailedError(named, outcome, cause)
  failed.message = cause.message
  return failed
}

/**
 * How long a follow waits before subscribing again after it could not have a
 * view: the connection down, the gateway refusing, or a subscription that
 * ended for any reason but `lagging`. The idle pace the panel used to read at,
 * so a gateway that cannot answer is asked no more often than before.
 */
export const FOLLOW_RETRY_MS = 2000

/** One application-scoped adapter; a disconnected transport never becomes a fake conversation. */
export function gatewayEffects(
  client: () => ChatConnection | null,
  /** Resolves after `ms`. Composition supplies the real clock; tests resolve it by hand. */
  wait: (ms: number) => Promise<void>,
  /** The panel's wall clock, the one its countdowns are read against: a
   * view's deadlines are put on it as the view arrives. */
  now: () => number,
  /** The agent every conversation this panel creates runs on, as setup recorded
   * it. Asked once and remembered with the creation it was asked for, because
   * the answer comes from the host rather than from the conversation. Resolving
   * to nothing leaves the choice to the gateway's own default, which is what a
   * browser and a setup nobody finished both are. */
  chosenAgent: () => Promise<string | undefined> = async () => undefined,
): ConversationEffects {
  const creations = new Map<string, Promise<{ conversationId: string }>>()
  // Existing follow owners publish the preference after its RPC has committed.
  const preferenceFollows = new Set<() => Promise<void>>()
  const connected = () => {
    const current = client()
    if (
      !current ||
      (current.connectionState && current.connectionState.status !== "connected")
    )
      throw new ConversationUnavailableError()
    return current
  }
  const sessions = () => connected().calls.sessions
  const chat = () => connected().chat
  /** Whether a command would leave this window at all. */
  const reachable = () => {
    try {
      connected()
      return true
    } catch (error) {
      if (error instanceof ConversationUnavailableError) return false
      throw error
    }
  }
  return {
    async setApprovalMode(conversationId, mode) {
      try {
        return (await sessions().setApprovalMode({ conversationId, mode })).mode
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async setUsageLimitAutoContinue(enabled) {
      try {
        const stored = await connected().calls.connection.setGatewayAutoContinue({
          enabled,
        })
        await Promise.all([...preferenceFollows].map((refresh) => refresh()))
        return stored.enabled
      } catch (error) {
        throw controlFailure(error)
      }
    },
    create(conversationId, selection?: ConversationSelection) {
      const existing = creations.get(conversationId)
      if (existing) return existing
      // A conversation that could not be opened is a message that was not sent,
      // and a control that never ran: the same refusals, translated the same way.
      //
      // The transport is checked before the agent is asked for, so a
      // disconnected panel still fails as a disconnected panel rather than
      // waiting on the host first. The handle that check produced is thrown
      // away rather than held across the await: asking the host is a round
      // trip, and a session that was retired inside it must not be the one
      // this create is sent over.
      connected()
      const request = (selection ? Promise.resolve(selection.agent) : chosenAgent())
        .then(async (agent) => {
          try {
            return await sessions().create({
              conversationId,
              ...(agent === undefined ? {} : { agent }),
              ...(selection
                ? { model: selection.model, approvalMode: selection.approvalMode }
                : {}),
            })
          } catch (error) {
            throw submissionFailure(error, agent)
          }
        })
        .catch((error: unknown) => {
          creations.delete(conversationId)
          throw submissionFailure(error)
        })
      creations.set(conversationId, request)
      return request
    },
    list(archived) {
      // A list is a read: the gateway's refusal, or no gateway at all, is a
      // stale list and nothing more, in the same words a stale view uses.
      return Promise.resolve()
        .then(() => sessions().list({ archived }))
        .then(({ conversations, complete }) => ({
          conversations: conversations.map((row) => ({
            conversationId: row.conversationId,
            title: row.title,
            preview: row.preview,
            updatedAtMs: row.updatedAtMs,
            running: row.running,
            archived: row.archived,
            ...(row.ask ? { ask: row.ask } : {}),
          })),
          complete,
        }))
        .catch((error: unknown) => {
          throw readFailure(error)
        })
    },
    followList: sharedListFollows((archived, follower) => {
      let stopped = false
      let token = {}
      let giveUp: AbortController | undefined
      const failed = (error: unknown) => {
        if (stopped) return
        const failure = readFailure(error)
        follower.failed(failure.reason, failure)
        if (!stopped) void wait(FOLLOW_RETRY_MS).then(open)
      }
      const open = (): void => {
        if (stopped) return
        const mine = (token = {})
        giveUp?.abort()
        const { signal } = (giveUp = new AbortController())
        const current = () => !stopped && token === mine
        void Promise.resolve()
          .then(() =>
            connected().subscriptions.list(
              {
                list: (list) => {
                  if (current()) follower.list(list)
                },
                ended: (end) => {
                  if (!current()) return
                  // Lagging is a fresh replacement, not a failed catalogue read.
                  if (end.reason === "lagging") return open()
                  token = {}
                  failed(
                    end.reason === "refused" && end.code
                      ? new NessaRpcError(end.code, end.code)
                      : new Error(`The list's subscription ended: ${end.reason}`),
                  )
                },
              },
              { archived, signal },
            ),
          )
          .then(
            (opened) => {
              if (!current()) void opened.close().catch(() => undefined)
            },
            (error: unknown) => {
              if (current()) failed(error)
            },
          )
      }
      open()
      return () => {
        stopped = true
        giveUp?.abort()
      }
    }),
    follow(conversationId, follower) {
      let stopped = false
      // The open whose frames apply: anything an earlier open brings is dropped.
      let token = {}
      // Gives the current open up: closed now, or once answered. The client
      // sends the next subscribe to this conversation only after that close,
      // so following again is never refused as a duplicate of this follow.
      let giveUp: AbortController | undefined
      let cursor: ConversationViewCursor | undefined
      let subscription: { close(): Promise<void> } | undefined
      let closing = Promise.resolve()
      const refreshes = new Set<{ resolve(): void; reject(error: unknown): void }>()
      const rejectRefreshes = (error: unknown) => {
        for (const pending of refreshes) pending.reject(error)
        refreshes.clear()
      }
      const retire = () => {
        const prior = subscription
        subscription = undefined
        let close: Promise<void> | undefined
        try {
          // Closing explicitly removes the signal listener before abort, and
          // the next live subscribe waits for this close acknowledgement.
          close = prior?.close()
        } catch (error) {
          close = Promise.reject(error)
        }
        giveUp?.abort()
        const retired = Promise.all([closing, close]).then(() => undefined)
        closing = retired.catch(() => undefined)
        return retired
      }
      // The last frame applied, and when it arrived: shown again once a
      // review it lists has been read.
      let last: { view: GatewayConversationView; receivedAtMs: number } | undefined
      // What each listed review and question shows, read from its live
      // owner and read again while a read fails; the view is shown again as
      // each arrives.
      const reviews = reviewDetails({
        read: (review, signal) =>
          chat().readReview({ conversationId, review }, { signal }),
        changed: () => show(),
      })
      const questions = questionDetails({
        read: (question, signal) =>
          chat().readQuestion({ conversationId, question }, { signal }),
        changed: () => show(),
      })
      const show = () => {
        if (stopped || !last) return
        follower.view(
          conversationView(
            last.view,
            last.receivedAtMs,
            reviews.details(),
            questions.details(),
          ),
        )
      }
      const failed = (error: unknown) => {
        if (stopped) return
        // The gateway's refusal is the last thing it says in its own
        // vocabulary: from here the panel has a word of its own for it.
        const failure = readFailure(error)
        const { reason } = failure
        rejectRefreshes(failure)
        follower.failed(reason, failure)
        // Told, the follower may have stopped it; and nothing will change for
        // a conversation somebody deleted.
        if (stopped || reason === "deleted") return
        void wait(FOLLOW_RETRY_MS).then(() => open())
      }
      const open = (): void => {
        if (stopped) return
        const mine = {}
        token = mine
        const retired = retire()
        const { signal } = (giveUp = new AbortController())
        const current = () => !stopped && token === mine
        const subscribe = (after: ConversationViewCursor | undefined) =>
          Promise.resolve().then(() =>
            connected().subscriptions.view(
              conversationId,
              {
                view: (frame) => {
                  if (!current()) return
                  cursor = frame.cursor
                  last = { view: frame.view, receivedAtMs: now() }
                  reviews.follow(frame.view.permissions)
                  questions.follow(frame.view.questions)
                  const applied = [...refreshes]
                  refreshes.clear()
                  try {
                    show()
                  } catch (error) {
                    for (const pending of applied) pending.reject(error)
                    throw error
                  }
                  for (const pending of applied) pending.resolve()
                },
                ended: (end) => {
                  if (!current()) return
                  // Too slow to take a frame: on at once, from the last one taken.
                  if (end.reason === "lagging") return open()
                  failed(
                    end.reason === "refused" && end.code
                      ? new NessaRpcError(end.code, end.code)
                      : new Error(`The conversation's subscription ended: ${end.reason}`),
                  )
                },
              },
              after === undefined ? { signal } : { after, signal },
            ),
          )
        retired
          .then(() => {
            if (!current()) return
            return subscribe(cursor).catch((error: unknown) => {
              // Ahead of the history the gateway holds: from the start.
              if (
                !current() ||
                !(error instanceof NessaRpcError) ||
                error.code !== "cursor_ahead"
              )
                throw error
              cursor = undefined
              return subscribe(undefined)
            })
          })
          .then(
            (opened) => {
              if (!opened) return
              if (!current()) void opened.close().catch(() => undefined)
              else subscription = opened
            },
            (error: unknown) => {
              if (current()) failed(error)
            },
          )
      }
      const refresh = () =>
        new Promise<void>((resolve, reject) => {
          if (stopped) return reject(new ConversationUnavailableError())
          refreshes.add({ resolve, reject })
          cursor = undefined
          open()
        })
      const stop = () => {
        if (stopped) return
        stopped = true
        preferenceFollows.delete(refresh)
        rejectRefreshes(new ConversationUnavailableError())
        void retire().catch(() => undefined)
        reviews.dispose()
        questions.dispose()
      }
      preferenceFollows.add(refresh)
      open()
      return stop
    },
    async submit(input) {
      try {
        return await chat().send(input)
      } catch (error) {
        throw submissionFailure(error)
      }
    },
    stageAttachment: (conversationId, file, bytes, signal) =>
      stageImage(connected, conversationId, file, bytes, {
        signal,
        wait,
      }),
    readHeldFile: heldFileReader(() => connected().files),
    async reorder(conversationId, executionIds) {
      try {
        return (
          await sessions().reorderTurns({
            conversationId,
            executionIds: [...executionIds],
          })
        ).outcome
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async remove(target) {
      try {
        await sessions().removeTurn({
          conversationId: executionTargetConversation(target),
          executionId: target.executionId,
        })
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async answer(target, optionId) {
      try {
        await chat().answerReview(target, optionId)
      } catch (error) {
        throw controlFailure(error, answerOutcome)
      }
    },
    async answerQuestion(target, choices) {
      try {
        await chat().answerQuestion(
          target,
          choices === null
            ? null
            : choices.map((choice) => ({
                key: choice.key,
                values: choice.values,
                ownWords: choice.ownWords ?? null,
              })),
        )
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async cancel(target) {
      try {
        await chat().cancelReview(target, "Dismissed from the conversation panel")
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async close(conversationId) {
      try {
        await sessions().close({ conversationId })
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async stop(target) {
      try {
        await sessions().stopTurn({
          conversationId: executionTargetConversation(target),
          executionId: target.executionId,
        })
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async archive(conversationId, archived) {
      if (!reachable()) throw new ControlFailedError("not-connected", "refused")
      try {
        const answer = archived
          ? await sessions().archive({ conversationId })
          : await sessions().unarchive({ conversationId })
        return answer.applied
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async delete(conversationId) {
      if (!reachable()) throw new ControlFailedError("not-connected", "refused")
      try {
        await sessions().delete({ conversationId })
      } catch (error) {
        if (!endedCall(error)) throw error
        const cause = said(error, conversationControlUnanswered)
        const code = codeOf(error)
        if (code === "audit_unavailable")
          throw new ControlFailedError(
            "deletion-unrecorded",
            controlOutcome(error),
            cause,
          )
        if (code === "conversation_erasure_incomplete")
          throw new ControlFailedError(
            "conversation-erasure-incomplete",
            controlOutcome(error),
            cause,
          )
        throw new ControlFailedError(undefined, "unknown", cause)
      }
    },
  }
}
