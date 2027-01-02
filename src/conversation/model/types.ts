import type { AgentPlan } from "./agent-plan"
import type { AgentView, ViewPress } from "./agent-view"
import type { PermissionAsk } from "./permission-ask"
import type { ImageReference } from "./attachments"
import type { AgentSource } from "./authorship"
import type { MessageContent } from "./content"
import type { PublishedFile } from "./held-files"
import type { Note } from "./notes"
import type { AnsweredAsk } from "./answered-ask"
import type { AskedDecision, MessageAnswered } from "./message-answer"
import type { SkippedAsk } from "./skipped-ask"
import type { ModelSelection } from "../../chat-core"
import type { ModelAsked, TurnModel } from "./model-pick"
import type { UsageLimitNotice } from "./usage-limit"

export type ConversationTranscriptState =
  "not_loaded" | "partial" | "complete_empty" | "complete" | "stale" | "unknown"

export type AgentFeatures = {
  permissionDenial: "unknown" | "unsupported" | "supported_for_offered_permission_reviews"
  nativeHookSuppression: "unknown" | "unsupported" | "supported_for_user_configured_hooks"
  nativeHooks: "off" | "on"
  compactionReporting:
    "unsupported_not_implemented" | "supported_with_invocation_correlation"
  modelSwitchReporting: "unsupported_not_implemented" | "supported_after_validated_switch"
  permissionDeferral:
    "unsupported_not_implemented" | "unsupported" | "supported_with_nonterminal_outcome"
  elicitationForwarding:
    "unknown" | "unsupported" | "supported_with_correlated_round_trip"
  preToolPolicy:
    "unknown" | "unsupported_not_implemented" | "supported_at_permission_gate"
  policyEndTurn: "unknown" | "unsupported" | "supported_for_current_invocation"
  policyCloseSession: "unknown" | "unsupported" | "supported_for_session"
  incomingElicitation: "unknown" | "unsupported" | "supported_with_correlated_round_trip"
}

export type ConversationRuntime = {
  model: string
  provider: string
  workspace: string
  agent: string
  modelName: string
  contextWindowTokens: number
  reasoning: boolean
}

export type ConversationLease = {
  state: "live" | "ending" | "ended" | "interrupted" | "refused" | "unreadable"
  revision?: number
  environment?: "here" | "ssh" | "peer" | "boat" | "org_sandbox"
  host?: string
  sandbox?: "harness_default" | "none"
  cause?: "stopped" | "closed" | "revoked" | "expired" | "lost" | "idle"
  cleanup?: "confirmed" | "forced" | "not_held"
  refusal?:
    | "sandbox_unavailable"
    | "environment_unreachable"
    | "environment_version_mismatch"
    | "environment_busy"
    | "environment_platform_unsupported"
    | "environment_install_failed"
    | "agent_unavailable"
  droppedEvents: number
  commands?: number
}

export type ApprovalMode = "ask" | "auto" | "full"
export interface PendingModelChange {
  readonly requestId: string
  readonly requestedModel: string
  readonly status: "changing" | "recovery_required"
}
export interface HeldAccess {
  readonly mode: ApprovalMode
  readonly from: ApprovalMode
}
export type ApprovalModeChoice = {
  id: ApprovalMode
  name: string
  description: string
}
export type ConversationSelection = {
  agent: string
  model: string
  approvalMode: ApprovalMode
}

export function conversationSelectionOpen(conversation: {
  serverConversationId?: string
  turns: readonly unknown[]
}): boolean {
  return !conversation.serverConversationId && conversation.turns.length === 0
}

export type ConversationCapabilities = {
  queue: boolean
  steer: boolean
  resume: boolean
  permissions: boolean
  imageInput: boolean
  agentFeatures: AgentFeatures
}

export type CommandFailure =
  | "image-input-unsupported"
  | "attachment-not-found"
  | "attachment-unavailable"
  | "attachment-cleanup-unavailable"
  | "conversation-not-found"
  | "conversation-capacity"
  | "app-limit-reached"
  | "agent-not-configured"
  | "agent-unsupported"
  | "agent-unavailable"
  | "context-not-restored"
  | "model-unavailable"
  | "model-not-offered"
  | "selection-changed"
  | "question-changed"
  | "view-changed"
  | "approval-mode-unavailable"
  | "approval-mode-not-applied"
  | "approval-mode-uncertain"
  | "approval-request-conflict"
  | "turn-running"
  | "conversations-not-configured"
  | "channel-not-found"
  | "agent-startup-deadline"
  | "agent-exited"
  | "agent-sign-in-required"
  | "sandbox-unavailable"
  | "environment-not-configured"
  | "environment-unavailable"
  | "conversation-state-unreadable"
  | "source-gone"
  | "source-changed"
  | "invalid-request"
  | "not-connected"
  | "conversation-deleted"
  | "conversation-erasure-incomplete"
  | "deletion-unrecorded"
  | "share-comment-only"

export type ReadFailure =
  | "configuration-changed"
  | "state-unreadable"
  | "deleted"
  | "source-gone"
  | "source-changed"
  | "unavailable"

export type Receipt =
  "waiting" | "sending" | "accepted" | "queued" | "unknown" | "failed" | "delivered"

export interface SubmissionDiagnostic {
  readonly message: string
  readonly code?: string
  readonly agent?: string
}

export type UserTurn = {
  id: string
  from: "user"
  agent?: AgentSource
  plugin?: string
  content: MessageContent
  receipt: Receipt
  turnId?: string
  steeringTarget?: string
  steeringOffset?: number
  actionId?: string
  answersAsk?: string
  press?: ViewPress
  model?: TurnModel
  sentWhileAsked?: AskedDecision
  answered?: MessageAnswered
  observedInput?: string | null
  mode?: "queued" | "steering"
  notSent?: { readonly words?: string }
  error?: string
  diagnostic?: SubmissionDiagnostic
  failure?: CommandFailure
  restored?: boolean
}

export type AgentPart = {
  messageId?: string
  offset: number
  kind: "text" | "thought" | "tool" | "local_notice"
  text: string
  toolId: string
  noticeId: string
  noticeKind?: "review" | "hook" | "deadline" | "question"
  skipped?: SkippedAsk
  answered?: AnsweredAsk
}

export type TurnUsageSummary = {
  readonly inputTokens?: number
  readonly outputTokens?: number
  readonly reasoningTokens?: number
  readonly cacheReadTokens?: number
  readonly contextUsedTokens?: number
  readonly contextSizeTokens?: number
  readonly costAmount?: string
  readonly costCurrency?: string
}

export type AssistantTurn = {
  authenticationRequired?: boolean
  requiredWorkFailed?: boolean
  usageLimit?: UsageLimitNotice
  submittedAtMs?: number
  startedAtMs?: number
  endedAtMs?: number
  permissionDenials?: number
  usage?: TurnUsageSummary
  parts: AgentPart[]
  views?: AgentView[]
  plan?: AgentPlan
  turnId?: string
  id: string
  from: "assistant"
  text: string
  status?: string
  thought?: string
}

export type Turn = UserTurn | AssistantTurn

type ConversationState = {
  id: string
  selection?: ConversationSelection
  title: string
  titleEdited?: boolean
  turns: Turn[]
  draft: MessageContent
  draftReset?: number
  draftTurn?: string
  sendsWhenReady?: true
  serverConversationId?: string
  serverReady?: boolean
  error?: string
  failure?: CommandFailure
  errorTurn?: string
  readError?: ReadFailure
  revision?: string
  readRequest?: string
  cancellationStatus?: "cancelling" | "cancelled"
  controlPending?: boolean
  accessHeld?: HeldAccess
  stagedModel?: ModelSelection
  modelAsked?: ModelAsked
  modelBusyAt?: string
  remote?: {
    latestInputId?: string
    agent: string
    model: string
    runtime?: ConversationRuntime
    lease?: ConversationLease
    artifacts: PublishedFile[]
    notes: Note[]
    unreadable?: { id: string; afterTurnId?: string }[]
    unreadableTruncated?: boolean
    approvalMode: ApprovalMode
    usageLimitAutoContinue?: boolean
    approvalModes: ApprovalModeChoice[]
    approvalModeChange?: {
      requestId: string
      requestedMode: ApprovalMode
      status: string
    }
    modelChange?: PendingModelChange
    running: boolean
    reviewsWaiting: { reviewId: string; toolName: string; failed: boolean }[]
    permissions: PermissionAsk[]
    questionsWaiting: { questionSetId: string; message: string; failed: boolean }[]
    questions: {
      questionSetId: string
      turnId: string
      questionId: string
      message: string
      questions: {
        key: string
        prompt: string
        header?: string | null
        multiSelect: boolean
        freeText: boolean
        required: boolean
        options: { value: string; label: string; description?: string | null }[]
      }[]
    }[]
    tools: {
      turnId: string
      toolId: string
      title: string
      kind: string
      status: string
      input: string
      details: string
    }[]
    pending: {
      turnId: string
      text: string
      agent?: AgentSource
      plugin?: string
      attachments: ImageReference[]
      mode: "queued" | "steering"
    }[]
    capabilities: ConversationCapabilities
    lifecycle: {
      phase: "absent" | "starting" | "attached" | "failed"
      failure?: {
        code:
          | "audit"
          | "provider"
          | "storage"
          | "cleanup"
          | "agent_unavailable"
          | "context_not_restored"
          | "agent_exited"
        message: string
        exit?: { code?: number; signal?: number }
      }
      evidenceFailure?: {
        code: "audit"
        message: string
      }
    }
    queueComplete: boolean
    transcriptState: ConversationTranscriptState
    truncated: boolean
    interactionViewError?: string
  }
}
export type IdleConversation = ConversationState & { phase: "idle" }
export type BusyConversation = ConversationState & {
  phase: "starting" | "thinking" | "streaming"
  pending: string
}

export type Conversation = IdleConversation | BusyConversation

export type Phase = Conversation["phase"]

export function conversation(id: string): IdleConversation {
  return { id, title: "New chat", turns: [], phase: "idle", draft: [] }
}

export function conversationHistoryEmpty(
  item: Pick<Conversation, "remote" | "turns">,
): boolean {
  return (
    item.remote?.transcriptState === "complete_empty" &&
    !item.remote.truncated &&
    item.turns.length === 0
  )
}
