import {
  clientDueAtMs,
  executionTargetConversation,
  conversationErrorCode,
  heldConversationList,
  CallFailed,
  conversationCommandFailed,
  conversationControlUnanswered,
  conversationRefusalText,
  endedCall,
  NessaRpcError,
  refusalCode,
  reviewSelection,
  questionDetails,
  Refusal,
  reviewDetails,
  type SessionErrorCode,
  type SessionView as GatewayConversationView,
  type SessionViewCursor,
  type FollowState,
  type QuestionDetail,
  type ReviewDetail,
  type WindowClient,
} from "@nessa/client/internal"
import type { ConversationView } from "../../application/view"
import {
  ControlFailedError,
  ConversationReadFailedError,
  ConversationUnavailableError,
  ModelChangeFailedError,
  SubmissionRefusedError,
  type ControlOutcome,
  type ConversationEffects,
} from "../../application/ports"
import {
  usageLimitOnClientClock,
  type CommandFailure,
  type ConversationSelection,
  type ReadFailure,
  viewsOnClient,
} from "../../model"
import { askForModel, ModelNotChangedError } from "../../../chat-core"
import { heldFileReader } from "./held-files"
import { stageImage } from "./stage-image"
import { shownNote } from "./notes"
import { sharedListFollows } from "./shared-list-follow"

export { BUSY_RETRY_DELAYS_MS } from "./stage-image"

export type ChatConnection = Pick<
  WindowClient,
  "sessions" | "connection" | "chat" | "files" | "connectionState"
>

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
  const here = (at: number) => clientDueAtMs(at, serverNowMs, receivedAtMs)
  const read = new Map(details.map((detail) => [detail.entry.reviewId, detail]))
  const loaded = listed.flatMap((entry) => {
    const detail = read.get(entry.reviewId)
    return detail?.state === "loaded" ? [detail.shown] : []
  })
  const asked = new Map(
    questionDetails.map((detail) => [detail.entry.questionSetId, detail]),
  )
  return {
    ...value,
    messages: value.messages.map((message) => {
      const { usageLimit: limit, views } = message
      const shown = views ? { ...message, views: viewsOnClient(views, here) } : message
      if (limit?.resetsAtMs === undefined) return shown
      return {
        ...shown,
        usageLimit: usageLimitOnClientClock(limit, serverNowMs, receivedAtMs),
      }
    }),
    questionsWaiting: listedQuestions.flatMap((entry) => {
      const detail = asked.get(entry.questionSetId)
      return detail?.state === "loaded"
        ? []
        : [
            {
              questionSetId: entry.questionSetId,
              message: entry.message,
              failed: detail?.state === "failed",
            },
          ]
    }),
    questions: listedQuestions.flatMap((entry) => {
      const detail = asked.get(entry.questionSetId)
      return detail?.state === "loaded" ? [detail.shown] : []
    }),
    reviewsWaiting: listed.flatMap((entry) => {
      const detail = read.get(entry.reviewId)
      return detail?.state === "loaded"
        ? []
        : [
            {
              reviewId: entry.reviewId,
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
    artifacts: value.artifacts.map((artifact) => ({
      name: artifact.name,
      digest: artifact.digest,
      mediaType: artifact.mediaType,
      size: artifact.size,
      ...(artifact.turnId === undefined ? {} : { turnId: artifact.turnId }),
    })),
    notes: value.notes.map(shownNote),
    unreadable: value.unreadable.map((part) => ({
      id: part.id,
      ...(part.afterTurnId === undefined ? {} : { afterTurnId: part.afterTurnId }),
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
        policyCloseSession: features.policyCloseAgentSession,
        incomingElicitation: features.incomingElicitation,
      },
    },
  }
}

const failures: Partial<Record<SessionErrorCode, CommandFailure>> = {
  image_input_unsupported: "image-input-unsupported",
  attachment_not_found: "attachment-not-found",
  attachment_unavailable: "attachment-unavailable",
  attachment_cleanup_unavailable: "attachment-cleanup-unavailable",
  session_not_found: "conversation-not-found",
  session_limit_reached: "conversation-capacity",
  plugin_limit_reached: "app-limit-reached",
  sandbox_reset_denied: "invalid-request",
  agent_not_configured: "agent-not-configured",
  agent_unsupported: "agent-unsupported",
  agent_unavailable: "agent-unavailable",
  context_not_restored: "context-not-restored",
  model_unavailable: "model-unavailable",
  model_not_offered_by_provider: "model-not-offered",
  selection_changed: "selection-changed",
  view_changed: "view-changed",
  approval_mode_unavailable: "approval-mode-unavailable",
  approval_mode_not_applied: "approval-mode-not-applied",
  approval_mode_uncertain: "approval-mode-uncertain",
  model_change_not_applied: "invalid-request",
  explain_window_expired: "invalid-request",
  ask_not_settled: "invalid-request",
  rule_not_found: "invalid-request",
  revision_moved: "invalid-request",
  rule_basis_moved: "invalid-request",
  rule_limit_reached: "invalid-request",
  rule_question_not_allowed: "invalid-request",
  ask_not_returned: "invalid-request",
  request_reused: "approval-request-conflict",
  turn_running: "turn-running",
  not_supported: "conversations-not-configured",
  project_not_found: "channel-not-found",
  agent_startup_deadline: "agent-startup-deadline",
  agent_exited: "agent-exited",
  agent_sign_in_required: "agent-sign-in-required",
  sandbox_unavailable: "sandbox-unavailable",
  definition_not_found: "invalid-request",
  definition_not_usable: "invalid-request",
  not_a_repository: "invalid-request",
  branch_not_found: "invalid-request",
  folder_on_other_branch: "invalid-request",
  own_copy_not_made: "environment-unavailable",
  environment_not_configured: "environment-not-configured",
  environment_unavailable: "environment-unavailable",
  session_unreadable: "conversation-state-unreadable",
  deferred_source_unavailable: "source-gone",
  deferred_source_changed: "source-changed",
  invalid_request: "invalid-request",
  session_deleted: "conversation-deleted",
  share_comment_only: "share-comment-only",
  capabilities_refused: "invalid-request",
  device_not_paired: "invalid-request",
  artifact_limit_reached: "invalid-request",
  note_limit_reached: "invalid-request",
  drive_policy_unenforceable: "invalid-request",
  revoked: "invalid-request",
  revoked_after_save: "invalid-request",
  unavailable_after_save: "invalid-request",
  profile_required: "invalid-request",
  profile_not_usable: "invalid-request",
  model_account_missing: "invalid-request",
  owner_required: "invalid-request",
  artifact_not_found: "invalid-request",
  replace_required: "invalid-request",
  edit_not_found: "invalid-request",
  edit_ambiguous: "invalid-request",
  not_a_document: "invalid-request",
  version_limit_reached: "invalid-request",
  output_limit_reached: "invalid-request",
  comment_target_gone: "invalid-request",
  rate_limited: "invalid-request",
}

const readFailures: Record<SessionErrorCode, ReadFailure> = {
  session_setup_changed: "configuration-changed",
  session_unreadable: "state-unreadable",
  deferred_source_unavailable: "source-gone",
  deferred_source_changed: "source-changed",
  session_deleted: "deleted",
  session_erase_incomplete: "deleted",
  agent_not_configured: "unavailable",
  agent_operation_failed: "unavailable",
  steering_unconfirmed: "unavailable",
  agent_unsupported: "unavailable",
  agent_unavailable: "unavailable",
  context_not_restored: "unavailable",
  not_supported: "unavailable",
  agent_startup_deadline: "unavailable",
  agent_exited: "unavailable",
  sandbox_unavailable: "unavailable",
  definition_not_found: "unavailable",
  definition_not_usable: "unavailable",
  not_a_repository: "unavailable",
  branch_not_found: "unavailable",
  folder_on_other_branch: "unavailable",
  own_copy_not_made: "unavailable",
  environment_not_configured: "unavailable",
  environment_unavailable: "unavailable",
  attachment_limit_reached: "unavailable",
  attachment_cleanup_unavailable: "unavailable",
  attachment_not_found: "unavailable",
  unavailable: "unavailable",
  attachment_unavailable: "unavailable",
  upload_ticket_invalid: "unavailable",
  upload_failed: "unavailable",
  unsupported_image: "unavailable",
  image_too_large: "unavailable",
  audit_unavailable: "unavailable",
  session_limit_reached: "unavailable",
  plugin_limit_reached: "unavailable",
  profile_required: "unavailable",
  profile_not_usable: "unavailable",
  model_account_missing: "unavailable",
  owner_required: "unavailable",
  sandbox_reset_denied: "unavailable",
  session_closed: "unavailable",
  session_not_found: "unavailable",
  project_not_found: "unavailable",
  image_input_unsupported: "unavailable",
  invalid_request: "unavailable",
  stale_permission: "unavailable",
  view_changed: "unavailable",
  request_reused: "unavailable",
  submission_unresolved: "unavailable",
  busy: "unavailable",
  device_not_paired: "unavailable",
  revision_moved: "unavailable",
  share_comment_only: "unavailable",
  capabilities_refused: "unavailable",
  note_limit_reached: "unavailable",
  artifact_not_found: "unavailable",
  replace_required: "unavailable",
  edit_not_found: "unavailable",
  edit_ambiguous: "unavailable",
  not_a_document: "unavailable",
  version_limit_reached: "unavailable",
  artifact_limit_reached: "unavailable",
  output_limit_reached: "unavailable",
  comment_target_gone: "unavailable",
  rate_limited: "unavailable",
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
  turn_running: "unavailable",
  selection_changed: "unavailable",
  ask_not_settled: "unavailable",
  explain_window_expired: "unavailable",
  rule_not_found: "unavailable",
  rule_basis_moved: "unavailable",
  rule_limit_reached: "unavailable",
  rule_question_not_allowed: "unavailable",
  ask_not_returned: "unavailable",
  mcp_app_unknown: "unavailable",
  mcp_server_mismatch: "unavailable",
  mcp_tool_not_for_app: "unavailable",
  mcp_server_unavailable: "unavailable",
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

function codeOf(error: unknown): SessionErrorCode | undefined {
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

const notFollowedNow = (what: string, code?: string) =>
  code === undefined
    ? new Error(`The ${what} is not followed now`)
    : new NessaRpcError(code, code)

function submissionFailure(error: unknown, agent?: string, answersAsk = false): unknown {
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
  const named =
    error.applied !== "no"
      ? undefined
      : answersAsk && codeOf(error) === "stale_permission"
        ? "question-changed"
        : wordFor(error)
  return named ? new SubmissionRefusedError(named, cause, codeOf(error), agent) : cause
}

const controlOutcome = (error: Refusal | CallFailed): ControlOutcome =>
  error.applied === "no" ? "refused" : "unknown"

const answerOutcome = (error: Refusal | CallFailed): ControlOutcome => {
  if (codeOf(error) === "stale_permission") return "settled"
  return reviewSelection(error) === "consumed" ? "applied" : controlOutcome(error)
}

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

function modelFailure(error: unknown): unknown {
  if (error instanceof ModelNotChangedError)
    return new ModelChangeFailedError(error.uncertain, error.code, undefined, error)
  if (error instanceof ConversationUnavailableError)
    return new ModelChangeFailedError(false, undefined, "not-connected", error)
  if (!endedCall(error)) return error
  return new ModelChangeFailedError(
    error.applied !== "no",
    codeOf(error),
    wordFor(error),
    said(error, conversationControlUnanswered),
  )
}

export const FOLLOW_RETRY_MS = 2000

export function gatewayEffects(
  client: () => ChatConnection | null,
  wait: (ms: number) => Promise<void>,
  now: () => number,
  chosenAgent: () => Promise<string | undefined> = async () => undefined,
): ConversationEffects {
  const creations = new Map<string, Promise<{ sessionId: string }>>()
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
  const sessions = () => connected().sessions
  const chat = () => connected().chat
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
    async changeModel(conversationId, request) {
      try {
        return await askForModel(chat(), conversationId, request)
      } catch (error) {
        throw modelFailure(error)
      }
    },
    async setApprovalMode(conversationId, mode) {
      try {
        return (await sessions().setApprovalMode({ sessionId: conversationId, mode }))
          .mode
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async setUsageLimitAutoContinue(enabled) {
      try {
        const stored = await connected().connection.setGatewayAutoContinue({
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
      connected()
      const request = (selection ? Promise.resolve(selection.agent) : chosenAgent())
        .then(async (agent) => {
          try {
            return await sessions().create({
              sessionId: conversationId,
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
      return Promise.resolve()
        .then(() => sessions().list({ archived }))
        .then(({ items: conversations, complete }) => ({
          conversations: conversations.map((row) => ({
            sessionId: row.sessionId,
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
      const stop = new AbortController()
      const { signal } = stop
      const failed = (error: unknown) => {
        const failure = readFailure(error)
        follower.failed(failure.reason, failure)
      }
      const held = heldConversationList()
      const follow = async () => {
        const show = () =>
          follower.list({ conversations: [...held.rows()], complete: true })
        const onState = (state: FollowState, code?: string) => {
          if (state === "waiting") failed(notFollowedNow("list", code))
          if (state === "live") show()
        }
        const steps = sessions().followList({ archived }, { signal, onState })
        for await (const step of steps) {
          held.take(step)
          if (!step.more) show()
        }
      }
      const open = (): void => {
        if (signal.aborted) return
        follow().catch((error: unknown) => {
          if (signal.aborted) return
          failed(error)
          if (!signal.aborted) void wait(FOLLOW_RETRY_MS).then(open)
        })
      }
      open()
      return () => stop.abort()
    }),
    follow(conversationId, follower) {
      let stopped = false
      let running: AbortController | undefined
      let last:
        | {
            view: GatewayConversationView
            receivedAtMs: number
          }
        | undefined
      let whole: SessionViewCursor | undefined
      const refreshes = new Set<{ resolve(): void; reject(error: unknown): void }>()
      const settleRefreshes = (error?: unknown) => {
        const pending = [...refreshes]
        refreshes.clear()
        for (const one of pending) {
          if (error === undefined) one.resolve()
          else one.reject(error)
        }
      }
      const reviews = reviewDetails({
        read: (review, signal) =>
          chat().readReview({ sessionId: conversationId, reviewId: review }, { signal }),
        changed: () => show(),
      })
      const questions = questionDetails({
        read: (question, signal) =>
          chat().readQuestion(
            { sessionId: conversationId, questionSetId: question },
            { signal },
          ),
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
        const failure = readFailure(error)
        settleRefreshes(failure)
        follower.failed(failure.reason, failure)
        return failure.reason
      }
      const follow = async (signal: AbortSignal) => {
        const onState = (state: FollowState, code?: string) => {
          const quiet = code === undefined && last !== undefined && reachable()
          if (state === "waiting" && !quiet) failed(notFollowedNow("conversation", code))
        }
        const options = { shown: whole, signal, onState }
        const steps = connected().sessions.followView(conversationId, options)
        for await (const step of steps) {
          const newest = step.changes.at(-1)
          if (newest) {
            last = { view: newest.view, receivedAtMs: now() }
            whole = step.more ? undefined : newest.cursor
            reviews.follow(newest.view.permissions)
            questions.follow(newest.view.questions)
            show()
          }
          if (!step.more) settleRefreshes()
        }
      }
      const open = (): void => {
        if (stopped) return
        running?.abort()
        const { signal } = (running = new AbortController())
        follow(signal).catch((error: unknown) => {
          if (signal.aborted) return
          if (failed(error) === "deleted" || signal.aborted) return
          void wait(FOLLOW_RETRY_MS).then(() => {
            if (!signal.aborted) open()
          })
        })
      }
      const refresh = () =>
        new Promise<void>((resolve, reject) => {
          if (stopped) return reject(new ConversationUnavailableError())
          refreshes.add({ resolve, reject })
          open()
        })
      const stop = () => {
        if (stopped) return
        stopped = true
        preferenceFollows.delete(refresh)
        running?.abort()
        settleRefreshes(new ConversationUnavailableError())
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
        throw submissionFailure(error, undefined, input.ifAskId !== undefined)
      }
    },
    stageAttachment: (conversationId, file, bytes, signal) =>
      stageImage(connected, conversationId, file, bytes, {
        signal,
        wait,
      }),
    readHeldFile: heldFileReader(() => connected().files),
    readArtifactFile: (artifactId, file, signal) =>
      heldFileReader(() => connected().files)({ artifactId }, file, signal),
    async reorder(conversationId, executionIds) {
      try {
        return (
          await sessions().reorderTurns({
            sessionId: conversationId,
            turnIds: [...executionIds],
          })
        ).outcome
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async remove(target) {
      try {
        await sessions().removeTurn({
          sessionId: executionTargetConversation(target),
          turnId: target.turnId,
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
        throw controlFailure(error, answerOutcome)
      }
    },
    async cancel(target) {
      try {
        await chat().cancelReview(target, "Dismissed from the conversation panel")
      } catch (error) {
        throw controlFailure(error, answerOutcome)
      }
    },
    async askAgain(conversationId, turnId) {
      try {
        await sessions().retryReview({ sessionId: conversationId, turnId })
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async pressTimer(conversationId, press) {
      try {
        await sessions().pressTimer({ sessionId: conversationId, ...press })
      } catch (error) {
        if (codeOf(error) === "revision_moved") return
        throw controlFailure(error)
      }
    },
    async close(conversationId) {
      try {
        await sessions().close({ sessionId: conversationId })
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async stop(target) {
      try {
        await sessions().stopTurn({
          sessionId: executionTargetConversation(target),
          turnId: target.turnId,
        })
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async archive(conversationId, archived) {
      if (!reachable()) throw new ControlFailedError("not-connected", "refused")
      try {
        const answer = archived
          ? await sessions().archive({ sessionId: conversationId })
          : await sessions().unarchive({ sessionId: conversationId })
        return answer.applied
      } catch (error) {
        throw controlFailure(error)
      }
    },
    async delete(conversationId) {
      if (!reachable()) throw new ControlFailedError("not-connected", "refused")
      try {
        await sessions().delete({ sessionId: conversationId })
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
        if (code === "session_erase_incomplete")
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
