import type {
  ConversationPeekResult,
  ConversationListResult,
  ConversationPlanProgress,
  ConversationMessageReceipt,
  ConversationMessageStatusResult,
  ConversationObserveResult,
  ConversationSummary,
  ConversationDecisionsResult,
  DecisionAgentGuess,
  DecisionChangeNote,
  DecisionDayBucket,
  DecisionExplainResult,
  DecisionForgetNoteResult,
  DecisionHelperAnswered,
  DecisionHelperFlags,
  DecisionHelperNote,
  DecisionHelperQueueResult,
  DecisionHelperReturn,
  DecisionHelperSettingsState,
  DecisionLogResult,
  DecisionLogRow,
  DecisionOverviewResult,
  DecisionOverviewTotals,
  DecisionProjectSummary,
  DecisionRecentActor,
  DecisionRecentRow,
  DecisionRuleQuestion,
  DecisionSetHelperResult,
  DecisionShowAnywayResult,
  OwnerAsk,
  OwnerAskRuleRef,
  OwnerDecision,
  OwnerDecisionOutcome,
  ProjectRuleHistoryEntry,
  ProjectRuleProposal,
  ProjectRuleRecord,
  ProjectRuleSource,
  ProjectRulesResult,
  RuleChanged,
  RuleChangeResult,
  ConversationView,
  ConversationEarlier,
  ConversationPermission,
  ConversationQuestion,
  ConversationLease,
  ConversationReceipt,
  ConversationMutationResult,
  ConversationSwitchAgentResult,
  ConversationReorderResult,
  ConversationSetApprovalModeResult,
  ConversationSetUsageLimitAutoContinueResult,
  ConversationSetModelResult,
  ConversationShareResult,
  ConversationSharesResult,
  ApprovalMode,
  ImageAttachment,
  LinkedFile,
} from "../generated/product.js"
import {
  bounds,
  CompactionReportingSupport,
  ConversationPermissionAsk,
  ConversationPermissionOptionEffect,
  ConversationCapability,
  ConversationStartupFailureCode,
  ConversationToolPreset,
  ElicitationForwardingSupport,
  IncomingElicitationSupport,
  ModelSwitchReportingSupport,
  NativeHookSuppressionSupport,
  NativeHooksChoice,
  PermissionDeferralSupport,
  PermissionDenialSupport,
  PolicyCloseSessionSupport,
  PolicyEndTurnSupport,
  PreToolPolicySupport,
  ProductEvent,
  transcriptStates,
} from "../generated/product.js"
import {
  imageAttachments,
  linkedFiles,
  uploadedFiles,
  MAX_UPLOAD_BYTES,
  validDigest,
  validMediaType,
  validSize,
} from "./attachment-validate.js"
import { approvalModeChoices } from "./agents-validate.js"
import type { ProductShapeName } from "../generated/product-shapes.js"
import { checkedEvent, mismatch, productShape } from "./product-shape.js"
import { boundedName } from "./mcp-app-validate.js"
import { canonicalBase64, decimal } from "./passive-read-validate.js"

const utf8 = new TextEncoder()
const maxTranscriptStateBytes = Math.max(
  ...transcriptStates.map((state) => utf8.encode(state).byteLength),
)

/** A canonical lowercase hyphenated UUID: the schema's pattern for a conversation identity. */
export const conversationIdPattern = new RegExp(bounds.conversationIdPattern)

/** A pending review's deadline: the wait, when it is due, the outcome, and whether that refusal stops the turn. */
function deadlineOf(value: unknown) {
  const deadline = record(value)
  const waitMs = deadline.waitMs
  if (
    typeof waitMs !== "number" ||
    !Number.isInteger(waitMs) ||
    waitMs < 1 ||
    waitMs > 86_400_000
  )
    throw new Error("Invalid conversation waitMs")
  const dueAtMs = deadline.dueAtMs
  if (typeof dueAtMs !== "number" || !Number.isSafeInteger(dueAtMs) || dueAtMs < 1)
    throw new Error("Invalid conversation dueAtMs")
  const effect = text(deadline, "effect", 16)
  oneOf(effect, Object.values(ConversationPermissionOptionEffect))
  const reason = text(deadline, "reason", 512, false)
  if (!reason.trim() || /\p{Cc}/u.test(reason))
    throw new Error("Invalid conversation reason")
  flag(deadline, "stopsTurn")
  if (effect === ConversationPermissionOptionEffect.Allow && deadline.stopsTurn === true)
    throw new Error("Invalid conversation stopsTurn")
}
function record(value: unknown): Record<string, unknown> {
  if (!value || typeof value !== "object" || Array.isArray(value))
    throw new Error("Invalid conversation response")
  return value as Record<string, unknown>
}
function text(
  item: Record<string, unknown>,
  key: string,
  max = 32768,
  empty = true,
): string {
  const value = item[key]
  if (
    typeof value !== "string" ||
    utf8.encode(value).byteLength > max ||
    (!empty && !value.length)
  )
    throw new Error(`Invalid conversation ${key}`)
  return value
}
function flag(item: Record<string, unknown>, key: string) {
  if (typeof item[key] !== "boolean") throw new Error(`Invalid conversation ${key}`)
}
function items(
  item: Record<string, unknown>,
  key: string,
  max: number,
): Record<string, unknown>[] {
  const value = item[key]
  if (!Array.isArray(value) || value.length > max)
    throw new Error(`Invalid conversation ${key}`)
  return value.map(record)
}
function identity(item: Record<string, unknown>, key: string) {
  return text(item, key, 256, false)
}
/** Field order is the serializer's business; compare what the images are. */
function imagesKey(images: readonly ImageAttachment[]) {
  return JSON.stringify(images.map((image) => [image.digest, image.mimeType, image.size]))
}
/**
 * The app that wrote a turn (`ConversationMessageApp`), checked against the
 * schema, as a key: absent is the person's own.
 */
function messageAppKey(value: unknown, what: string): string {
  if (value === undefined) return ""
  if (!value || typeof value !== "object" || Array.isArray(value))
    throw new Error(`Invalid ${what}`)
  const app = value as Record<string, unknown>
  identity(app, "executionId")
  identity(app, "toolId")
  if (
    !boundedName(app.server, bounds.maxMcpNameBytes) ||
    !boundedName(app.tool, bounds.maxMcpNameBytes)
  )
    throw new Error(`Invalid ${what} name`)
  return JSON.stringify([app.executionId, app.toolId, app.server, app.tool])
}

function pluginKey(value: unknown, otherWriter: boolean): string {
  if (value === undefined) return ""
  if (typeof value !== "string") throw new Error("Conversation plugin is not an app id")
  if (otherWriter) throw new Error("Conversation input names two writers")
  return value
}

/** Agent origin has one source conversation and turn, separate from its words. */
function agentSourceKey(value: unknown, what: string): string {
  if (value === undefined) return ""
  const source = record(value)
  const conversation = identity(source, "conversationId")
  const execution = identity(source, "executionId")
  if (!conversationIdPattern.test(conversation) || !execution)
    throw new Error(`Invalid ${what}`)
  return JSON.stringify([conversation, execution])
}

/** The same, for the paths a turn points at: the paths, in order. */
function filesKey(files: readonly LinkedFile[]) {
  return JSON.stringify(files.map((file) => file.path))
}
function oneOf(value: string, values: readonly string[]) {
  if (!values.includes(value)) throw new Error("Invalid conversation state")
}

export function conversationId(
  value: unknown,
  expected: string,
): { conversationId: string } {
  const item = record(value)
  if (identity(item, "conversationId") !== expected)
    throw new Error("Conversation response belongs to another conversation")
  return { conversationId: expected }
}
/** A review's key, as a view lists it and `permissionReview` reads it. */
export const reviewKeyPattern = /^[0-9a-f]{32}$/
/**
 * What one waiting review shows, read whole with `permissionReview`: who
 * asked, what it asks, its whole input, every choice, and any deadline.
 */
export function conversationPermission(value: unknown): ConversationPermission {
  const permission = record(value)
  if (!reviewKeyPattern.test(text(permission, "review", 32)))
    throw new Error("Invalid conversation review key")
  for (const key of ["executionId", "permissionId", "toolId"]) identity(permission, key)
  // What it asks the person to allow, a closed set: a surface words its
  // review by it, so a value this build does not know refuses the review.
  const ask = text(permission, "ask", 16)
  oneOf(ask, Object.values(ConversationPermissionAsk))
  // Who asked: the agent, or an MCP App naming the tool it asked to call.
  const origin = record(permission.origin)
  const kind = text(origin, "kind", 16)
  oneOf(kind, ["harness", "app"])
  if (kind === "app") {
    text(origin, "server", bounds.maxMcpNameBytes, false)
    text(origin, "tool", bounds.maxMcpNameBytes, false)
  } else if (origin.server !== undefined || origin.tool !== undefined) {
    throw new Error("A review the agent asked for names no app tool")
  } else if (ask === ConversationPermissionAsk.Message) {
    // Only an app sends a message as the person; the agent asks to run tools.
    throw new Error("A review the agent asked for asks to send a message")
  }
  text(permission, "title", 2048)
  const toolName = text(permission, "toolName", bounds.maxReviewToolNameBytes)
  // The card names the app's tool; the answer approves toolName.
  if (kind === "app" && origin.tool !== toolName)
    throw new Error("An app's review names a tool other than the one it reviews")
  // The agent's own text, whole, shown as it is; it need not be JSON.
  text(permission, "argumentsJson", bounds.maxReviewInputBytes)
  const options = items(permission, "options", bounds.maxReviewOptions)
  if (!options.length) throw new Error("Permission response has no choices")
  const ids = new Set<string>()
  for (const option of options) {
    const id = identity(option, "id")
    if (ids.has(id)) throw new Error("Permission response repeats an option")
    ids.add(id)
    text(option, "label", bounds.maxReviewOptionLabelBytes, false)
    oneOf(text(option, "effect"), Object.values(ConversationPermissionOptionEffect))
    flag(option, "remembers")
  }
  if (permission.deadline !== undefined) deadlineOf(permission.deadline)
  return permission as unknown as ConversationPermission
}
/**
 * All one waiting question asks, read whole with `questionReview`: the
 * agent's message and every question, with its options. A question is not a
 * review: nothing is authorised, and what comes back is the agent's own
 * input. It is checked as strictly all the same, because the panel renders
 * whatever survives this.
 */
export function conversationQuestion(value: unknown): ConversationQuestion {
  const question = record(value)
  if (!reviewKeyPattern.test(text(question, "question", 32)))
    throw new Error("Invalid conversation question key")
  for (const key of ["executionId", "questionId"]) identity(question, key)
  text(question, "message", 1024)
  const asked = items(question, "questions", 16)
  if (!asked.length) throw new Error("Question response asks nothing")
  const keys = new Set<string>()
  for (const one of asked) {
    const key = identity(one, "key")
    if (keys.has(key)) throw new Error("Question repeats a key")
    keys.add(key)
    text(one, "prompt", 1024)
    if (one.header !== undefined && one.header !== null) text(one, "header", 1024)
    flag(one, "multiSelect")
    flag(one, "freeText")
    flag(one, "required")
    const options = items(one, "options", 32)
    if (!options.length) throw new Error("Question offers no answers")
    const values = new Set<string>()
    for (const option of options) {
      const value = text(option, "value", 1024)
      if (values.has(value)) throw new Error("Question repeats an answer")
      values.add(value)
      text(option, "label", 1024)
      if (option.description !== undefined && option.description !== null)
        text(option, "description", 1024)
    }
  }
  return question as unknown as ConversationQuestion
}
/**
 * One range of what a waiting review or question shows, held to the range asked: its
 * offset, the review's whole length, and canonical base64 of exactly the
 * bytes left up to `maxBytes`. `totalBytes`, when known from an earlier
 * range, must not change between ranges.
 */
export function permissionReviewRange(
  value: unknown,
  offset: number,
  maxBytes: number,
  totalBytes?: number,
): { totalBytes: number; bytes: Uint8Array } {
  const item = record(value)
  if (item.offset !== offset) throw new Error("Review response is for another range")
  const total = item.totalBytes
  if (
    !Number.isSafeInteger(total) ||
    (total as number) <= 0 ||
    (total as number) > bounds.maxReviewBytes ||
    (totalBytes !== undefined && total !== totalBytes) ||
    offset >= (total as number)
  )
    throw new Error("Review response names another length")
  const length = Math.min(maxBytes, (total as number) - offset)
  const bytes = canonicalBase64(item.data, maxBytes, true)
  if (bytes.byteLength !== length)
    throw new Error("Review response is not the range asked for")
  return { totalBytes: total as number, bytes }
}
/** Authoritative local activity; unlike a replacement view this cannot truncate the parent. */
export function conversationPeek(
  value: unknown,
  expected: string,
): ConversationPeekResult {
  const item = record(value)
  if (identity(item, "conversationId") !== expected)
    throw new Error("Conversation response belongs to another conversation")
  const executionId = item.executionId === null ? null : text(item, "executionId", 256)
  if (executionId !== null && !executionId.trim())
    throw new Error("Invalid active execution ID")
  return { conversationId: expected, executionId }
}

export function conversationReceipt(
  value: unknown,
  executionId: string,
): ConversationReceipt {
  const item = { ...record(value) }
  if (identity(item, "executionId") !== executionId)
    throw new Error("Conversation receipt belongs to another execution")
  const disposition = text(item, "disposition")
  oneOf(disposition, ["queued", "injected", "settled"])
  return { executionId, disposition } as ConversationReceipt
}
export function conversationCommandReceipt(
  value: unknown,
  requestId: string,
): { requestId: string; stage: string; outcome?: string } {
  const item = record(value)
  if (identity(item, "requestId") !== requestId)
    throw new Error("Conversation receipt belongs to another action")
  oneOf(text(item, "stage"), ["accepted", "attempted", "ready", "settled"])
  if (item.outcome !== undefined)
    oneOf(text(item, "outcome"), [
      "dispatched",
      "withdrawn",
      "cancelled",
      "already_final",
      "no_effect",
      "refused_after_save",
      "unavailable_after_save",
    ])
  return item as { requestId: string; stage: string; outcome?: string }
}
export function conversationMutation(
  value: unknown,
  requestId: string,
): ConversationMutationResult {
  const item = record(value)
  if (identity(item, "requestId") !== requestId)
    throw new Error("Conversation receipt belongs to another action")
  flag(item, "applied")
  return item as unknown as ConversationMutationResult
}
export function conversationSwitch(
  value: unknown,
  requestId: string,
): ConversationSwitchAgentResult {
  return conversationMutation(value, requestId)
}
/** Confirm a share's answer belongs to its request and names the grant's revision. */
export function conversationShareResult(
  value: unknown,
  requestId: string,
): ConversationShareResult {
  const item = record(value)
  if (identity(item, "requestId") !== requestId)
    throw new Error("Conversation receipt belongs to another action")
  flag(item, "applied")
  // A safe integer, so at most `maxPolicyRevision`; never below the first.
  if (time(item, "policyRevision") < minPolicyRevision)
    throw new Error("Invalid conversation policyRevision")
  return item as unknown as ConversationShareResult
}
/**
 * The largest policy revision the schema carries: `expectedPolicyRevision`
 * on a share or revoke and `policyRevision` on a share's answer, a JSON safe
 * integer (tied to the schema in `conversation-validate.test.ts`).
 */
export const maxPolicyRevision = Number.MAX_SAFE_INTEGER
/** The least revision a change may name: 0, which names no grant held. */
export const minExpectedPolicyRevision = 0
/**
 * The least policy revision a share answers or a grant is listed at: a
 * revision is the gateway's journal sequence, which starts at 1, so 0 only
 * ever names "no grant held" in what a change sends.
 */
export const minPolicyRevision = 1

/** Confirm the reply belongs to the requested change and names the exact preset. */
export function conversationApprovalMode(
  value: unknown,
  requestId: string,
  requested: ApprovalMode,
): ConversationSetApprovalModeResult {
  const item = record(value)
  if (identity(item, "requestId") !== requestId || text(item, "mode") !== requested)
    throw new Error("Conversation mode result contradicts the requested change")
  return item as unknown as ConversationSetApprovalModeResult
}

/** Confirm the reply belongs to the requested preference and names that choice. */
export function conversationUsageLimitAutoContinue(
  value: unknown,
  requestId: string,
  requested: boolean,
): ConversationSetUsageLimitAutoContinueResult {
  const item = record(value)
  if (identity(item, "requestId") !== requestId || item.enabled !== requested)
    throw new Error(
      "Conversation usage-limit preference contradicts the requested change",
    )
  return item as unknown as ConversationSetUsageLimitAutoContinueResult
}
/** Correlate the model reply before a caller can display its selection. */
export function conversationModel(
  value: unknown,
  requestId: string,
  requested: string,
): ConversationSetModelResult {
  const item = record(value)
  if (identity(item, "requestId") !== requestId || text(item, "model") !== requested)
    throw new Error("Conversation model result contradicts the requested change")
  oneOf(text(item, "approvalMode"), ["ask", "auto", "full"])
  oneOf(text(item, "effect"), ["subsequentResponses", "nextTurn"])
  return item as unknown as ConversationSetModelResult
}
/**
 * The turns `item` lists, checked as a view's: shared by a view and a page of
 * earlier turns. `targetsListed` says a steering message's target must be
 * listed too, as it must in a view that left nothing out.
 */
function transcriptTurns(item: Record<string, unknown>, targetsListed: boolean) {
  const messages = items(item, "messages", 128)
  const messageIds = new Set<string>()
  const messageStatuses = new Map<string, string>()
  const messageTexts = new Map<string, string>()
  const messageImages = new Map<string, string>()
  const messageFiles = new Map<string, string>()
  const messageUploads = new Map<string, string>()
  const messageApps = new Map<string, string>()
  const messageAgents = new Map<string, string>()
  const messagePlugins = new Map<string, string>()
  const toolPartIds = new Set<string>()
  const noticePartIds = new Set<string>()
  for (const [index, message] of messages.entries()) {
    const executionId = identity(message, "executionId")
    // Only the first turn listed can start partway: what comes before it is
    // read as earlier turns.
    if (message.startsAt !== undefined) {
      if (index !== 0) throw new Error("Conversation turn starts partway after the first")
      const at = record(message.startsAt)
      for (const key of ["part", "byte"])
        if (!Number.isSafeInteger(at[key]) || (at[key] as number) < 0)
          throw new Error("Invalid conversation turn start")
    }
    if (messageIds.has(executionId))
      throw new Error("Conversation response repeats a message execution")
    if (
      message.authenticationRequired !== undefined &&
      typeof message.authenticationRequired !== "boolean"
    )
      throw new Error("Conversation response has invalid authenticationRequired")
    if (message.authenticationRequired === true && message.status !== "failed")
      throw new Error("Conversation authentication refusal requires a failed turn")
    if (message.usageLimit !== undefined) {
      const limit = record(message.usageLimit)
      text(limit, "provider")
      const recovery = text(limit, "recovery")
      oneOf(recovery, ["timed_reset", "user_action", "unknown"])
      if (message.status !== "failed")
        throw new Error("Conversation usage limit requires a failed turn")
      if (recovery === "timed_reset") {
        const resetsAtMs = limit.resetsAtMs
        if (
          typeof resetsAtMs !== "number" ||
          !Number.isSafeInteger(resetsAtMs) ||
          resetsAtMs < 1_704_067_200_000 ||
          resetsAtMs > 4_102_444_800_000
        )
          throw new Error("Conversation usage limit has no reset instant")
      } else if (limit.resetsAtMs !== undefined) {
        throw new Error("Conversation usage limit carries a reset it cannot use")
      }
      if (limit.autoResuming !== undefined && typeof limit.autoResuming !== "boolean")
        throw new Error("Conversation usage limit has invalid autoResuming")
      const planShape = productShape("ConversationUsageLimit")?.properties ?? {}
      for (const field of ["planName", "upgradeUrl"] as const) {
        const rule = planShape[field]
        if (
          limit[field] !== undefined &&
          (rule === undefined ||
            mismatch(limit[field], rule, `ConversationUsageLimit.${field}`) !== undefined)
        )
          throw new Error(`Conversation usage limit has an invalid ${field}`)
      }
      if (limit.upgradeUrl !== undefined && limit.planName === undefined)
        throw new Error("Conversation usage limit has an upgradeUrl without a plan")
    }
    if (
      message.requiredWorkFailed !== undefined &&
      typeof message.requiredWorkFailed !== "boolean"
    )
      throw new Error("Conversation response has invalid requiredWorkFailed")
    if (message.steeringTarget !== undefined) {
      const target = identity(message, "steeringTarget")
      if (target === executionId)
        throw new Error("Conversation steering input targets itself")
      if (targetsListed && !messageIds.has(target))
        throw new Error("Conversation steering input targets later or missing work")
      if (message.steeringOffset === undefined)
        throw new Error("Injected input has no observation offset")
    }
    if (
      message.steeringOffset !== undefined &&
      (!Number.isSafeInteger(message.steeringOffset) ||
        (message.steeringOffset as number) < 0)
    )
      throw new Error("Invalid steering offset")
    let previousOffset = -1
    for (const part of items(message, "parts", 4096)) {
      if (!Number.isSafeInteger(part.offset) || (part.offset as number) <= previousOffset)
        throw new Error("Invalid part order")
      previousOffset = part.offset as number
      const kind = text(part, "kind")
      oneOf(kind, ["text", "thought", "tool", "local_notice"])
      text(part, "text", 65536)
      const toolId = text(part, "toolId", 256)
      const noticeId = text(part, "noticeId", 20)
      const noticeKind = part.noticeKind
      if (
        noticeKind !== undefined &&
        noticeKind !== "review" &&
        noticeKind !== "hook" &&
        noticeKind !== "deadline"
      )
        throw new Error("Conversation local notice has no source")
      if (kind === "tool") {
        if (!toolId.length) throw new Error("Conversation tool part has no tool identity")
        const key = JSON.stringify([executionId, toolId])
        // A tool call is one part, however many updates it has (#418).
        if (toolPartIds.has(key))
          throw new Error("Conversation response repeats a tool call part")
        toolPartIds.add(key)
      } else if (toolId.length) {
        throw new Error("Conversation non-tool part has a tool identity")
      }
      if (kind === "local_notice") {
        if (noticeKind !== "review" && noticeKind !== "hook" && noticeKind !== "deadline")
          throw new Error("Conversation local notice has no source")
        if (
          !/^[1-9][0-9]{0,19}$/.test(noticeId) ||
          (noticeId.length === 20 && noticeId > "18446744073709551615")
        )
          throw new Error("Conversation local notice has no valid identity")
        const key = JSON.stringify([executionId, noticeKind, noticeId])
        if (noticePartIds.has(key))
          throw new Error("Conversation response repeats a local notice identity")
        noticePartIds.add(key)
      } else if (noticeId.length || noticeKind !== undefined) {
        throw new Error("Conversation non-notice part has a notice identity")
      }
      if (part.messageId !== undefined) identity(part, "messageId")
    }
    const userText = text(message, "userText", 65536)
    if (
      typeof message.turn !== "number" ||
      !Number.isSafeInteger(message.turn) ||
      message.turn < 0 ||
      message.turn > 4294967295
    )
      throw new Error("Conversation turn place is invalid")
    // Present only on a turn the gateway sent again for the person, and then true.
    if (message.retried !== undefined && message.retried !== true)
      throw new Error("Conversation retried mark is not true")
    // A turn sent again names the turn it carries on; only such a turn does.
    if (message.resumedFrom !== undefined) {
      if (message.retried !== true)
        throw new Error("Conversation resumedFrom is on a first try")
      identity(message, "resumedFrom")
    }
    if (
      message.resumeAttempt !== undefined &&
      (message.resumedFrom === undefined ||
        typeof message.resumeAttempt !== "number" ||
        !Number.isSafeInteger(message.resumeAttempt) ||
        message.resumeAttempt < 1 ||
        message.resumeAttempt > 255)
    )
      throw new Error("Conversation resumeAttempt is invalid")
    if (message.retryOwed !== undefined && message.retryOwed !== true)
      throw new Error("Conversation retryOwed mark is not true")
    if (
      message.notSent !== undefined &&
      (message.notSent !== true || message.retryOwed !== undefined)
    )
      throw new Error("Conversation notSent mark is invalid")
    if (
      message.retryAtMs !== undefined &&
      (message.retryOwed !== true ||
        typeof message.retryAtMs !== "number" ||
        !Number.isSafeInteger(message.retryAtMs) ||
        message.retryAtMs < 0)
    )
      throw new Error("Conversation retryAtMs is invalid")
    const status = text(message, "status")
    oneOf(status, [
      "queued",
      "running",
      "completed",
      "cancelled",
      "failed",
      "injected",
      "unresolved",
    ])
    const hasSteeringTarget = message.steeringTarget !== undefined
    const hasSteeringOffset = message.steeringOffset !== undefined
    if (
      (status === "injected") !== hasSteeringTarget ||
      hasSteeringTarget !== hasSteeringOffset
    )
      throw new Error("Injected conversation state is incomplete")
    if (message.error !== undefined) text(message, "error", 2048, false)
    if (message.requiredWorkFailed === true) {
      const typedRefusal =
        message.authenticationRequired === true || message.usageLimit !== undefined
      if (!typedRefusal || status !== "failed")
        throw new Error(
          "Conversation required-work failure belongs on a failed authentication refusal or usage limit",
        )
      if (message.error === undefined)
        throw new Error("Conversation required-work failure has no diagnostic")
    }
    messageIds.add(executionId)
    messageStatuses.set(executionId, status)
    messageTexts.set(executionId, userText)
    messageImages.set(
      executionId,
      imagesKey(imageAttachments(message.attachments, "message attachments")),
    )
    const linked = linkedFiles(message.files, "message files")
    const uploaded = uploadedFiles(message.uploads, "message uploads")
    if (linked.length + uploaded.length > bounds.maxMessageFiles)
      throw new Error("Too many message files")
    messageUploads.set(
      executionId,
      JSON.stringify(
        uploaded.map((file) => [file.digest, file.mimeType, file.size, file.name]),
      ),
    )
    messageFiles.set(executionId, filesKey(linked))
    messageApps.set(executionId, messageAppKey(message.app, "message app"))
    const agent = agentSourceKey(message.agent, "message agent")
    if (agent && message.app !== undefined)
      throw new Error("Conversation message names both an app and an agent")
    messageAgents.set(executionId, agent)
    messagePlugins.set(
      executionId,
      pluginKey(message.plugin, agent !== "" || message.app !== undefined),
    )
  }
  return {
    messages,
    messageIds,
    messageStatuses,
    messageTexts,
    messageImages,
    messageFiles,
    messageUploads,
    messageApps,
    messageAgents,
    messagePlugins,
    toolPartIds,
  }
}

/**
 * The tool calls `item` lists, checked as a view's against the turns'
 * `toolPartIds`. `complete` says each call and each tool part has the other.
 */
function transcriptTools(
  item: Record<string, unknown>,
  toolPartIds: ReadonlySet<string>,
  complete: boolean,
) {
  const toolIds = new Set<string>()
  // One execution runs in one process, so its tools share that start's choice.
  const executionHooks = new Map<string, string>()
  for (const tool of items(item, "tools", 128)) {
    // Absent when the process start the call ran under recorded no choice.
    if (Object.hasOwn(tool, "nativeHooks")) {
      const nativeHooks = text(tool, "nativeHooks", 3)
      if (nativeHooks !== "off" && nativeHooks !== "on")
        throw new Error("Invalid native hooks choice")
    }
    const executionId = identity(tool, "executionId")
    if (Object.hasOwn(tool, "nativeHooks")) {
      const recorded = executionHooks.get(executionId)
      if (recorded !== undefined && recorded !== tool.nativeHooks)
        throw new Error("An execution names two native hooks choices")
      executionHooks.set(executionId, tool.nativeHooks as string)
    }
    identity(tool, "toolId")
    const toolKey = JSON.stringify([tool.executionId, tool.toolId])
    if (toolIds.has(toolKey)) throw new Error("Conversation response repeats a tool")
    toolIds.add(toolKey)
    text(tool, "title", 2048)
    const toolKinds = [
      "",
      "read",
      "edit",
      "search",
      "fetch",
      "execute",
      "think",
      "delete",
      "move",
      "switch_mode",
      "other",
    ] as const
    oneOf(text(tool, "kind", 32), toolKinds)
    text(tool, "status", 64)
    text(tool, "details", 16384)
    text(tool, "input", 32768)
    // Present only once the harness named the MCP server and tool; which names
    // are valid is the SDK's rule, and only the published bound is checked here.
    if (tool.mcp !== undefined) {
      const mcp = record(tool.mcp)
      text(mcp, "server", bounds.maxMcpNameBytes, false)
      text(mcp, "tool", bounds.maxMcpNameBytes, false)
      // The UI the gateway read from the server itself; which URIs are valid is
      // the SDK's rule, and only the published bound is checked here.
      if (mcp.resourceUri !== undefined)
        text(mcp, "resourceUri", bounds.maxUiResourceUriBytes, false)
      // The arguments the connection saw, within the same published bound as
      // a review and an app's own call. Absent when it could not match them.
      if (mcp.argumentsJson !== undefined)
        text(mcp, "argumentsJson", bounds.maxMcpArgumentsBytes)
    }
    if (Object.hasOwn(tool, "backgroundTaskId")) {
      const task = text(tool, "backgroundTaskId", bounds.maxBackgroundTaskIdBytes, false)
      if (!new RegExp(bounds.backgroundTaskIdPattern).test(task))
        throw new Error("Invalid background task identity")
    }
    if (tool.structuredContent !== undefined)
      text(tool, "structuredContent", bounds.maxToolStructuredContentBytes)
    // When the gateway heard the call start and settle; absent on calls saved
    // before it kept them, and the end absent while the call runs. Wall-clock
    // times, so an end before its start (a clock step) is the reader's to clamp.
    for (const key of ["startedAtMs", "endedAtMs"]) {
      const at = tool[key]
      if (at !== undefined && (!Number.isSafeInteger(at) || (at as number) < 0))
        throw new Error(`Invalid conversation tool ${key}`)
    }
    // The files the call changed, as the agent reported them; absent when it
    // reported none. Each side is cut to its bound, and says so.
    if (tool.changes !== undefined) {
      for (const change of items(tool, "changes", 16)) {
        text(change, "path", 4096, false)
        if (change.before !== undefined) text(change, "before", 7000)
        text(change, "after", 7000)
        if (typeof change.cut !== "boolean")
          throw new Error("Invalid conversation tool change")
      }
    }
    // Present only when changes leaves out files the call changed.
    if (tool.changesCut !== undefined && typeof tool.changesCut !== "boolean")
      throw new Error("Invalid conversation tool changesCut")
    if (tool.steps !== undefined) {
      const stepIds = new Set<string>()
      for (const step of items(tool, "steps", bounds.maxToolSteps)) {
        const stepId = identity(step, "toolId")
        if (stepIds.has(stepId))
          throw new Error("Conversation tool repeats a subagent step")
        stepIds.add(stepId)
        text(step, "title", 2048)
        oneOf(text(step, "kind", 32), toolKinds)
        text(step, "status", 64)
        for (const key of ["startedAtMs", "endedAtMs"]) {
          const at = step[key]
          if (at !== undefined && (!Number.isSafeInteger(at) || (at as number) < 0))
            throw new Error(`Invalid conversation tool step ${key}`)
        }
      }
    }
    if (tool.stepsCut !== undefined && typeof tool.stepsCut !== "boolean")
      throw new Error("Invalid conversation tool stepsCut")
  }
  if (complete) {
    for (const toolKey of toolIds) {
      if (!toolPartIds.has(toolKey))
        throw new Error("Conversation tool is orphaned from its message")
    }
    for (const toolKey of toolPartIds) {
      if (!toolIds.has(toolKey))
        throw new Error("Conversation tool part has no matching tool state")
    }
  }
  return toolIds
}

export function conversationView(value: unknown, expected: string): ConversationView {
  const item = record(value)
  if (identity(item, "conversationId") !== expected)
    throw new Error("Conversation response belongs to another conversation")
  identity(item, "revision")
  // The gateway's time the view was sent at: what each deadline's `dueAtMs`
  // is measured against (`clientDueAtMs`).
  const serverNowMs = item.serverNowMs
  if (
    typeof serverNowMs !== "number" ||
    !Number.isSafeInteger(serverNowMs) ||
    serverNowMs < 1
  )
    throw new Error("Invalid conversation serverNowMs")
  if (
    item.usageLimitAutoContinue !== undefined &&
    typeof item.usageLimitAutoContinue !== "boolean"
  )
    throw new Error("Conversation response has invalid usageLimitAutoContinue")
  optionalText(item, "title", bounds.maxConversationTitleBytes)
  flag(item, "truncated")
  flag(item, "earlier")
  flag(item, "queueComplete")
  oneOf(text(item, "transcriptState", maxTranscriptStateBytes, false), transcriptStates)
  const committedMode = text(item, "approvalMode", 4, false)
  const offeredModes = approvalModeChoices(item.approvalModes)
  if (!offeredModes.some((choice) => choice.id === committedMode))
    throw new Error("Conversation mode is unavailable for its model")
  if (item.approvalModeChange !== undefined) {
    const change = record(item.approvalModeChange)
    identity(change, "requestId")
    const requested = text(change, "requestedMode", 4, false)
    if (!offeredModes.some((choice) => choice.id === requested))
      throw new Error("Conversation requested mode is unavailable")
    oneOf(text(change, "status"), ["changing", "recovery_required"])
  }
  if (item.modelChange !== undefined) {
    const change = record(item.modelChange)
    identity(change, "requestId")
    text(change, "requestedModel", 256, false)
    oneOf(text(change, "status"), ["changing", "recovery_required"])
  }
  if (item.modelChangeEffect !== undefined)
    oneOf(text(item, "modelChangeEffect"), ["subsequentResponses", "nextTurn"])
  text(item, "model", 256, false)
  if (item.interactionViewError !== undefined)
    text(item, "interactionViewError", 2048, false)
  const {
    messages,
    messageStatuses,
    messageTexts,
    messageImages,
    messageFiles,
    messageUploads,
    messageApps,
    messageAgents,
    messagePlugins,
    toolPartIds,
  } = transcriptTurns(item, !item.truncated && !item.earlier)
  const pendingIds = new Set<string>()
  for (const pending of items(item, "pending", 128)) {
    const executionId = identity(pending, "executionId")
    if (pendingIds.has(executionId))
      throw new Error("Conversation response repeats a pending execution")
    const status = messageStatuses.get(executionId)
    if (status !== undefined && status !== "queued")
      throw new Error("Pending execution is not queued")
    if (status === undefined && !item.truncated)
      throw new Error("Pending execution is missing its message")
    pendingIds.add(executionId)
    const pendingText = text(pending, "text", 8192)
    const pendingImages = imagesKey(
      imageAttachments(pending.attachments, "pending attachments"),
    )
    const pendingFiles = filesKey(linkedFiles(pending.files, "pending files"))
    const uploaded = uploadedFiles(pending.uploads, "pending uploads")
    if (
      linkedFiles(pending.files, "pending files").length + uploaded.length >
      bounds.maxMessageFiles
    )
      throw new Error("Too many pending files")
    const pendingUploads = JSON.stringify(
      uploaded.map((file) => [file.digest, file.mimeType, file.size, file.name]),
    )
    const pendingApp = messageAppKey(pending.app, "pending app")
    const pendingAgent = agentSourceKey(pending.agent, "pending agent")
    if (pendingAgent && pending.app !== undefined)
      throw new Error("Conversation pending input names both an app and an agent")
    const pendingPlugin = pluginKey(
      pending.plugin,
      pendingAgent !== "" || pending.app !== undefined,
    )
    oneOf(text(pending, "mode"), ["queued", "steering"])
    // The waiting input and its queued message are one submission seen twice;
    // the same text over different images is as contradictory as different text.
    if (
      !item.truncated &&
      item.queueComplete &&
      (messageTexts.get(executionId) !== pendingText ||
        messageImages.get(executionId) !== pendingImages ||
        messageFiles.get(executionId) !== pendingFiles ||
        messageApps.get(executionId) !== pendingApp ||
        messageAgents.get(executionId) !== pendingAgent ||
        messagePlugins.get(executionId) !== pendingPlugin ||
        messageUploads.get(executionId) !== pendingUploads)
    )
      throw new Error("Pending execution contradicts its queued message")
  }
  // Each waiting question is listed by a small entry under its key: all it
  // asks is read with `questionReview` and checked there.
  questionEntries(item)
  // Each waiting review is listed by its key alone, small and of one size:
  // what it shows is read with `permissionReview` and checked there.
  const reviewKeys = new Set<string>()
  for (const entry of items(item, "permissions", bounds.maxListedReviews)) {
    const key = text(entry, "review", 32)
    if (!reviewKeyPattern.test(key)) throw new Error("Invalid conversation review key")
    if (reviewKeys.has(key)) throw new Error("Conversation response repeats a review")
    reviewKeys.add(key)
    oneOf(text(entry, "origin", 16), ["harness", "app"])
    text(entry, "toolName", bounds.maxReviewEntryToolNameBytes)
  }
  const toolIds = transcriptTools(item, toolPartIds, !item.truncated)
  if (item.runtime !== undefined) {
    const runtime = record(item.runtime)
    for (const key of ["model", "provider", "workspace"]) text(runtime, key, 4096)
    text(runtime, "agent", 32, false)
    text(runtime, "modelName", 256, false)
    if (
      !Number.isSafeInteger(runtime.contextWindowTokens) ||
      (runtime.contextWindowTokens as number) < 1 ||
      (runtime.contextWindowTokens as number) > 4294967295
    )
      throw new Error("Invalid conversation model context window")
    flag(runtime, "reasoning")
  }
  if (item.setup !== undefined) {
    const setups = items(item, "setup", 2)
    if (!setups.length) throw new Error("Invalid conversation setup")
    for (const setup of setups) machineSetup(setup)
  }
  if (item.lease !== undefined) lease(item.lease)
  const artifacts = items(item, "artifacts", 64)
  for (const artifact of artifacts) conversationArtifact(artifact)
  if (
    typeof item.artifactsTotal !== "number" ||
    !Number.isSafeInteger(item.artifactsTotal) ||
    item.artifactsTotal < artifacts.length ||
    item.artifactsTotal > 0xffff_ffff
  )
    throw new Error("Invalid conversation artifacts total")
  if (item.artifactsUnread !== undefined) flag(item, "artifactsUnread")
  for (const note of items(item, "notes", 64)) conversationNote(note)
  const unreadIds = new Set<string>()
  for (const part of items(item, "unreadable", 32)) {
    const id = conversationUnreadable(part)
    if (unreadIds.has(id)) throw new Error("Repeated conversation unreadable id")
    unreadIds.add(id)
  }
  flag(item, "unreadableTruncated")
  const handoffIds = new Set<string>()
  for (const handoff of items(item, "handoffs", 256)) {
    const id = conversationHandoff(handoff)
    if (handoffIds.has(id)) throw new Error("Repeated conversation handoff id")
    handoffIds.add(id)
  }
  const capabilities = record(item.capabilities)
  const capabilityKeys = [
    "queue",
    "steer",
    "resume",
    "permissions",
    "imageInput",
    "agentFeatures",
  ]
  for (const key of capabilityKeys.slice(0, 5)) flag(capabilities, key)
  const confirmed =
    item.transcriptState === "complete" || item.transcriptState === "complete_empty"
  if (
    !confirmed &&
    (item.queueComplete ||
      capabilities.queue ||
      capabilities.steer ||
      capabilities.permissions ||
      pendingIds.size)
  )
    throw new Error("Unconfirmed conversation history offers controls")
  if (
    item.transcriptState === "complete_empty" &&
    (messages.length || pendingIds.size || toolIds.size)
  )
    throw new Error("Empty conversation history contains transcript evidence")
  const features = record(capabilities.agentFeatures)
  const featureValues = {
    permissionDenial: PermissionDenialSupport,
    nativeHookSuppression: NativeHookSuppressionSupport,
    nativeHooks: NativeHooksChoice,
    compactionReporting: CompactionReportingSupport,
    modelSwitchReporting: ModelSwitchReportingSupport,
    permissionDeferral: PermissionDeferralSupport,
    elicitationForwarding: ElicitationForwardingSupport,
    preToolPolicy: PreToolPolicySupport,
    policyEndTurn: PolicyEndTurnSupport,
    policyCloseSession: PolicyCloseSessionSupport,
    incomingElicitation: IncomingElicitationSupport,
  } as const
  for (const [key, values] of Object.entries(featureValues))
    oneOf(text(features, key), Object.values(values))
  const lifecycle = record(item.lifecycle)
  const phase = text(lifecycle, "phase")
  oneOf(phase, ["absent", "starting", "attached", "failed"])
  const attachmentFailure = (value: unknown) => {
    const failure = record(value)
    text(failure, "message", 2048, false)
    return text(failure, "code")
  }
  if (phase === "failed") {
    oneOf(
      attachmentFailure(lifecycle.failure),
      Object.values(ConversationStartupFailureCode),
    )
  } else if (lifecycle.failure !== undefined) {
    throw new Error("Conversation lifecycle failure contradicts its phase")
  }
  if (lifecycle.evidenceFailure !== undefined)
    oneOf(attachmentFailure(lifecycle.evidenceFailure), ["audit"])
  if (
    lifecycle.evidenceFailure !== undefined &&
    record(lifecycle.evidenceFailure).code !== "audit"
  )
    throw new Error("Conversation lifecycle evidence has an invalid cause")
  return item as unknown as ConversationView
}

// Each set is checked against the generated type both ways: a value the schema
// gains or loses fails to compile here rather than being refused on the wire.
const leaseValues = {
  state: {
    live: true,
    ending: true,
    ended: true,
    interrupted: true,
    refused: true,
    unreadable: true,
  } satisfies Record<ConversationLease["state"], true>,
  environment: {
    here: true,
    ssh: true,
    peer: true,
    boat: true,
    org_sandbox: true,
  } satisfies Record<NonNullable<ConversationLease["environment"]>, true>,
  sandbox: { harness_default: true, none: true } satisfies Record<
    NonNullable<ConversationLease["sandbox"]>,
    true
  >,
  cause: {
    stopped: true,
    closed: true,
    revoked: true,
    expired: true,
    lost: true,
    idle: true,
  } satisfies Record<NonNullable<ConversationLease["cause"]>, true>,
  cleanup: { confirmed: true, forced: true, not_held: true } satisfies Record<
    NonNullable<ConversationLease["cleanup"]>,
    true
  >,
  refusal: {
    sandbox_unavailable: true,
    environment_unreachable: true,
    environment_version_mismatch: true,
    environment_busy: true,
    agent_unavailable: true,
    environment_platform_unsupported: true,
    environment_install_failed: true,
  } satisfies Record<NonNullable<ConversationLease["refusal"]>, true>,
}

type LeaseField = "required" | "optional" | "absent"
type LeaseShape = Record<
  "revision" | "environment" | "sandbox" | "cause" | "cleanup" | "refusal" | "commands",
  LeaseField
> & {
  /** Whether events can have been dropped: only once it stopped accepting them. */
  dropped: boolean
}

const issued = {
  revision: "required",
  environment: "required",
  sandbox: "required",
  refusal: "absent",
  commands: "absent",
} as const

/** Which fields each state carries: exactly what the gateway's `lease_view`
 * can produce. A lease is issued with its terms and revision; a cause once it
 * is ending, a cleanup once that is reported (late, for an interrupted one);
 * events are dropped only after it stopped accepting them; commands are
 * counted only while it can still have them running. A refused lease
 * has its terms and refusal and nothing after; an unreadable one claims
 * nothing at all. */
const leaseShapes = {
  live: {
    ...issued,
    cause: "absent",
    cleanup: "absent",
    commands: "optional",
    dropped: false,
  },
  ending: {
    ...issued,
    cause: "required",
    cleanup: "absent",
    commands: "optional",
    dropped: false,
  },
  ended: { ...issued, cause: "required", cleanup: "required", dropped: true },
  interrupted: {
    ...issued,
    cause: "required",
    cleanup: "optional",
    dropped: true,
  },
  refused: {
    ...issued,
    refusal: "required",
    cause: "absent",
    cleanup: "absent",
    dropped: false,
  },
  unreadable: {
    revision: "absent",
    environment: "absent",
    sandbox: "absent",
    cause: "absent",
    cleanup: "absent",
    refusal: "absent",
    commands: "absent",
    dropped: false,
  },
} satisfies Record<ConversationLease["state"], LeaseShape>

/** Getting the conversation's cloud machine ready: its steps, in order. */
function machineSetup(item: Record<string, unknown>) {
  if (!word(item, "state", ["running", "ready", "failed"]))
    throw new Error("Invalid conversation setup state")
  if (item.executionId !== undefined) identity(item, "executionId")
  const steps = items(item, "steps", 8)
  if (!steps.length) throw new Error("Invalid conversation setup steps")
  for (const step of steps) {
    if (
      !word(step, "step", ["creating", "waking", "installing", "connecting", "starting"])
    )
      throw new Error("Invalid conversation setup step")
    time(step, "startedAtMs")
    if (step.endedAtMs !== undefined) time(step, "endedAtMs")
  }
}

/** The view's lease: the published shape, and only the fields its state
 * carries, so a lease that contradicts itself is refused rather than shown. */
function lease(value: unknown) {
  const item = record(value)
  for (const [key, values] of Object.entries(leaseValues)) {
    const field = item[key]
    if (key !== "state" && field === undefined) continue
    if (typeof field !== "string" || !Object.hasOwn(values, field))
      throw new Error(`Invalid conversation lease ${key}`)
  }
  const count = (key: string, min: number) => {
    const field = item[key]
    if (!Number.isSafeInteger(field) || (field as number) < min)
      throw new Error(`Invalid conversation lease ${key}`)
  }
  if (item.revision !== undefined) count("revision", 1)
  count("droppedEvents", 0)
  // At most the four commands a lease lets run at once.
  if (item.commands !== undefined) {
    count("commands", 1)
    if ((item.commands as number) > 4)
      throw new Error("Invalid conversation lease commands")
  }
  const shape: LeaseShape = leaseShapes[item.state as ConversationLease["state"]]
  for (const key of [
    "revision",
    "environment",
    "sandbox",
    "cause",
    "cleanup",
    "refusal",
    "commands",
  ] as const) {
    const present = item[key] !== undefined
    if ((shape[key] === "required" && !present) || (shape[key] === "absent" && present))
      throw new Error(`Invalid conversation lease ${key}`)
  }
  if (!shape.dropped && item.droppedEvents !== 0)
    throw new Error("Invalid conversation lease droppedEvents")
  // The machine's name, exactly when the lease names a machine of its own:
  // an SSH destination, or a paired environment's `peer:` and its key, 32
  // bytes in lowercase hex, as the gateway writes it.
  if (item.environment === "ssh") text(item, "host", 253, false)
  else if (item.environment === "peer") {
    if (typeof item.host !== "string" || !PEER_ENVIRONMENT.test(item.host))
      throw new Error("Invalid conversation lease host")
  } else if (item.host !== undefined) throw new Error("Invalid conversation lease host")
}

/** A paired environment's name: `peer:` and its 32-byte key in lowercase hex. */
const PEER_ENVIRONMENT = /^peer:[0-9a-f]{64}$/

const ARTIFACT_ID = /^[0-9a-f]{32}$/

/** One artifact the view lists: the published shape, closed. The conversation
 * keeps an artifact as one of its uploads, so it is bounded as an upload is. */
function conversationArtifact(item: Record<string, unknown>) {
  if (typeof item.artifactId !== "string" || !ARTIFACT_ID.test(item.artifactId))
    throw new Error("Invalid conversation artifact artifactId")
  if (
    typeof item.version !== "number" ||
    !Number.isSafeInteger(item.version) ||
    item.version < 1 ||
    item.version > bounds.maxArtifactVersions
  )
    throw new Error("Invalid conversation artifact version")
  const source = record(item.source)
  const kind = text(source, "kind")
  oneOf(kind, ["lease", "person", "app"])
  if (kind === "lease") text(source, "lease", 128, false)
  else if (source.lease !== undefined)
    throw new Error("Invalid conversation artifact source")
  if (kind === "app") text(source, "app", 64, false)
  else if (source.app !== undefined)
    throw new Error("Invalid conversation artifact source")
  const actor = record(item.actor)
  const acting = text(actor, "kind")
  oneOf(acting, ["person", "agent"])
  if ((acting === "agent") !== (kind === "lease"))
    throw new Error("Invalid conversation artifact actor")
  identity(actor, "person")
  identity(actor, "surface")
  if (
    actor.personName !== undefined &&
    [...text(actor, "personName", 256, false)].length > 64
  )
    throw new Error("Invalid conversation artifact actor personName")
  if (
    acting === "agent"
      ? actor.executionId !== item.executionId
      : actor.executionId !== undefined
  )
    throw new Error("Invalid conversation artifact actor")
  if (actor.executionId !== undefined) identity(actor, "executionId")
  if (
    typeof item.recordedAt !== "number" ||
    !Number.isSafeInteger(item.recordedAt) ||
    item.recordedAt < 0
  )
    throw new Error("Invalid conversation artifact recordedAt")
  if (item.executionId !== undefined) identity(item, "executionId")
  text(item, "name", 255, false)
  if (!validDigest(item.digest)) throw new Error("Invalid conversation artifact digest")
  if (!validMediaType(item.mimeType))
    throw new Error("Invalid conversation artifact mimeType")
  if (!validSize(item.size, MAX_UPLOAD_BYTES))
    throw new Error("Invalid conversation artifact size")
  if (
    item.commentId !== undefined &&
    (typeof item.commentId !== "string" || !ARTIFACT_ID.test(item.commentId))
  )
    throw new Error("Invalid conversation artifact commentId")
}

/** Where a note stands, with the turn that took it and why it was retired
 * present exactly when its state says so. */
function noteState(item: Record<string, unknown>) {
  const state = text(item, "deliveryState")
  oneOf(state, ["recorded", "pending", "assigned", "retired"])
  if ((state === "assigned") !== (item.executionId !== undefined))
    throw new Error("Invalid conversation note executionId")
  if (item.executionId !== undefined) identity(item, "executionId")
  if ((state === "retired") !== (item.retiredReason !== undefined))
    throw new Error("Invalid conversation note retiredReason")
  if (item.retiredReason !== undefined)
    oneOf(text(item, "retiredReason"), ["expired", "permission_lost", "withdrawn"])
}
/** A note's text and its acceptance time, as its receipt and the view state them. */
function noteAccepted(item: Record<string, unknown>) {
  text(item, "messageId", 64, false)
  const acceptedAtMs = item.acceptedAtMs
  if (
    typeof acceptedAtMs !== "number" ||
    !Number.isSafeInteger(acceptedAtMs) ||
    acceptedAtMs < 0
  )
    throw new Error("Invalid conversation acceptedAtMs")
}

/** One record the view could not read: its position, and the turn it follows. */
function conversationUnreadable(item: Record<string, unknown>): string {
  const id = text(item, "id", 20, false)
  if (!/^(0|[1-9][0-9]*)$/.test(id)) throw new Error("Invalid conversation unreadable id")
  if (item.afterExecutionId !== undefined) identity(item, "afterExecutionId")
  return id
}

/**
 * A handoff the view lists: a switch carries the agent and model either side
 * of it and no copied turns, a fork the copied turns and neither agent.
 */
function conversationHandoff(item: Record<string, unknown>): string {
  const id = text(item, "handoffId", 64, false)
  const kind = text(item, "kind")
  oneOf(kind, ["switch", "restart", "fork"])
  time(item, "atMs")
  if (item.afterExecutionId !== undefined) identity(item, "afterExecutionId")
  const switched = kind === "switch"
  for (const key of ["from", "to"]) {
    if ((item[key] !== undefined) !== (switched || (key === "to" && kind === "restart")))
      throw new Error(`Invalid conversation handoff ${key}`)
    if (item[key] === undefined) continue
    const agent = record(item[key])
    if (agent.agent !== undefined) text(agent, "agent", 32, false)
    text(agent, "model", 256, false)
  }
  if (item.turns !== undefined) {
    if (kind !== "fork") throw new Error("Invalid conversation handoff turns")
    for (const turn of items(item, "turns", 256)) {
      pluginKey(turn.plugin, agentSourceKey(turn.agent, "carried input agent") !== "")
      for (const key of ["said", "reply"])
        if (turn[key] !== undefined) text(turn, key, 8192, false)
    }
  }
  if (item.omittedTurns !== undefined) {
    const omitted = item.omittedTurns
    if (
      !Number.isSafeInteger(omitted) ||
      (omitted as number) < 0 ||
      (omitted as number) > 4294967295
    )
      throw new Error("Invalid conversation handoff omittedTurns")
  }
  return id
}

/** One note the view lists: the published shape, closed. */
function conversationNote(item: Record<string, unknown>) {
  noteAccepted(item)
  text(item, "text", 8192, false)
  oneOf(text(item, "delivery"), ["record_only", "next_turn"])
  noteState(item)
  if (item.afterExecutionId !== undefined) identity(item, "afterExecutionId")
  const author = record(item.author)
  const kind = text(author, "kind")
  oneOf(kind, ["owner", "grant", "agent"])
  text(author, "surface", 256, false)
  if (kind === "agent" ? author.agent === undefined : author.agent !== undefined)
    throw new Error("Conversation note author and agent origin disagree")
  agentSourceKey(author.agent, "note agent")
}

/** Confirm a note's receipt answers the request that left it. */
export function conversationMessageReceipt(
  value: unknown,
  requestId: string,
): ConversationMessageReceipt {
  const item = record(value)
  if (identity(item, "requestId") !== requestId)
    throw new Error("Conversation receipt belongs to another action")
  noteAccepted(item)
  noteState(item)
  return item as unknown as ConversationMessageReceipt
}

/** Confirm a note's status answers the request looked up: a found note
 * carries its name, time and state; one not found carries none of them. */
export function conversationMessageStatus(
  value: unknown,
  requestId: string,
): ConversationMessageStatusResult {
  const item = record(value)
  if (identity(item, "requestId") !== requestId)
    throw new Error("Conversation status belongs to another action")
  flag(item, "found")
  if (item.found) {
    noteAccepted(item)
    noteState(item)
  } else if (
    ["messageId", "acceptedAtMs", "deliveryState", "executionId", "retiredReason"].some(
      (key) => item[key] !== undefined,
    )
  )
    throw new Error("Conversation status describes a note it did not find")
  return item as unknown as ConversationMessageStatusResult
}

export function conversationReorder(
  value: unknown,
  requestId: string,
): ConversationReorderResult {
  const item = record(value)
  if (identity(item, "requestId") !== requestId)
    throw new Error("Conversation reorder belongs to another action")
  oneOf(text(item, "outcome"), [
    "applied",
    "unchanged",
    "queue_changed",
    "priority_conflict",
  ])
  return item as unknown as ConversationReorderResult
}

/** Null, or text of 1 to `max` UTF-8 bytes: what a summary has not got is null, never "". */
function optionalText(item: Record<string, unknown>, key: string, max: number) {
  return item[key] === null ? null : text(item, key, max, false)
}
function time(item: Record<string, unknown>, key: string) {
  const value = item[key]
  if (!Number.isSafeInteger(value) || (value as number) < 0)
    throw new Error(`Invalid conversation ${key}`)
  return value as number
}

/**
 * The waiting questions a view or a list row names, each by a small entry
 * under its own key: all it asks is read with `questionReview` and checked
 * there.
 */
function questionEntries(
  item: Record<string, unknown>,
): { question: string; message: string }[] {
  const questionKeys = new Set<string>()
  return items(item, "questions", bounds.maxOpenQuestions).map((entry) => {
    const key = text(entry, "question", 32)
    if (!reviewKeyPattern.test(key)) throw new Error("Invalid conversation question key")
    if (questionKeys.has(key)) throw new Error("Conversation response repeats a question")
    questionKeys.add(key)
    return {
      question: key,
      message: text(entry, "message", bounds.maxQuestionEntryMessageBytes),
    }
  })
}

/** One summary row, for a list and for an observation page. */
function summaryRow(
  row: Record<string, unknown>,
  archived: boolean,
  seen: Set<string>,
  filter: string,
): ConversationSummary {
  const conversationId = identity(row, "conversationId")
  if (!conversationIdPattern.test(conversationId) || seen.has(conversationId))
    throw new Error("Invalid conversation conversationId")
  seen.add(conversationId)
  flag(row, "running")
  flag(row, "archived")
  if (row.archived !== archived) throw new Error(filter)
  // A conversation in the default channel carries no channelId; one in a made
  // channel names it, and naming "default" would be a second way to say none.
  if (
    Object.hasOwn(row, "channelId") &&
    (typeof row.channelId !== "string" || !madeChannelIdPattern.test(row.channelId))
  )
    throw new Error("Invalid conversation channelId")
  const since = Object.hasOwn(row, "runningSinceMs")
    ? time(row, "runningSinceMs")
    : undefined
  if (since !== undefined && row.running !== true)
    throw new Error("Invalid conversation runningSinceMs")
  return {
    conversationId,
    title: optionalText(row, "title", bounds.maxConversationTitleBytes),
    preview: optionalText(row, "preview", bounds.maxConversationPreviewBytes),
    createdAtMs: time(row, "createdAtMs"),
    updatedAtMs: time(row, "updatedAtMs"),
    running: row.running as boolean,
    archived: row.archived as boolean,
    ...(Object.hasOwn(row, "channelId") ? { channelId: row.channelId as string } : {}),
    ...(Object.hasOwn(row, "ask") ? { ask: ownerAsk(row.ask) } : {}),
    ...(Object.hasOwn(row, "questions") ? { questions: questionEntries(row) } : {}),
    ...(since === undefined ? {} : { runningSinceMs: since }),
    ...(Object.hasOwn(row, "plan") ? { plan: planProgress(row.plan) } : {}),
  }
}

function planProgress(value: unknown): ConversationPlanProgress {
  const plan = record(value)
  const [completed, inProgress, total] = [plan.completed, plan.inProgress, plan.total]
  if (
    !Number.isSafeInteger(completed) ||
    !Number.isSafeInteger(inProgress) ||
    !Number.isSafeInteger(total) ||
    (completed as number) < 0 ||
    (inProgress as number) < 0 ||
    (total as number) < 1 ||
    (total as number) > bounds.maxPlanSteps ||
    (completed as number) + (inProgress as number) > (total as number)
  )
    throw new Error("Invalid conversation plan")
  return {
    completed: completed as number,
    inProgress: inProgress as number,
    total: total as number,
  }
}

const madeChannelIdPattern = /^ch_[a-z2-7]{10}$/

export function validOwnerAskId(value: unknown): value is string {
  const shape = productShape("OwnerAsk")?.properties?.askId
  return shape !== undefined && mismatch(value, shape, "askId") === undefined
}

/**
 * A decision an agent asked the owner, held to the schema's bounds: a short
 * question, two to four choices with distinct labels, the index of the one
 * recommended, and a one-line reason. An access request also names the mode
 * it would raise the chat to and the three lines of what that allows.
 */
function ownerAsk(value: unknown): OwnerAsk {
  const ask = record(value)
  const askId = text(ask, "askId", 32, false)
  if (!validOwnerAskId(askId)) throw new Error("Invalid conversation askId")
  const choices = items(ask, "choices", 4).map((choice) => {
    const undo = word(choice, "undo", ["easy", "costly", "no"] as const)
    const effort = word(choice, "effort", ["small", "medium", "large"] as const)
    const pros = lines(choice, "pros")
    const cons = lines(choice, "cons")
    return {
      label: text(choice, "label", 40, false),
      consequence: text(choice, "consequence", 200, false),
      ...(undo === undefined ? {} : { undo }),
      ...(effort === undefined ? {} : { effort }),
      ...(pros === undefined ? {} : { pros }),
      ...(cons === undefined ? {} : { cons }),
      ...(Object.hasOwn(choice, "detail")
        ? { detail: multiline(choice, "detail", shapeBytes("OwnerAskChoice", "detail")) }
        : {}),
    }
  })
  if (
    choices.length < 2 ||
    new Set(choices.map((choice) => choice.label)).size !== choices.length
  )
    throw new Error("Invalid conversation choices")
  const recommended = ask.recommended
  if (
    !Number.isSafeInteger(recommended) ||
    (recommended as number) < 0 ||
    (recommended as number) >= choices.length
  )
    throw new Error("Invalid conversation recommended")
  const autoPick = word(ask, "autoPick", ["allowed", "never"] as const)
  return {
    askId,
    question: text(ask, "question", 160, false),
    choices,
    recommended: recommended as number,
    reason: text(ask, "reason", 200, false),
    askedAtMs: time(ask, "askedAtMs"),
    ...(ask.shownAtMs === undefined ? {} : { shownAtMs: time(ask, "shownAtMs") }),
    ...(ask.callPauseEndedAtMs === undefined
      ? {}
      : { callPauseEndedAtMs: time(ask, "callPauseEndedAtMs") }),
    ...(ask.access === undefined ? {} : { access: askAccess(ask.access) }),
    ...(Object.hasOwn(ask, "summary")
      ? { summary: text(ask, "summary", 200, false) }
      : {}),
    ...(autoPick === undefined ? {} : { autoPick }),
    ...(Object.hasOwn(ask, "background")
      ? { background: multiline(ask, "background", shapeBytes("OwnerAsk", "background")) }
      : {}),
    ...(Object.hasOwn(ask, "steps") ? { steps: lines(ask, "steps", 6) } : {}),
    ...(Object.hasOwn(ask, "assumptions") ? { assumptions: assumptions(ask) } : {}),
    ...(Object.hasOwn(ask, "askedOf")
      ? { askedOf: text(ask, "askedOf", 256, false) }
      : {}),
    ...(Object.hasOwn(ask, "kind")
      ? (() => {
          const kind = word(ask, "kind", ["rule"] as const)
          if (kind === undefined) throw new Error("Invalid conversation ask kind")
          if (autoPick === "allowed" || ask.access !== undefined) {
            throw new Error("Invalid conversation rule ask")
          }
          return { kind }
        })()
      : {}),
    ...(ask.screeningDeadlineMs === undefined
      ? {}
      : { screeningDeadlineMs: time(ask, "screeningDeadlineMs") }),
    ...(Object.hasOwn(ask, "stakes")
      ? (() => {
          const stakes = word(ask, "stakes", ["low", "medium", "high"] as const)
          if (stakes === undefined) throw new Error("Invalid conversation ask stakes")
          return { stakes }
        })()
      : {}),
    ...(Object.hasOwn(ask, "whyYou") ? { whyYou: text(ask, "whyYou", 160, false) } : {}),
  }
}

function assumptions(ask: Record<string, unknown>): NonNullable<OwnerAsk["assumptions"]> {
  const most = productShape("OwnerAsk")?.properties?.assumptions?.maxItems
  if (most === undefined) throw new Error("OwnerAsk.assumptions has no count bound")
  return items(ask, "assumptions", most).map((assumption) => {
    const basis = word(assumption, "basis", ["guess", "fact", "rule"] as const)
    if (basis === undefined) throw new Error("Invalid conversation assumption basis")
    let rule: OwnerAskRuleRef | undefined
    if (basis === "rule") {
      const rawRule = record(assumption.rule)
      const rev = count(rawRule, "rev")
      if (rev < 1) throw new Error("Invalid conversation assumption rule rev")
      rule = {
        id: schemaText(rawRule, "id", "OwnerAskRuleRef"),
        rev,
      }
    } else if (Object.hasOwn(assumption, "rule")) {
      throw new Error("Unexpected rule reference on non-rule assumption")
    }
    return {
      text: schemaText(assumption, "text", "OwnerAskAssumption"),
      basis,
      ...(rule === undefined ? {} : { rule }),
    }
  })
}

export function decisionWordsKept(words: string, kind: "decided" | "returned"): string {
  const bound = shapeBytes(
    "OwnerDecisionOutcome",
    kind === "returned" ? "reason" : "text",
  )
  const said = words.trim()
  const bytes = utf8.encode(said)
  if (bytes.length <= bound) return said
  let end = bound
  while (end > 0 && (bytes[end] & 0xc0) === 0x80) end -= 1
  return new TextDecoder().decode(bytes.subarray(0, end))
}

function shapeBytes(shape: ProductShapeName, field: string): number {
  const bound = productShape(shape)?.properties?.[field]?.["x-utf8MaxBytes"]
  if (bound === undefined) throw new Error(`${shape}.${field} has no byte bound`)
  return bound
}

/** A control character other than a tab or a line break. */
function controlBesidesLines(character: string): boolean {
  const code = character.charCodeAt(0)
  return (code < 0x20 && code !== 0x09 && code !== 0x0a) || code === 0x7f
}

/** Text of 1 to `max` UTF-8 bytes that may run over lines, as Markdown does. */
function multiline(item: Record<string, unknown>, key: string, max: number): string {
  const value = item[key]
  if (
    typeof value !== "string" ||
    !value.trim().length ||
    utf8.encode(value).byteLength > max ||
    [...value].some(controlBesidesLines)
  )
    throw new Error(`Invalid conversation ${key}`)
  return value
}

/** What an access request would raise the chat to, and what that allows. */
function askAccess(value: unknown): NonNullable<OwnerAsk["access"]> {
  const access = record(value)
  const mode = access.mode
  if (mode !== "auto" && mode !== "full") throw new Error("Invalid conversation access")
  const listed = access.grants
  if (!Array.isArray(listed) || listed.length !== 3)
    throw new Error("Invalid conversation access")
  const grants = listed.map((grant) => text({ grant }, "grant", 200, false))
  return { mode, grants }
}

/** An ask's optional one-word field, when it is there: one of `words`. */
function word<const Word extends string>(
  item: Record<string, unknown>,
  key: string,
  words: readonly Word[],
): Word | undefined {
  if (!Object.hasOwn(item, key)) return undefined
  if (!words.includes(item[key] as Word)) throw new Error(`Invalid conversation ${key}`)
  return item[key] as Word
}

/** A choice's pros or cons, when there: one or two lines of 120 bytes. */
function lines(
  item: Record<string, unknown>,
  key: string,
  most = 2,
): string[] | undefined {
  if (!Object.hasOwn(item, key)) return undefined
  const value = item[key]
  if (!Array.isArray(value) || value.length > most)
    throw new Error(`Invalid conversation ${key}`)
  return value.map((line: unknown) => {
    if (typeof line !== "string" || !line.length || utf8.encode(line).byteLength > 120)
      throw new Error(`Invalid conversation ${key}`)
    return line
  })
}

/** Whether `conversation.pauseAutoPick` changed anything. */
export function pauseAutoPickApplied(value: unknown): boolean {
  const item = record(value)
  flag(item, "applied")
  return item.applied as boolean
}

/**
 * A conversation's decisions as `conversation.decisions` listed them, newest
 * first: each ask held to `ownerAsk`'s bounds, and its outcome to the
 * schema's. A decided one carries the answer's text and, when it names one,
 * a choice the ask has; a replaced one names a different ask that took its
 * place. An ask listed twice is refused: the list is keyed by ask.
 */
function settlerOf(
  outcome: Record<string, unknown>,
): "chat" | "pill" | "voice" | "auto_pick" | "helper" {
  const settledBy = outcome.settledBy
  if (
    settledBy !== "chat" &&
    settledBy !== "pill" &&
    settledBy !== "voice" &&
    settledBy !== "auto_pick" &&
    settledBy !== "helper"
  )
    throw new Error("Invalid conversation decision settledBy")
  return settledBy
}

function decisionOutcome(ask: OwnerAsk, rawOutcome: unknown): OwnerDecisionOutcome {
  const outcome = record(rawOutcome)
  const atMs = time(outcome, "atMs")
  if (outcome.state === "decided") {
    if (outcome.by !== undefined || outcome.reason !== undefined)
      throw new Error("Invalid conversation decision")
    const settledBy = settlerOf(outcome)
    const said = text(outcome, "text", 1024)
    const choice = outcome.choice
    if (
      choice !== undefined &&
      (!Number.isSafeInteger(choice) ||
        (choice as number) < 0 ||
        (choice as number) >= ask.choices.length)
    )
      throw new Error("Invalid conversation decision choice")
    if (
      settledBy === "auto_pick" &&
      (choice !== ask.recommended || ask.autoPick !== "allowed")
    )
      throw new Error("Invalid conversation decision settledBy")
    return {
      state: "decided",
      text: said,
      ...(choice === undefined ? {} : { choice: choice as number }),
      settledBy,
      atMs,
    }
  }
  if (outcome.state === "returned") {
    if (
      outcome.text !== undefined ||
      outcome.choice !== undefined ||
      outcome.by !== undefined
    )
      throw new Error("Invalid conversation decision")
    const settledBy = settlerOf(outcome)
    const reason = text(outcome, "reason", shapeBytes("OwnerDecisionOutcome", "reason"))
    return { state: "returned", reason, settledBy, atMs }
  }
  if (outcome.state === "replaced") {
    if (
      outcome.reason !== undefined ||
      outcome.text !== undefined ||
      outcome.choice !== undefined ||
      outcome.settledBy !== undefined
    )
      throw new Error("Invalid conversation decision")
    const by = text(outcome, "by", 32, false)
    if (!validOwnerAskId(by) || by === ask.askId)
      throw new Error("Invalid conversation decision")
    return { state: "replaced", by, atMs }
  }
  if (outcome.state === "withdrawn") {
    if (
      outcome.reason !== undefined ||
      outcome.text !== undefined ||
      outcome.choice !== undefined ||
      outcome.by !== undefined ||
      outcome.settledBy !== undefined
    )
      throw new Error("Invalid conversation decision")
    return { state: "withdrawn", atMs }
  }
  throw new Error("Invalid conversation decision state")
}

export function conversationDecisions(value: unknown): ConversationDecisionsResult {
  const item = record(value)
  const seen = new Set<string>()
  const decisions = items(item, "decisions", 100).map((entry): OwnerDecision => {
    const ask = ownerAsk(entry.ask)
    if (seen.has(ask.askId)) throw new Error("Conversation decision listed twice")
    seen.add(ask.askId)
    const reopens = entry.canShowAnyway
    if (reopens !== undefined && reopens !== true)
      throw new Error("Invalid conversation canShowAnyway")
    if (entry.outcome === undefined) {
      if (reopens) throw new Error("Invalid conversation canShowAnyway")
      const paused = entry.autoPickPaused
      if (paused !== undefined && paused !== true)
        throw new Error("Invalid conversation autoPickPaused")
      if (entry.autoPickDueAtMs === undefined)
        return { ask, ...(paused ? { autoPickPaused: true as const } : {}) }
      if (paused || ask.autoPick !== "allowed")
        throw new Error("Invalid conversation autoPickDueAtMs")
      return { ask, autoPickDueAtMs: time(entry, "autoPickDueAtMs") }
    }
    if (entry.autoPickPaused !== undefined || entry.autoPickDueAtMs !== undefined)
      throw new Error("Invalid conversation decision")
    const outcome = decisionOutcome(ask, entry.outcome)
    if (reopens && (outcome.state !== "returned" || outcome.settledBy !== "helper"))
      throw new Error("Invalid conversation canShowAnyway")
    return { ask, outcome, ...(reopens ? { canShowAnyway: true as const } : {}) }
  })
  if (typeof item.complete !== "boolean")
    throw new Error("Invalid conversation decisions complete")
  return { decisions, complete: item.complete }
}

function count(item: Record<string, unknown>, key: string): number {
  const value = item[key]
  if (!Number.isSafeInteger(value) || (value as number) < 0)
    throw new Error(`Invalid decision ${key}`)
  return value as number
}

function decisionTotals(value: unknown): DecisionOverviewTotals {
  const item = record(value)
  return {
    decided: count(item, "decided"),
    byYou: count(item, "byYou"),
    byHelper: count(item, "byHelper"),
    against: count(item, "against"),
    sentBack: count(item, "sentBack"),
    guessed: count(item, "guessed"),
    predicted: count(item, "predicted"),
    rules: count(item, "rules"),
  }
}

function shapeMaxItems(shape: ProductShapeName, field: string): number {
  const bound = productShape(shape)?.properties?.[field]?.maxItems
  if (bound === undefined) throw new Error(`${shape}.${field} has no count bound`)
  return bound
}

function schemaText(
  item: Record<string, unknown>,
  key: string,
  shape: ProductShapeName,
): string {
  const properties = productShape(shape)?.properties
  const rule = properties && Object.hasOwn(properties, key) ? properties[key] : undefined
  if (rule === undefined) throw new Error(`${shape}.${key} has no schema rule`)
  const value = Object.hasOwn(item, key) ? item[key] : undefined
  if (typeof value !== "string" || mismatch(value, rule, `${shape}.${key}`) !== undefined)
    throw new Error(`Invalid conversation ${key}`)
  return value
}

function optionalSchemaText(
  item: Record<string, unknown>,
  key: string,
  shape: ProductShapeName,
): string | undefined {
  if (!Object.hasOwn(item, key) || item[key] === undefined) return undefined
  return schemaText(item, key, shape)
}

export function decisionExplain(value: unknown): DecisionExplainResult {
  const item = record(value)
  const askId = schemaText(item, "askId", "DecisionExplainResult")
  const reason = schemaText(item, "reason", "DecisionExplainResult")
  const explainedAtMs = time(item, "explainedAtMs")
  return { askId, reason, explainedAtMs }
}

export function decisionLog(value: unknown): DecisionLogResult {
  const item = record(value)
  const rows = items(item, "rows", shapeMaxItems("DecisionLogResult", "rows")).map(
    (entry): DecisionLogRow => {
      const ask = ownerAsk(entry.ask)
      const askId = schemaText(entry, "askId", "DecisionLogRow")
      if (askId !== ask.askId) throw new Error("Invalid decision log askId")
      const projectId = schemaText(entry, "projectId", "DecisionLogRow")
      const convId = optionalSchemaText(entry, "conversationId", "DecisionLogRow")
      const outcome =
        entry.outcome === undefined ? undefined : decisionOutcome(ask, entry.outcome)
      flag(entry, "againstRecommendation")
      const reason = optionalSchemaText(entry, "reason", "DecisionLogRow")
      const explainedAtMs =
        entry.explainedAtMs === undefined ? undefined : time(entry, "explainedAtMs")
      const helperReason = optionalSchemaText(entry, "helperReason", "DecisionLogRow")
      const changes = items(
        entry,
        "changes",
        shapeMaxItems("DecisionLogRow", "changes"),
      ).map((change): DecisionChangeNote => ({
        text: schemaText(change, "text", "DecisionChangeNote"),
        atMs: time(change, "atMs"),
      }))
      const askedAtMs = time(entry, "askedAtMs")
      const shownAtMs =
        entry.shownAtMs === undefined ? undefined : time(entry, "shownAtMs")
      const decidedAtMs =
        entry.decidedAtMs === undefined ? undefined : time(entry, "decidedAtMs")
      return {
        askId,
        projectId,
        ...(convId === undefined ? {} : { conversationId: convId }),
        ask,
        ...(outcome === undefined ? {} : { outcome }),
        againstRecommendation: entry.againstRecommendation as boolean,
        ...(reason === undefined ? {} : { reason }),
        ...(explainedAtMs === undefined ? {} : { explainedAtMs }),
        ...(helperReason === undefined ? {} : { helperReason }),
        changes,
        askedAtMs,
        ...(shownAtMs === undefined ? {} : { shownAtMs }),
        ...(decidedAtMs === undefined ? {} : { decidedAtMs }),
      }
    },
  )
  const cursor = optionalSchemaText(item, "cursor", "DecisionLogResult")
  return {
    rows,
    ...(cursor === undefined ? {} : { cursor }),
  }
}

export function decisionOverview(value: unknown): DecisionOverviewResult {
  const item = record(value)
  const projectId = optionalSchemaText(item, "projectId", "DecisionOverviewResult")
  const days = items(item, "days", shapeMaxItems("DecisionOverviewResult", "days")).map(
    (entry): DecisionDayBucket => ({
      dayMs: time(entry, "dayMs"),
      byYou: count(entry, "byYou"),
      byHelper: count(entry, "byHelper"),
    }),
  )
  const totals = decisionTotals(item.totals)
  const projects = items(
    item,
    "projects",
    shapeMaxItems("DecisionOverviewResult", "projects"),
  ).map((entry): DecisionProjectSummary => {
    flag(entry, "vision")
    return {
      projectId: schemaText(entry, "projectId", "DecisionProjectSummary"),
      name: schemaText(entry, "name", "DecisionProjectSummary"),
      totals: decisionTotals(entry.totals),
      vision: entry.vision as boolean,
    }
  })
  const recent = items(
    item,
    "recent",
    shapeMaxItems("DecisionOverviewResult", "recent"),
  ).map((entry): DecisionRecentRow => {
    const by = entry.by
    if (by !== "you" && by !== "helper" && by !== "sent-back")
      throw new Error("Invalid decision recent actor")
    flag(entry, "against")
    flag(entry, "canShowAnyway")
    const taught = optionalSchemaText(entry, "taught", "DecisionRecentRow")
    const convId = optionalSchemaText(entry, "conversationId", "DecisionRecentRow")
    if (convId !== undefined && !conversationIdPattern.test(convId)) {
      throw new Error("Invalid decision recent conversationId")
    }
    return {
      askId: schemaText(entry, "askId", "DecisionRecentRow"),
      question: schemaText(entry, "question", "DecisionRecentRow"),
      answer: schemaText(entry, "answer", "DecisionRecentRow"),
      by: by as DecisionRecentActor,
      against: entry.against as boolean,
      canShowAnyway: entry.canShowAnyway as boolean,
      ...(taught === undefined ? {} : { taught }),
      ...(convId === undefined ? {} : { conversationId: convId }),
    }
  })
  const seenProposals = new Set<string>()
  const proposals = items(
    item,
    "proposals",
    shapeMaxItems("DecisionOverviewResult", "proposals"),
  ).map((entry) => {
    const proposal = projectRuleProposal(entry)
    if (seenProposals.has(proposal.id)) {
      throw new Error("Repeated project rule proposal id")
    }
    seenProposals.add(proposal.id)
    return proposal
  })
  const guesses = items(
    item,
    "guesses",
    shapeMaxItems("DecisionOverviewResult", "guesses"),
  ).map((entry): DecisionAgentGuess => {
    const guessCount = count(entry, "count")
    if (guessCount < 1) throw new Error("Invalid decision guess count")
    return {
      text: schemaText(entry, "text", "DecisionAgentGuess"),
      count: guessCount,
    }
  })
  const nextQuestion = Object.hasOwn(item, "nextQuestion")
    ? decisionRuleQuestion(item.nextQuestion)
    : undefined
  const helper = decisionHelperSettingsState(item.helper)
  const seenNotes = new Set<string>()
  const notes = items(
    item,
    "notes",
    shapeMaxItems("DecisionOverviewResult", "notes"),
  ).map((entry) => {
    const note = decisionHelperNote(entry)
    if (seenNotes.has(note.id)) {
      throw new Error("Repeated decision helper note id")
    }
    seenNotes.add(note.id)
    return note
  })
  flag(item, "truncated")
  flag(item, "notesTruncated")
  return {
    ...(projectId === undefined ? {} : { projectId }),
    days,
    totals,
    projects,
    recent,
    proposals,
    guesses,
    ...(nextQuestion === undefined ? {} : { nextQuestion }),
    helper,
    notes,
    truncated: item.truncated as boolean,
    notesTruncated: item.notesTruncated as boolean,
  }
}

function projectRuleSource(value: unknown): ProjectRuleSource {
  const src = record(value)
  const kind = word(src, "kind", [
    "vision_doc",
    "decision_ask",
    "confirmed_assumption",
    "rule_question",
    "helper_note",
    "manual",
  ] as const)
  if (kind === undefined) throw new Error("Invalid project rule source kind")
  const askId = optionalSchemaText(src, "askId", "ProjectRuleSource")
  if (askId !== undefined && !validOwnerAskId(askId)) {
    throw new Error("Invalid project rule source askId")
  }
  let assumption: number | undefined
  if (Object.hasOwn(src, "assumption")) {
    const idx = count(src, "assumption")
    if (idx > 3) throw new Error("Invalid project rule source assumption")
    assumption = idx
  }
  const visionUrl = optionalSchemaText(src, "visionUrl", "ProjectRuleSource")
  const contentHash = optionalSchemaText(src, "contentHash", "ProjectRuleSource")
  return {
    kind,
    label: schemaText(src, "label", "ProjectRuleSource"),
    ...(askId === undefined ? {} : { askId }),
    ...(assumption === undefined ? {} : { assumption }),
    ...(visionUrl === undefined ? {} : { visionUrl }),
    ...(contentHash === undefined ? {} : { contentHash }),
  }
}

function projectRuleProposal(value: unknown): ProjectRuleProposal {
  const entry = record(value)
  const ruleId = optionalSchemaText(entry, "ruleId", "ProjectRuleProposal")
  flag(entry, "stale")
  return {
    id: schemaText(entry, "id", "ProjectRuleProposal"),
    projectId: schemaText(entry, "projectId", "ProjectRuleProposal"),
    text: schemaText(entry, "text", "ProjectRuleProposal"),
    proposer: schemaText(entry, "proposer", "ProjectRuleProposal"),
    source: projectRuleSource(entry.source),
    ...(ruleId === undefined ? {} : { ruleId }),
    baseRev: count(entry, "baseRev"),
    stale: entry.stale as boolean,
    createdAtMs: time(entry, "createdAtMs"),
  }
}

function decisionRuleQuestion(value: unknown): DecisionRuleQuestion {
  const entry = record(value)
  const conversationId = schemaText(entry, "conversationId", "DecisionRuleQuestion")
  if (!conversationIdPattern.test(conversationId)) {
    throw new Error("Invalid decision rule question conversationId")
  }
  const askId = schemaText(entry, "askId", "DecisionRuleQuestion")
  if (!validOwnerAskId(askId)) {
    throw new Error("Invalid decision rule question askId")
  }
  return {
    conversationId,
    askId,
    question: schemaText(entry, "question", "DecisionRuleQuestion"),
  }
}

function decisionHelperFlags(value: unknown): DecisionHelperFlags {
  const entry = record(value)
  flag(entry, "screen")
  flag(entry, "sendBack")
  const easyChoices = word(entry, "easyChoices", ["you", "wait", "helper"] as const)
  const easyAfterSeconds = count(entry, "easyAfterSeconds")
  if (easyChoices === undefined || easyAfterSeconds < 60 || easyAfterSeconds > 86_400)
    throw new Error("Invalid decision helper easy choices")
  flag(entry, "askWhy")
  flag(entry, "ruleQuestions")
  const agent = optionalSchemaText(entry, "agent", "DecisionHelperFlags")
  const model = optionalSchemaText(entry, "model", "DecisionHelperFlags")
  return {
    screen: entry.screen as boolean,
    sendBack: entry.sendBack as boolean,
    easyChoices,
    easyAfterSeconds,
    askWhy: entry.askWhy as boolean,
    ruleQuestions: entry.ruleQuestions as boolean,
    ...(agent === undefined ? {} : { agent }),
    ...(model === undefined ? {} : { model }),
  }
}

function decisionHelperNote(value: unknown): DecisionHelperNote {
  const entry = record(value)
  const projectId = optionalSchemaText(entry, "projectId", "DecisionHelperNote")
  const ruleId = optionalSchemaText(entry, "ruleId", "DecisionHelperNote")
  let ruleRev: number | undefined
  if (Object.hasOwn(entry, "ruleRev")) {
    const parsed = count(entry, "ruleRev")
    if (parsed < 1) throw new Error("Invalid decision helper note ruleRev")
    ruleRev = parsed
  }
  return {
    id: schemaText(entry, "id", "DecisionHelperNote"),
    text: schemaText(entry, "text", "DecisionHelperNote"),
    source: schemaText(entry, "source", "DecisionHelperNote"),
    ...(projectId === undefined ? {} : { projectId }),
    ...(ruleId === undefined ? {} : { ruleId }),
    ...(ruleRev === undefined ? {} : { ruleRev }),
  }
}

export function decisionHelperSettingsState(value: unknown): DecisionHelperSettingsState {
  const entry = record(value)
  const rev = count(entry, "rev")
  if (rev < 1) throw new Error("Invalid decision helper rev")
  const own = Object.hasOwn(entry, "own") ? decisionHelperFlags(entry.own) : undefined
  return {
    defaults: decisionHelperFlags(entry.defaults),
    ...(own === undefined ? {} : { own }),
    rev,
  }
}

function projectRuleHistoryEntry(value: unknown): ProjectRuleHistoryEntry {
  const entry = record(value)
  const rev = count(entry, "rev")
  if (rev < 1) throw new Error("Invalid project rule history rev")
  const action = word(entry, "action", ["confirm", "edit", "retire", "decline"] as const)
  if (action === undefined) throw new Error("Invalid project rule history action")
  return {
    rev,
    action,
    actor: schemaText(entry, "actor", "ProjectRuleHistoryEntry"),
    atMs: time(entry, "atMs"),
    text: schemaText(entry, "text", "ProjectRuleHistoryEntry"),
  }
}

function projectRuleRecord(value: unknown): ProjectRuleRecord {
  const entry = record(value)
  const state = word(entry, "state", ["confirmed", "retired", "declined"] as const)
  if (state === undefined) throw new Error("Invalid project rule state")
  const rev = count(entry, "rev")
  if (rev < 1) throw new Error("Invalid project rule rev")
  const history = Object.hasOwn(entry, "history")
    ? items(entry, "history", shapeMaxItems("ProjectRuleRecord", "history")).map(
        projectRuleHistoryEntry,
      )
    : undefined
  return {
    id: schemaText(entry, "id", "ProjectRuleRecord"),
    projectId: schemaText(entry, "projectId", "ProjectRuleRecord"),
    text: schemaText(entry, "text", "ProjectRuleRecord"),
    state,
    rev,
    source: projectRuleSource(entry.source),
    updatedAtMs: time(entry, "updatedAtMs"),
    ...(history === undefined ? {} : { history }),
  }
}

export function projectRules(value: unknown): ProjectRulesResult {
  const item = record(value)
  const projectId = schemaText(item, "projectId", "ProjectRulesResult")
  const seenRules = new Set<string>()
  const rules = items(item, "rules", shapeMaxItems("ProjectRulesResult", "rules")).map(
    (entry) => {
      const rule = projectRuleRecord(entry)
      if (seenRules.has(rule.id)) throw new Error("Repeated project rule id")
      seenRules.add(rule.id)
      return rule
    },
  )
  const seenProposals = new Set<string>()
  const proposals = items(
    item,
    "proposals",
    shapeMaxItems("ProjectRulesResult", "proposals"),
  ).map((entry) => {
    const proposal = projectRuleProposal(entry)
    if (seenProposals.has(proposal.id))
      throw new Error("Repeated project rule proposal id")
    seenProposals.add(proposal.id)
    return proposal
  })
  flag(item, "truncated")
  return { projectId, rules, proposals, truncated: item.truncated as boolean }
}

export function ruleChange(value: unknown): RuleChangeResult {
  const item = record(value)
  const projectId = schemaText(item, "projectId", "RuleChangeResult")
  const rule = Object.hasOwn(item, "rule") ? projectRuleRecord(item.rule) : undefined
  const proposal = Object.hasOwn(item, "proposal")
    ? projectRuleProposal(item.proposal)
    : undefined
  const askId = optionalSchemaText(item, "askId", "RuleChangeResult")
  if (askId !== undefined && !validOwnerAskId(askId)) {
    throw new Error("Invalid rule change askId")
  }
  flag(item, "truncated")
  return {
    projectId,
    ...(rule === undefined ? {} : { rule }),
    ...(proposal === undefined ? {} : { proposal }),
    ...(askId === undefined ? {} : { askId }),
    truncated: item.truncated as boolean,
  }
}

export function decisionSetHelper(value: unknown): DecisionSetHelperResult {
  const item = record(value)
  return {
    helper: decisionHelperSettingsState(item.helper),
  }
}

export function decisionHelperQueue(value: unknown): DecisionHelperQueueResult {
  const item = record(value)
  const screening = count(item, "screening")
  const returned = items(
    item,
    "returned",
    shapeMaxItems("DecisionHelperQueueResult", "returned"),
  ).map((entry): DecisionHelperReturn => {
    const convId = schemaText(entry, "conversationId", "DecisionHelperReturn")
    if (!conversationIdPattern.test(convId)) {
      throw new Error("Invalid decision helper return conversationId")
    }
    const askId = schemaText(entry, "askId", "DecisionHelperReturn")
    if (!validOwnerAskId(askId)) {
      throw new Error("Invalid decision helper return askId")
    }
    return {
      conversationId: convId,
      askId,
      question: schemaText(entry, "question", "DecisionHelperReturn"),
      why: schemaText(entry, "why", "DecisionHelperReturn"),
      atMs: time(entry, "atMs"),
    }
  })
  const answered = items(
    item,
    "answered",
    shapeMaxItems("DecisionHelperQueueResult", "answered"),
  ).map((entry): DecisionHelperAnswered => {
    const convId = schemaText(entry, "conversationId", "DecisionHelperAnswered")
    if (!conversationIdPattern.test(convId)) {
      throw new Error("Invalid decision helper answered conversationId")
    }
    const askId = schemaText(entry, "askId", "DecisionHelperAnswered")
    if (!validOwnerAskId(askId)) {
      throw new Error("Invalid decision helper answered askId")
    }
    return {
      conversationId: convId,
      askId,
      question: schemaText(entry, "question", "DecisionHelperAnswered"),
      choice: schemaText(entry, "choice", "DecisionHelperAnswered"),
      reason: schemaText(entry, "reason", "DecisionHelperAnswered"),
      atMs: time(entry, "atMs"),
    }
  })
  flag(item, "truncated")
  return {
    screening,
    returned,
    answered,
    truncated: item.truncated as boolean,
  }
}

export function decisionShowAnyway(value: unknown): DecisionShowAnywayResult {
  const item = record(value)
  return {
    ask: ownerAsk(item.ask),
  }
}

export function decisionForgetNote(value: unknown): DecisionForgetNoteResult {
  const item = record(value)
  flag(item, "deleted")
  return {
    deleted: item.deleted as boolean,
  }
}

export function ruleChanged(value: unknown): RuleChanged {
  const item = record(checkedEvent(ProductEvent.RuleChanged, value))
  const projectId = schemaText(item, "projectId", "RuleChanged")
  const ruleId = optionalSchemaText(item, "ruleId", "RuleChanged")
  const rev = count(item, "rev")
  return {
    projectId,
    ...(ruleId === undefined ? {} : { ruleId }),
    rev,
  }
}

/**
 * The caller's conversations as the gateway listed them. Each row is checked
 * against the schema's bounds, and a conversation listed twice is refused: the
 * list is keyed by identity, and a second row for one conversation would be
 * two answers to what it is called. Every row must also be what was asked for
 * — archived or not — since a row on the wrong side of the filter is a list
 * that contradicts its own request.
 */
export function conversationList(
  value: unknown,
  archived: boolean,
): ConversationListResult {
  const item = record(value)
  flag(item, "complete")
  const serverNowMs = time(item, "serverNowMs")
  const seen = new Set<string>()
  const conversations = items(item, "conversations", bounds.maxListedConversations).map(
    (row) =>
      summaryRow(
        row,
        archived,
        seen,
        "Conversation list row contradicts the archived filter",
      ),
  )
  if (!Object.hasOwn(item, "sharedConversationIds"))
    return { conversations, complete: item.complete as boolean, serverNowMs }
  const shared = item.sharedConversationIds
  if (!Array.isArray(shared) || shared.length > bounds.maxCataloguePageEntries)
    throw new Error("Invalid conversation sharedConversationIds")
  const sharedSeen = new Set<string>()
  const sharedConversationIds = shared.map((id) => {
    if (typeof id !== "string" || !conversationIdPattern.test(id) || sharedSeen.has(id))
      throw new Error("Invalid conversation sharedConversationIds")
    sharedSeen.add(id)
    return id
  })
  return {
    conversations,
    complete: item.complete as boolean,
    sharedConversationIds,
    serverNowMs,
  }
}

export type ConversationListChange = {
  replace: boolean
  conversations: ConversationSummary[]
  removed: string[]
  complete: boolean
  serverNowMs: number
}

export function conversationListChange(
  value: unknown,
  archived: boolean,
): ConversationListChange {
  const item = record(value)
  flag(item, "replace")
  flag(item, "complete")
  const serverNowMs = time(item, "serverNowMs")
  const seen = new Set<string>()
  const conversations = items(item, "conversations", bounds.maxListedConversations).map(
    (row) =>
      summaryRow(
        row,
        archived,
        seen,
        "Conversation list row contradicts the archived filter",
      ),
  )
  const removedIds = item.removed
  if (!Array.isArray(removedIds) || removedIds.length > LIST_REMOVALS)
    throw new Error("Invalid conversation removed")
  const removed = removedIds.map((id) => {
    if (typeof id !== "string" || !conversationIdPattern.test(id) || seen.has(id))
      throw new Error("Invalid conversation removed")
    seen.add(id)
    return id
  })
  return {
    replace: item.replace as boolean,
    conversations,
    removed,
    complete: item.complete as boolean,
    serverNowMs,
  }
}
const LIST_REMOVALS = 1500

/**
 * One page of `conversation.observe`. The row checks are the list's. A page
 * longer than the catalogue bound is refused. `complete: false` is kept,
 * including when the page has no cursor: that page is not every stored summary.
 */
export function conversationObserve(
  value: unknown,
  archived: boolean,
): ConversationObserveResult {
  const item = record(value)
  flag(item, "complete")
  const seen = new Set<string>()
  const conversations = items(item, "conversations", bounds.maxCataloguePageEntries).map(
    (row) =>
      summaryRow(
        row,
        archived,
        seen,
        "Conversation observe row contradicts the archived filter",
      ),
  )
  if (!Object.hasOwn(item, "cursor"))
    return { conversations, complete: item.complete as boolean }
  const cursor = record(item.cursor)
  const incarnation = text(cursor, "incarnation", bounds.maxSyncIdBytes, false)
  if (!decimal(cursor.boundary) || !decimal(cursor.creation))
    throw new Error("Invalid conversation observe cursor")
  const id = identity(cursor, "id")
  if (!conversationIdPattern.test(id))
    throw new Error("Invalid conversation observe cursor")
  return {
    conversations,
    complete: item.complete as boolean,
    cursor: {
      incarnation,
      boundary: cursor.boundary,
      creation: cursor.creation,
      id,
      ...(Object.hasOwn(cursor, "owner") ? { owner: observedOwner(cursor.owner) } : {}),
    },
  }
}

/** The owner whose catalogue an observe cursor is in: a person or a group. */
function observedOwner(value: unknown): { kind: "person" | "group"; id: string } {
  const owner = record(value)
  const kind = owner.kind
  if (kind !== "person" && kind !== "group")
    throw new Error("Invalid conversation observe cursor")
  return { kind, id: text(owner, "id", bounds.maxPrincipalIdBytes, false) }
}

/**
 * A Drive grant's tool policy bounds, as the product schema publishes them:
 * each of allow and deny holds at most `patterns` patterns of at most
 * `patternBytes` UTF-8 bytes. The gateway refuses
 * past them (`invalid_request`); a surface budgets its choices against these
 * rather than numbers of its own.
 */
export const toolPolicyBounds = {
  patterns: bounds.maxToolPolicyPatterns,
  patternBytes: bounds.maxToolPatternBytes,
} as const

/**
 * How long a view's list entries may be, as the product schema publishes
 * them: a review entry's tool name holds at most `toolNameBytes` UTF-8 bytes,
 * and a question entry's message at most `messageBytes`. The gateway clips
 * each to fit; a view past them is refused.
 */
export const viewEntryBounds = {
  toolNameBytes: bounds.maxReviewEntryToolNameBytes,
  messageBytes: bounds.maxQuestionEntryMessageBytes,
} as const

/**
 * How `conversation.shares` is read: one answer holds at most `pageSize`
 * grants, and a conversation holds at most `grants`. A later page echoes the
 * cursor the previous page returned.
 */
export const sharePage = {
  pageSize: bounds.maxSharePage,
  grants: bounds.maxShareGrants,
} as const

/** One list of a tool policy's names: at most `max`, each 1 to `bytes` UTF-8 bytes, each once. */
function policyNames(
  item: Record<string, unknown>,
  key: string,
  max: number,
  bytes: number,
) {
  const value = item[key]
  if (!Array.isArray(value) || value.length > max)
    throw new Error(`Invalid conversation share ${key}`)
  for (const name of value) {
    if (typeof name !== "string" || !name || utf8.encode(name).byteLength > bytes)
      throw new Error(`Invalid conversation share ${key}`)
  }
  return value as string[]
}

/** A Drive grant's tool policy as `conversation.shares` lists it, within the published bounds. */
function toolPolicy(value: unknown) {
  const policy = record(value)
  if (policy.preset !== undefined) {
    if (policy.allow !== undefined || policy.deny !== undefined)
      throw new Error("Invalid conversation share policy")
    oneOf(text(policy, "preset", 32), Object.values(ConversationToolPreset))
  } else {
    const patterns =
      policyNames(
        policy,
        "allow",
        toolPolicyBounds.patterns,
        toolPolicyBounds.patternBytes,
      ).length +
      policyNames(
        policy,
        "deny",
        toolPolicyBounds.patterns,
        toolPolicyBounds.patternBytes,
      ).length
    if (patterns === 0) throw new Error("Invalid conversation share policy")
  }
}

/** The three cumulative capability sets, in any order, each name once. */
function capabilitySet(item: Record<string, unknown>): ConversationCapability[] {
  const value = item.capabilities
  if (!Array.isArray(value)) throw new Error("Invalid conversation capabilities")
  const names = value.map((name) => {
    if (typeof name !== "string") throw new Error("Invalid conversation capabilities")
    oneOf(name, Object.values(ConversationCapability))
    return name
  })
  if (new Set(names).size !== names.length)
    throw new Error("Invalid conversation capabilities")
  const held = new Set(names)
  const legal =
    (held.size === 1 && held.has(ConversationCapability.Read)) ||
    (held.size === 2 &&
      held.has(ConversationCapability.Read) &&
      held.has(ConversationCapability.Comment)) ||
    (held.size === 3 &&
      held.has(ConversationCapability.Read) &&
      held.has(ConversationCapability.Comment) &&
      held.has(ConversationCapability.Drive))
  if (!legal) throw new Error("Invalid conversation capabilities")
  return names as ConversationCapability[]
}

/**
 * Validate one page of `conversation.shares`: each grant once, a policy
 * exactly when the capability set includes drive, the catalogue revision the
 * page was read at, and a cursor only when it names this page's last grant.
 * A page holds at most the published page size.
 */
export function conversationShares(value: unknown): ConversationSharesResult {
  const result = record(value)
  // Read with the grants. A later page belongs to the same read only when it
  // names the same revision.
  time(result, "changeRevision")
  const seen = new Set<string>()
  let last: { credentialId: string; grantedAtMs: number } | undefined
  for (const item of items(result, "items", sharePage.pageSize)) {
    const credential = identity(item, "credentialId")
    if (seen.has(credential)) throw new Error("Repeated conversation share")
    seen.add(credential)
    const granted = capabilitySet(item)
    if (granted.includes(ConversationCapability.Drive) !== (item.policy !== undefined))
      throw new Error("Invalid conversation share policy")
    if (item.policy !== undefined) toolPolicy(item.policy)
    // A listed grant holds a revision the journal gave, never 0 (no grant held).
    if (time(item, "policyRevision") < minPolicyRevision)
      throw new Error("Invalid conversation share policy revision")
    last = { credentialId: credential, grantedAtMs: time(item, "grantedAtMs") }
  }
  if (Object.hasOwn(result, "cursor")) {
    if (last === undefined) throw new Error("Invalid conversation shares cursor")
    const cursor = record(result.cursor)
    if (
      identity(cursor, "credentialId") !== last.credentialId ||
      time(cursor, "grantedAtMs") !== last.grantedAtMs
    )
      throw new Error("Invalid conversation shares cursor")
  }
  return result as unknown as ConversationSharesResult
}

/**
 * A page of earlier turns (`conversation.readEarlier`): its turns and tool
 * calls checked as a view's, the fork it may end on, and whether more came
 * before. A steering message's target may be earlier still.
 */
export function conversationEarlier(
  value: unknown,
  expected: string,
): ConversationEarlier {
  const item = record(value)
  if (identity(item, "conversationId") !== expected)
    throw new Error("Conversation response belongs to another conversation")
  flag(item, "more")
  flag(item, "truncated")
  const { toolPartIds } = transcriptTurns(item, false)
  transcriptTools(item, toolPartIds, !item.truncated)
  const handoffIds = new Set<string>()
  for (const handoff of items(item, "handoffs", 256)) {
    const id = conversationHandoff(handoff)
    if (handoffIds.has(id)) throw new Error("Repeated conversation handoff id")
    handoffIds.add(id)
  }
  return item as unknown as ConversationEarlier
}
