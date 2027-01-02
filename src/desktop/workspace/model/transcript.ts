import type {
  AgentView,
  AnsweredAsk,
  AskedDecision,
  MessageAnswered,
  ViewPress,
  PublishAsk,
  BrowserAnswered,
  BrowserAsk,
  BrowserTool,
  HistoryExtent,
  AgentSource,
  Note,
  ImageReferencePart,
  LinkedFileReferencePart,
  UploadedFileReferencePart,
  UsageLimitNotice,
} from "../../../conversation"
import type { Companion } from "./companion"
import type { ArtifactAsk } from "./artifacts"
import type { RetryCaption } from "./retry"
import type { AgentPlan } from "../../../conversation"
import type { ModelAttempt, ModelIntent, ModelSelection } from "../../../chat-core"
import type { ModelControl } from "./model-choice"
import type { ModelRef } from "./workspace-index"
import type { FailureDiagnostic } from "./failure"
import type { SessionAccess } from "./access"
import type { DraftImage } from "./draft-images"
import type { MachineSetup } from "./machine-setup"
import { appWidget } from "../../widgets/app/model/app-ref"
import type { WorkspaceFailureReason } from "./failure"
import type { WidgetRef } from "../../widgets/model/widget-ref"

export interface ThreadAskTurn {
  readonly executions: readonly string[]
  readonly working: boolean
}

export type StepKind = "read" | "edit" | "run" | "search"
export type StepStatus = "pending" | "running" | "completed" | "failed" | "stopped"
export type StepDiff = {
  readonly filename: string
  readonly from: string
  readonly to: string
  readonly cut?: boolean
}

export interface StepPart {
  readonly kind: "step"
  readonly step: StepKind
  readonly label: string
  readonly detail?: string
  readonly added?: number
  readonly removed?: number
  readonly id?: string
  readonly status?: StepStatus
  readonly backgroundTaskId?: string
  readonly startedAtMs?: number
  readonly endedAtMs?: number
  readonly input?: string
  readonly output?: string
  readonly diff?: StepDiff
  readonly steps?: readonly StepPart[]
  readonly stepsCut?: boolean
  readonly browser?: {
    readonly tool: BrowserTool
    readonly answered: BrowserAnswered
    readonly site?: string
  }
}

export type Part =
  | { readonly kind: "text"; readonly text: string; readonly messageId?: string }
  | {
      readonly kind: "attachments"
      readonly content: readonly (
        ImageReferencePart | LinkedFileReferencePart | UploadedFileReferencePart
      )[]
    }
  | StepPart
  | { readonly kind: "code"; readonly code: string }
  | { readonly kind: "list"; readonly items: readonly string[] }
  | { readonly kind: "answered"; readonly ask: AnsweredAsk }
  | { readonly kind: "widget"; readonly widget: WidgetRef }
  | {
      readonly kind: "file"
      readonly artifactId: string
      readonly version: number
      readonly name: string
      readonly title?: string
      readonly digest: string
      readonly mediaType: string
      readonly size: number
    }

export type FilePart = Extract<Part, { kind: "file" }>
export type FileGroup = { readonly kind: "files"; readonly files: FilePart[] }
export type MessageGroup = Exclude<Part, FilePart> | StepPart[] | FileGroup

export type Delivery =
  | { readonly state: "sending"; readonly model?: ModelRef }
  | {
      readonly state: "waiting"
      readonly model: ModelRef
      readonly initiator: "person" | "agent"
      readonly afterRevision?: number
    }
  | {
      readonly state: "failed"
      readonly reason: WorkspaceFailureReason
      readonly diagnostic?: FailureDiagnostic
      readonly model?: ModelRef
      readonly selectionApplied?: true
      readonly answerUnconfirmed?: true
    }

export const refusedOpening = (delivery: Delivery | undefined): boolean =>
  delivery?.state === "failed" && delivery.diagnostic?.code === "context_not_restored"

export type TurnTerminalStatus = "failed" | "cancelled" | "unresolved"

export interface TurnTerminal {
  readonly status: TurnTerminalStatus
  readonly error?: string
  readonly onMessage?: true
  readonly costLimit?: TurnCostLimit
}

export interface TurnCostLimit {
  readonly scope: "organization" | "team" | "person"
  readonly period: "day" | "month"
}

export function terminalLabel(status: TurnTerminalStatus): string {
  switch (status) {
    case "failed":
      return "Failed"
    case "cancelled":
      return "Cancelled"
    case "unresolved":
      return "Unresolved"
  }
}

export interface TranscriptAsked {
  readonly key: string
  readonly prompt: string
  readonly header?: string
  readonly multiSelect: boolean
  readonly freeText: boolean
  readonly required: boolean
  readonly options: readonly {
    readonly value: string
    readonly label: string
    readonly description?: string
  }[]
}

export interface TranscriptQuestion {
  readonly key?: string
  readonly loading?: "reading" | "failed"
  readonly executionId: string
  readonly questionId: string
  readonly message: string
  readonly questions: readonly TranscriptAsked[]
}

export interface QuestionChoice {
  readonly key: string
  readonly values: readonly string[]
  readonly ownWords?: string
}

export type Message =
  | TurnMessage
  | NoteMessage
  | UnreadableMessage
  | UnreadableOverflowMessage
  | HandoffMessage

export interface TranscriptUnread {
  readonly runs: readonly { readonly from: number; readonly to: number }[]
  readonly heads: readonly number[]
  readonly headStarts?: Readonly<Record<number, string>>
}

export interface PersonWords {
  readonly turnId: string
  readonly text: string
}

export interface SplitAnswer {
  readonly turnId: string
  readonly ended: boolean
}

export interface TurnMessage {
  readonly id: string
  readonly role: "user" | "agent"
  readonly at: number
  readonly turn?: number
  readonly retriedAs?: readonly string[]
  readonly parts: readonly Part[]
  readonly observedInput?: string | null
  readonly delivery?: Delivery
  readonly expectedAskId?: string
  readonly returnsAsk?: true
  readonly followUpOf?: string
  readonly voiceGrantId?: string
  readonly selection?: ModelSelection
  readonly selectionIntent?: ModelIntent
  readonly attempt?: ModelAttempt
  readonly queued?: true
  readonly defaultProfileRequestId?: string
  readonly spoken?: true
  readonly artifact?: ArtifactAsk
  readonly press?: ViewPress
  readonly views?: readonly AgentView[]
  readonly personWords?: readonly PersonWords[]
  readonly sentWhileAsked?: AskedDecision
  readonly answered?: MessageAnswered
  readonly threadAsk?: ThreadAskTurn
  readonly working?: true
  readonly splitAnswer?: SplitAnswer
  readonly plan?: string
  readonly waiting?: true
  readonly setup?: MachineSetup
  readonly retry?: RetryCaption
  readonly terminal?: TurnTerminal
  readonly executionId?: string
  readonly requiredWorkFailed?: boolean
  readonly usageLimit?: UsageLimitNotice
  readonly app?: MessageApp
  readonly agent?: AgentSource
  readonly plugin?: string
  readonly nudge?: readonly string[]
  readonly localImages?: readonly DraftImage[]
  readonly quotePictures?: readonly (string | null)[]
  readonly note?: never
}

export interface NoteMessage {
  readonly id: string
  readonly role: "note"
  readonly at: number
  readonly parts: readonly Part[]
  readonly note: Note
  readonly observedInput?: never
  readonly delivery?: never
  readonly app?: never
  readonly unreadable?: never
}

export interface UnreadableMessage {
  readonly id: string
  readonly role: "unreadable"
  readonly at: number
  readonly parts: readonly Part[]
  readonly unreadable: { readonly id: string; readonly afterTurnId?: string }
  readonly note?: never
  readonly observedInput?: never
  readonly delivery?: never
  readonly app?: never
  readonly terminal?: never
  readonly executionId?: never
  readonly requiredWorkFailed?: never
}

export interface HandoffMessage {
  readonly id: string
  readonly role: "handoff"
  readonly at: number
  readonly parts: readonly Part[]
  readonly handoff: Handoff
  readonly note?: never
  readonly unreadable?: never
  readonly observedInput?: never
  readonly delivery?: never
  readonly app?: never
  readonly terminal?: never
  readonly executionId?: never
  readonly requiredWorkFailed?: never
}

export type Handoff =
  | { readonly kind: "switch"; readonly from: HandoffAgent; readonly to: HandoffAgent }
  | { readonly kind: "restart"; readonly to: HandoffAgent }
  | { readonly kind: "fork"; readonly omittedTurns: number }

export interface HandoffAgent {
  readonly agent?: string
  readonly model: string
}

export interface UnreadableOverflowMessage {
  readonly id: string
  readonly role: "unreadable-overflow"
  readonly at: number
  readonly parts: readonly Part[]
  readonly note?: never
  readonly unreadable?: never
  readonly observedInput?: never
  readonly delivery?: never
  readonly app?: never
  readonly terminal?: never
  readonly executionId?: never
  readonly requiredWorkFailed?: never
}

export interface MessageApp {
  readonly server: string
  readonly tool: string
}

export type ApprovalOrigin =
  | { readonly kind: "agent" }
  | { readonly kind: "app"; readonly server: string; readonly tool: string }

export type ApprovalChoice = "deny" | "always" | "once"

export interface ApprovalOption {
  readonly id: string
  readonly label: string
  readonly choice: ApprovalChoice
}

export type ApprovalAsk = "tool" | "message"

export interface ApprovalDeadline {
  readonly waitMs: number
  readonly dueAtMs: number
  readonly effect: "allow" | "deny"
  readonly reason: string
  readonly stopsTurn: boolean
}

export interface Approval {
  readonly id: string
  readonly command: string
  readonly loading?: "reading" | "failed"
  readonly reason: string
  readonly why?: string
  readonly origin: ApprovalOrigin
  readonly options: readonly ApprovalOption[]
  readonly ask: ApprovalAsk
  readonly deadline?: ApprovalDeadline
  readonly browser?: BrowserAsk
  readonly publish?: PublishAsk
}

export function offersChoice(approval: Approval, choice: ApprovalChoice): boolean {
  return approval.options.some((option) => option.choice === choice)
}

export function shownWhole(approval: Approval): boolean {
  return approval.loading === undefined
}

export function optionOf(
  approval: Approval,
  choice: ApprovalChoice,
): ApprovalOption | undefined {
  return approval.options.find((option) => option.choice === choice)
}

export interface TranscriptLease {
  readonly state: "live" | "ending" | "ended" | "interrupted" | "refused" | "unreadable"
  readonly environment?: "here" | "ssh" | "peer" | "boat" | "org_sandbox"
  readonly host?: string
  readonly cause?: "stopped" | "closed" | "revoked" | "expired" | "lost" | "idle"
  readonly refusal?:
    | "sandbox_unavailable"
    | "environment_unreachable"
    | "environment_version_mismatch"
    | "environment_busy"
    | "environment_platform_unsupported"
    | "environment_install_failed"
    | "agent_unavailable"
}

export interface TranscriptRuntime {
  readonly workspace: string
  readonly modelName: string
  readonly contextWindowTokens: number
}

export interface Activity {
  readonly label: string
  readonly since: number
  readonly setup?: true
}

export interface Transcript {
  readonly modelControl?: ModelControl
  readonly plan?: AgentPlan
  readonly plans?: readonly AgentPlan[]
  readonly sessionId: string
  readonly gatewayId?: string
  readonly messages: readonly Message[]
  readonly activity: Activity | null
  readonly approvals: readonly Approval[]
  readonly history?: HistoryExtent
  readonly unread?: TranscriptUnread
  readonly authenticationRefusal?: string
  readonly authenticationRefusalText?: string
  readonly openingRefused?: true
  readonly usageLimitAutoContinue?: boolean
  readonly questions?: readonly TranscriptQuestion[]
  readonly interactionNotice?: string
  readonly latestInputId?: string
  readonly agent?: string
  readonly model?: ModelRef
  readonly lease?: TranscriptLease
  readonly setups?: readonly MachineSetup[]
  readonly companions?: readonly Companion[]
  readonly runtime?: TranscriptRuntime
  readonly published?: readonly FilePart[]
  readonly publishedTotal?: number
  readonly publishedUnread?: boolean
  readonly access?: SessionAccess
  readonly revision: number
}

export const endsBelow = (message: TurnMessage): boolean =>
  (message.terminal !== undefined && !message.terminal.onMessage) ||
  (message.plan !== undefined && message.working !== true) ||
  message.views !== undefined

export const drawsNothing = (message: Message): boolean =>
  message.role === "agent" && message.parts.length === 0 && !endsBelow(message)

export function atWork(transcript: Transcript | undefined): boolean {
  if (!transcript) return false
  return (
    (transcript.activity !== null && !transcript.activity.setup) ||
    transcript.approvals.length > 0 ||
    (transcript.questions?.length ?? 0) > 0 ||
    transcript.messages.some(
      (message) => "working" in message && message.working === true,
    )
  )
}

export function emptyTranscript(sessionId: string): Transcript {
  return { sessionId, messages: [], activity: null, approvals: [], revision: 0 }
}

export function unconfirmed<Sent extends Message>(
  sent: readonly Sent[],
  transcript: Transcript | undefined,
): readonly Sent[] {
  if (!transcript) return sent
  const held = new Set(transcript.messages.map((message) => message.id))
  return sent.some((message) => held.has(message.id))
    ? sent.filter((message) => !held.has(message.id))
    : sent
}

export function groupSteps(parts: readonly Part[]): MessageGroup[] {
  const groups: MessageGroup[] = []
  for (const part of parts) {
    const last = groups[groups.length - 1]
    if (part.kind === "step") {
      if (Array.isArray(last)) last.push(part)
      else groups.push([part])
    } else if (part.kind === "file") {
      if (last && !Array.isArray(last) && last.kind === "files") last.files.push(part)
      else groups.push({ kind: "files", files: [part] })
    } else groups.push(part)
  }
  return groups
}

export function visibleGroups(
  parts: readonly Part[],
  view: "detailed" | "compact",
): MessageGroup[] {
  const all = groupSteps(parts)
  if (view !== "compact") return all
  const groups: MessageGroup[] = []
  for (const group of all) {
    if (Array.isArray(group)) continue
    const last = groups[groups.length - 1]
    if (
      group.kind === "text" &&
      last &&
      !Array.isArray(last) &&
      last.kind === "text" &&
      group.messageId !== undefined &&
      last.messageId === group.messageId
    ) {
      groups[groups.length - 1] = {
        kind: "text",
        text: last.text + group.text,
        messageId: last.messageId,
      }
      continue
    }
    groups.push(group)
  }
  return groups
}

export function stepActive(step: StepPart): boolean {
  return (
    step.status === "pending" ||
    step.status === "running" ||
    (step.steps?.some(stepActive) ?? false)
  )
}

export function runSettled(
  steps: readonly StepPart[],
  last: boolean,
  working: boolean,
): boolean {
  const backgroundRunning = steps.some(
    (step) =>
      step.backgroundTaskId && (step.status === "pending" || step.status === "running"),
  )
  return (
    !backgroundRunning &&
    (!working || (!last && steps.every((step) => !stepActive(step))))
  )
}

export function shownActivity(
  messages: readonly Message[],
  activity: Activity | null,
): Activity | null {
  if (!activity) return null
  const live = messages.some((message) => {
    if (!("working" in message) || message.working !== true) return false
    const groups = groupSteps(message.parts)
    return groups.some(
      (group, index) =>
        Array.isArray(group) && !runSettled(group, index === groups.length - 1, true),
    )
  })
  return live ? null : activity
}

export type InlineRun =
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "code"; readonly text: string }
  | { readonly kind: "strong"; readonly text: string }

export function inlineRuns(text: string): InlineRun[] {
  return text
    .split(/(`[^`]+`|\*\*[^*]+\*\*)/g)
    .filter((piece) => piece !== "")
    .map((piece): InlineRun => {
      if (piece.length > 2 && piece.startsWith("`") && piece.endsWith("`"))
        return { kind: "code", text: piece.slice(1, -1) }
      if (piece.length > 4 && piece.startsWith("**") && piece.endsWith("**"))
        return { kind: "strong", text: piece.slice(2, -2) }
      return { kind: "text", text: piece }
    })
}

export function sameWords(a: string, b: string): boolean {
  const plain = (text: string) =>
    text
      .trim()
      .toLowerCase()
      .replace(/[.?!:,;…]+$/, "")
      .replace(/\s+/g, " ")
  return plain(a) === plain(b)
}

export const titleLength = 48

export function titleFrom(text: string, length = titleLength): string {
  const first = text
    .trim()
    .split(/\n|(?<=[.?!])\s/)[0]
    .replace(/[.?!:,;]+$/, "")
  const characters = Array.from(first)
  const short =
    characters.length <= length
      ? first
      : `${characters
          .slice(0, length)
          .join("")
          .replace(/\s+\S*$/, "")}…`
  return short.charAt(0).toUpperCase() + short.slice(1)
}

export function messageText(message: Message): string {
  return message.parts
    .flatMap((part) =>
      part.kind === "text" ? [part.text] : part.kind === "list" ? part.items : [],
    )
    .join(" ")
}

export interface ToolCallIdentity {
  readonly sessionId: string
  readonly executionId: string
  readonly toolId: string
  readonly mcp?: {
    readonly server: string
    readonly tool: string
    readonly resourceUri?: string
  }
}

export function toolWidget(
  call: ToolCallIdentity,
): Extract<Part, { kind: "widget" }> | null {
  if (!call.mcp?.resourceUri) return null
  return {
    kind: "widget",
    widget: appWidget(call.mcp.server, call.sessionId, call.executionId, call.toolId),
  }
}

export const viewsShown = (messages: readonly Message[]): readonly AgentView[] =>
  messages.flatMap((message) => ("views" in message ? (message.views ?? []) : []))
