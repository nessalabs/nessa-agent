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
  type UploadFailure,
} from "../model"
import type { LocalTabs } from "./local-tabs"

/** Pure local draft and tab operations. Remote work uses injected effects below. */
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

/** Who is told what a followed conversation says ({@link ConversationEffects.follow}). */
export interface ConversationFollower {
  view(view: ConversationView): void
  /**
   * `reason` is all the panel decides on; `cause` is what it was translated
   * from, kept only so the console can say (a code this build has no name for
   * has no other way out).
   */
  failed(reason: ReadFailure, cause?: unknown): void
}

/** Explicit active or archived catalogue facts, without deriving status from omission. */
export interface ConversationListFollower {
  list(list: ConversationListing): void
  failed(reason: ReadFailure, cause?: unknown): void
}

/** External effects consumed by conversation commands. */
export interface ConversationEffects {
  /** Apply an offered preset on an idle conversation and return the committed choice. */
  setApprovalMode(conversationId: string, mode: ApprovalMode): Promise<ApprovalMode>
  /**
   * Turn this gateway's usage-limit continuation preference on or off.
   * It is shared by every conversation. On schedules a continuation for each
   * currently blocked eligible turn. Off cancels open schedules.
   * Resolves after a fresh authoritative view has been applied to each current
   * follow, including when another client won with a different preference.
   * A stopped or failed refresh rejects; the RPC receipt does not replace a view.
   */
  setUsageLimitAutoContinue(enabled: boolean): Promise<boolean>
  create(
    conversationId: string,
    selection?: ConversationSelection,
  ): Promise<{ conversationId: string }>
  /**
   * Follow a conversation: `follower.view` is told the gateway's bounded view
   * now and again whenever it changes, until the returned function stops it;
   * nothing is told after. Each follow is stopped only by its own function:
   * the caller stops the earlier follow of a conversation before following it
   * again, and the new one's first view is read after the call (so after any
   * command answered before it), once the earlier one is closed. A view
   * that cannot be had is `follower.failed`, with the panel's own word for
   * why, and the follow keeps trying unless the word says nothing will
   * change (`deleted`). No caller looks at a wire code or a sentence.
   */
  follow(conversationId: string, follower: ConversationFollower): () => void
  /**
   * The caller's conversations as the gateway lists them, newest first: the
   * archived ones when `archived`, the rest otherwise. A read:
   * it rejects with {@link ConversationReadFailedError} for the same reasons.
   */
  list(archived: boolean): Promise<ConversationListing>
  /**
   * Follow one catalogue classification until stopped. The client owns pending
   * subscription cleanup; the history slice owns the active/archived pair and
   * publication generation (record-subscriptions table PL1–PL10).
   */
  followList(archived: boolean, follower: ConversationListFollower): () => void
  /**
   * Archive (`true`) or unarchive a conversation: whether the list shows it.
   * Resolves with whether anything changed — false when it already was, or
   * when the gateway has no summary for it (nothing was said in it, or its
   * summary was never written), since it archives only what it lists. Rejects as a control does, with
   * {@link ControlFailedError}.
   */
  archive(conversationId: string, archived: boolean): Promise<boolean>
  /**
   * Delete a conversation permanently. Rejects as a control does; a rejection
   * whose reason is `conversation-erasure-incomplete` or `deletion-unrecorded`
   * is a delete that happened; any other, but for `not-connected`, has the
   * outcome `unknown`, since that is all the gateway promises.
   */
  delete(conversationId: string): Promise<void>
  submit(input: PreparedSubmission): Promise<SubmissionReceipt>
  /**
   * Put an image's original bytes on the gateway and learn what it stored them
   * as. The conversation must exist (`create` first). `file` describes exactly
   * the bytes sent; the answer is the gateway's own reference — converted and
   * compressed to what the selected model takes, so possibly a different
   * digest, encoding, and size — and is the only thing a message may name.
   * Rejects with {@link AttachmentStagingError}.
   */
  stageAttachment(
    conversationId: string,
    file: UploadedFile,
    bytes: Blob,
    /** Aborted when the file stops being wanted; the upload stops with it. */
    signal: AbortSignal,
  ): Promise<ImageReference>
  /**
   * Read back a file the conversation holds — an image uploaded into it, or
   * one its agent published — as its view names it. Resolves only with bytes
   * whose size and SHA-256 are the ones named, and rejects with a
   * {@link HeldFileReadError} otherwise. Once `signal` aborts it rejects too,
   * and nobody is left waiting for the reason.
   */
  readHeldFile: HeldFileReader
  reorder(
    conversationId: string,
    executionIds: readonly string[],
  ): Promise<"applied" | "unchanged" | "queue_changed" | "priority_conflict">
  remove(target: ExecutionTarget): Promise<void>
  answer(target: PermissionTarget, optionId: string): Promise<void>
  /** Answer one question the agent asked; null choices decline it. */
  answerQuestion(
    target: QuestionTarget,
    choices: readonly QuestionChoice[] | null,
  ): Promise<void>
  cancel(target: PermissionTarget): Promise<void>
  close(conversationId: string): Promise<void>
  /** Stop one captured turn. The attachment stays open and its uploads stay held. */
  stop(target: ExecutionTarget): Promise<void>
}

/** No live transport accepted this operation; unlike a lost acknowledgement, no message was submitted. */
export class ConversationUnavailableError extends Error {
  constructor() {
    super("Not connected to the gateway. Your message was not sent.")
    this.name = "ConversationUnavailableError"
  }
}

/**
 * The gateway answered a conversation's creation, a send, or a steer with a
 * refusal it decides before admission. Unlike a lost acknowledgement, this
 * proves the message was not taken: the draft can come back, and nothing is
 * left to retry as-is. `attachment-not-found` and `attachment-unavailable` mean
 * a named image is no longer there to be sent: its reference is dead and its
 * bytes must go up again.
 */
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

/**
 * A read did not produce a view this panel can show, and why, in the panel's own
 * words — never by reading the message.
 *
 * Unlike a command's failure this carries no outcome, because a read has none:
 * it asked the gateway for nothing and changed nothing, so the only fact is that
 * the view on screen is older than the gateway's. Every rejected read arrives as
 * one of these, including the ones whose cause this build cannot name — an
 * unnamed cause is still a stale view, and {@link ReadFailure} has the word for
 * exactly that.
 */
export class ConversationReadFailedError extends Error {
  constructor(
    readonly reason: ReadFailure,
    cause?: unknown,
  ) {
    super(`The gateway did not answer with a view (${reason}).`, { cause })
    this.name = "ConversationReadFailedError"
  }
}

/**
 * What the gateway said became of a control that failed.
 *
 * Three states and not a flag, because a failed control has three honest
 * answers and two of them are certain. `refused` is the gateway deciding the
 * command before applying any of it — a code it rejects up front, or a review
 * whose option it reports as still pending. `applied` is the opposite
 * certainty: the review's option was consumed, so the choice took effect and
 * the command failed after that. `unknown` is the only one that leaves it open,
 * and is what the client's own sentence describes.
 *
 * A boolean here would have made `applied` and `unknown` the same answer, which
 * is the loss this type exists to prevent.
 */
export type ControlOutcome = "refused" | "applied" | "unknown"

/**
 * The gateway answered a conversation control with something worth passing on:
 * a reason this panel has a word for, a certain outcome, or both.
 *
 * Deliberately not named a refusal, because the reason alone does not say the
 * control was refused: `attachment-cleanup-unavailable` is a close that did
 * happen and whose release of the conversation's uploads did not. The two facts
 * do not determine each other — a review still pending is refused under any
 * code, including one this build has no word for — so both are carried, and the
 * store reads the conversation again regardless. It never replays a control.
 */
export class ControlFailedError extends Error {
  constructor(
    /** Undefined when the gateway's code has no word here; the outcome may still be certain. */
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

/** The bytes being uploaded: their SHA-256, declared media type, and length. */
export type UploadedFile = { digest: string; mimeType: string; size: number }

/**
 * The gateway did not take an image's bytes, and why, as something to branch on
 * — never by reading the message. The reasons are {@link UploadFailure}, minus
 * `unreadable`, which is this window failing before the gateway saw anything.
 */
export class AttachmentStagingError extends Error {
  constructor(
    readonly reason: Exclude<UploadFailure, "unreadable">,
    cause?: unknown,
  ) {
    super(`The gateway did not take this image (${reason}).`, { cause })
    this.name = "AttachmentStagingError"
  }
}

/** One step in the named local conversation's draft upload. `stored` carries the gateway's reference. */
export type UploadChange = { conversationId: string; placementId: string } & (
  | { to: "uploading" }
  | { to: "stored"; image: ImageReference }
  | { to: "failed"; reason: UploadFailure }
  | { to: "not-started" }
)

/**
 * Reads back one file a conversation holds, verified: see
 * {@link ConversationEffects.readHeldFile}.
 */
export type HeldFileReader = (
  conversationId: string,
  file: HeldFile,
  /** Aborted when the file stops being wanted; the read stops with it. */
  signal: AbortSignal,
) => Promise<Blob>

/**
 * Hands verified bytes to the person to keep, under a suggested `name`: the
 * host's own way of saving a file — a save dialog on a desktop host, the
 * page's download in a browser. Resolves `cancelled` when the person closed
 * the dialog without choosing anywhere, which is not a failure; rejects when
 * nothing was saved for any other reason. Provided by composition, from the
 * host.
 */
export type HeldFileSaver = (bytes: Blob, name: string) => Promise<"saved" | "cancelled">

/**
 * A held file was not read back, and why, as something to branch on — never by
 * reading the message. Nothing of it was handed over.
 */
export class HeldFileReadError extends Error {
  constructor(
    readonly reason: HeldFileFailure,
    cause?: unknown,
  ) {
    super(`The file was not read back (${reason}).`, { cause })
    this.name = "HeldFileReadError"
  }
}
