import type {
  ApprovalMode,
  ApprovalModeChoice,
  AgentSource,
  ConversationCapabilities,
  ConversationLease,
  ConversationRuntime,
  ConversationTranscriptState,
  ImageReference,
  LinkedFile,
  UploadedFileReference,
  Note,
  PublishedFile,
  UsageLimitNotice,
} from "../model"
import type { AgentPart, PendingModelChange, TurnUsageSummary } from "../model/types"
import type { AgentPlan } from "../model/agent-plan"
import type { AgentView } from "../model/agent-view"
import type { MessageAnswered } from "../model/message-answer"
import type { OwnerAskView } from "../model/owner-ask"
import type { PermissionAsk } from "../model/permission-ask"
export type ConversationView = {
  agent: string
  model: string
  runtime?: ConversationRuntime
  usage?: TurnUsageSummary
  lease?: ConversationLease
  artifacts: PublishedFile[]
  notes: Note[]
  unreadable: { id: string; afterTurnId?: string }[]
  unreadableTruncated: boolean
  approvalMode: ApprovalMode
  approvalModes: ApprovalModeChoice[]
  approvalModeChange?: {
    requestId: string
    requestedMode: ApprovalMode
    status: string
  }
  modelChange?: PendingModelChange
  title: string | null
  usageLimitAutoContinue?: boolean
  sessionId: string
  revision: string
  queueComplete: boolean
  transcriptState: ConversationTranscriptState
  truncated: boolean
  messages: {
    turnId: string
    steeringTarget?: string
    steeringOffset?: number
    parts: AgentPart[]
    views?: AgentView[]
    plan?: AgentPlan
    userText: string
    agent?: AgentSource
    plugin?: string
    answered?: MessageAnswered
    mcpApp?: { server: string }
    notSent?: boolean
    attachments: ImageReference[]
    files: LinkedFile[]
    uploads?: UploadedFileReference[]
    authenticationRequired?: boolean
    requiredWorkFailed?: boolean
    usageLimit?: UsageLimitNotice
    submittedAtMs?: number
    startedAtMs?: number
    endedAtMs?: number
    permissionDenials?: number
    usage?: TurnUsageSummary
    error?: string
    status: string
  }[]
  pending: {
    turnId: string
    text: string
    agent?: AgentSource
    plugin?: string
    attachments: ImageReference[]
    files: LinkedFile[]
    uploads?: UploadedFileReference[]
    mode: "queued" | "steering"
  }[]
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
    mcp?: {
      server: string
      tool: string
      argumentsJson?: string
      resourceUri?: string
    }
    structuredContent?: string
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
  interactionViewError?: string
}

export type SubmissionReceipt = {
  readonly sessionId: string
  readonly turnId: string
  readonly disposition: string
}

export type ConversationListing = {
  conversations: ConversationSummary[]
  complete: boolean
}

export type ConversationSummary = {
  sessionId: string
  title: string | null
  preview: string | null
  updatedAtMs: number
  running: boolean
  archived: boolean
  ask?: OwnerAskView
}
