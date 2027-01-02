import type {
  PreparedSubmission,
  ExecutionTarget,
  PermissionTarget,
  QuestionTarget,
  QuestionChoice,
} from "@nessa/client/internal"
import type { ConversationListing, ConversationView, SubmissionReceipt } from "./view"
import {
  type ApprovalMode,
  type CommandFailure,
  type ConversationSelection,
  type AttachmentResource,
  type HeldFile,
  type HeldFileFailure,
  type ImageReference,
  type MessageContent,
  type ReadFailure,
  type TimerPress,
  type UploadFailure,
} from "../model"
import type { ModelReceipt, ModelRequest } from "../../chat-core"
import type { LocalTabs } from "./local-tabs"

export interface ConversationGateway {
  attachFiles(
    tabs: LocalTabs,
    files: AttachmentResource[],
    conversationId: string,
  ): LocalTabs
  removeFile(tabs: LocalTabs, id: string): LocalTabs
  changeUpload(tabs: LocalTabs, change: UploadChange): LocalTabs
  forgetStoredUploads(tabs: LocalTabs, conversationId: string): LocalTabs
  openConversation(tabs: LocalTabs, selection?: ConversationSelection): LocalTabs
  chooseModel(tabs: LocalTabs, selection: ConversationSelection): LocalTabs
  openListed(
    tabs: LocalTabs,
    listed: { serverConversationId: string; title: string | null },
    options?: { activate?: boolean },
  ): LocalTabs
  closeConversation(tabs: LocalTabs, conversationId: string): LocalTabs
  setDraft(tabs: LocalTabs, input: { draft: MessageContent; id?: string }): LocalTabs
  moveActive(tabs: LocalTabs, direction: -1 | 1): LocalTabs
  setActive(tabs: LocalTabs, conversationId: string): LocalTabs
}

export interface ConversationFollower {
  view(view: ConversationView): void
  failed(reason: ReadFailure, cause?: unknown): void
}

export interface ConversationListFollower {
  list(list: ConversationListing): void
  failed(reason: ReadFailure, cause?: unknown): void
}

export interface ConversationEffects {
  changeModel(conversationId: string, request: ModelRequest): Promise<ModelReceipt>
  setApprovalMode(conversationId: string, mode: ApprovalMode): Promise<ApprovalMode>
  setUsageLimitAutoContinue(enabled: boolean): Promise<boolean>
  create(
    conversationId: string,
    selection?: ConversationSelection,
  ): Promise<{ sessionId: string }>
  follow(conversationId: string, follower: ConversationFollower): () => void
  list(archived: boolean): Promise<ConversationListing>
  followList(archived: boolean, follower: ConversationListFollower): () => void
  archive(conversationId: string, archived: boolean): Promise<boolean>
  delete(conversationId: string): Promise<void>
  submit(input: PreparedSubmission): Promise<SubmissionReceipt>
  stageAttachment(
    conversationId: string,
    file: UploadedFile,
    bytes: Blob,
    signal: AbortSignal,
  ): Promise<ImageReference>
  readHeldFile: HeldFileReader
  readArtifactFile: HeldFileReader
  reorder(
    conversationId: string,
    executionIds: readonly string[],
  ): Promise<"applied" | "unchanged" | "queue_changed" | "priority_conflict">
  remove(target: ExecutionTarget): Promise<void>
  answer(target: PermissionTarget, optionId: string): Promise<void>
  answerQuestion(
    target: QuestionTarget,
    choices: readonly QuestionChoice[] | null,
  ): Promise<void>
  cancel(target: PermissionTarget): Promise<void>
  askAgain(conversationId: string, turnId: string): Promise<void>
  pressTimer(conversationId: string, press: TimerPress): Promise<void>
  close(conversationId: string): Promise<void>
  stop(target: ExecutionTarget): Promise<void>
}

export class ConversationUnavailableError extends Error {
  constructor() {
    super("Not connected to the gateway. Your message was not sent.")
    this.name = "ConversationUnavailableError"
  }
}

export class SubmissionRefusedError extends Error {
  constructor(
    readonly reason: CommandFailure,
    cause?: unknown,
    readonly code?: string,
    readonly agent?: string,
  ) {
    super(
      cause instanceof Error
        ? cause.message
        : `The gateway refused this message (${reason}).`,
      { cause },
    )
    this.name = "SubmissionRefusedError"
  }
}

export class ModelChangeFailedError extends Error {
  constructor(
    readonly uncertain: boolean,
    readonly code?: string,
    readonly reason?: CommandFailure,
    cause?: unknown,
  ) {
    super(cause instanceof Error ? cause.message : "The model was not changed.", {
      cause,
    })
    this.name = "ModelChangeFailedError"
  }
}

export const isNotAdmitted = (error: unknown): boolean =>
  error instanceof SubmissionRefusedError || error instanceof ConversationUnavailableError

export class ConversationReadFailedError extends Error {
  constructor(
    readonly reason: ReadFailure,
    cause?: unknown,
  ) {
    super(`The gateway did not answer with a view (${reason}).`, { cause })
    this.name = "ConversationReadFailedError"
  }
}

export type ControlOutcome = "refused" | "applied" | "settled" | "unknown"

export class ControlFailedError extends Error {
  constructor(
    readonly reason: CommandFailure | undefined,
    readonly outcome: ControlOutcome,
    cause?: unknown,
  ) {
    super(`The gateway could not complete this control (${reason ?? outcome}).`, {
      cause,
    })
    this.name = "ControlFailedError"
  }
}

export type UploadedFile = { digest: string; mediaType: string; size: number }

export class AttachmentStagingError extends Error {
  constructor(
    readonly reason: Exclude<UploadFailure, "unreadable">,
    cause?: unknown,
  ) {
    super(`The gateway did not take this image (${reason}).`, { cause })
    this.name = "AttachmentStagingError"
  }
}

export type UploadChange = { conversationId: string; placementId: string } & (
  | { to: "uploading" }
  | { to: "stored"; image: ImageReference }
  | { to: "failed"; reason: UploadFailure }
  | { to: "not-started" }
)

export type HeldFileReader = (
  conversationId: string,
  file: HeldFile,
  signal: AbortSignal,
) => Promise<Blob>

export type HeldFileSaver = (bytes: Blob, name: string) => Promise<"saved" | "cancelled">

export class HeldFileReadError extends Error {
  constructor(
    readonly reason: HeldFileFailure,
    cause?: unknown,
  ) {
    super(`The file was not read back (${reason}).`, { cause })
    this.name = "HeldFileReadError"
  }
}
