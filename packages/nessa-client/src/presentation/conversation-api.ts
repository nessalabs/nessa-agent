import {
  captureQuestionChoices,
  questionFields,
  type QuestionTarget,
  type QuestionChoice,
} from "../application/question-target.js"
import {
  executionFields,
  issueExecutionTarget,
  type ExecutionTarget,
} from "../application/execution-target.js"
import {
  NessaConversationMutationError,
  NessaConversationControlError,
} from "../application/conversation-mutation-error.js"
import type { RequestDeadline, RpcRequester } from "../application/session-port.js"
import {
  conversationDeleteTimeoutMs,
  conversationWorkspaceTimeoutMs,
} from "../application/agent-budgets.js"
import { bounds, passiveReadTiming, ProductMethod } from "../generated/product.js"
import type {
  ConversationArtifactReference,
  ConversationCreateResult,
  ConversationListResult,
  ConversationMessageDelivery,
  ConversationMessageReceipt,
  ConversationMessageStatusResult,
  ConversationDecisionsResult,
  DecisionExplainResult,
  DecisionForgetNoteResult,
  DecisionHelperQueueResult,
  DecisionLogResult,
  DecisionOverviewResult,
  DecisionSetHelperParams,
  DecisionSetHelperResult,
  DecisionShowAnywayResult,
  ProjectRulesParams,
  ProjectRulesResult,
  RuleChangeParams,
  RuleChangeResult,
  ConversationReadTranscriptParams,
  ConversationSearchTranscriptParams,
  ConversationReadAttachmentParams,
  SessionIdentity,
  TranscriptPage,
  TranscriptAttachmentRange,
  DecisionSettings,
  ConversationObserveCursor,
  ConversationObserveResult,
  ConversationView,
  ConversationEarlier,
  ConversationPoint,
  ConversationPermission,
  ConversationQuestion,
  ConversationReceipt,
  ConversationMutationResult,
  ConversationExpectedSelection,
  ConversationSwitchAgentResult,
  ConversationQuestionChoice,
  ConversationPermissionRulesResult,
  ConversationReorderResult,
  ConversationRevokePermissionRuleResult,
  ConversationSetApprovalModeResult,
  ConversationSetUsageLimitAutoContinueResult,
  ConversationSetModelResult,
  ConversationCapability,
  ConversationShareResult,
  ConversationSharesCursor,
  ConversationSharesResult,
  ConversationWebhookCursorParams,
  ConversationWebhookCursorResult,
  ConversationWebhookResetResult,
  ConversationToolPolicy,
  ApprovalMode,
  PermissionRule,
  ImageAttachment,
  LinkedFile,
  UploadedFileAttachment,
} from "../generated/product.js"
import {
  imageAttachmentsProblem,
  linkedFilesProblem,
  uploadedFilesProblem,
} from "../protocol/attachment-validate.js"
import {
  conversationId,
  conversationIdPattern,
  conversationList,
  conversationMessageReceipt,
  conversationMessageStatus,
  conversationDecisions,
  decisionExplain,
  decisionForgetNote,
  decisionHelperQueue,
  decisionLog,
  decisionOverview,
  decisionSetHelper,
  decisionShowAnyway,
  decisionSettings,
  pauseAutoPickApplied,
  projectRules,
  ruleChange,
  validOwnerAskId,
  conversationObserve,
  conversationView,
  conversationEarlier,
  conversationReceipt,
  conversationCommandReceipt,
  conversationMutation,
  conversationSwitch,
  conversationReorder,
  conversationApprovalMode,
  conversationUsageLimitAutoContinue,
  conversationModel,
  conversationShareResult,
  conversationShares,
  maxPolicyRevision,
  minExpectedPolicyRevision,
  conversationPermission,
  conversationQuestion,
  permissionReviewRange,
  reviewKeyPattern,
} from "../protocol/conversation-validate.js"
import { decimal } from "../protocol/passive-read-validate.js"
import { recordHead, validRecordScope } from "../protocol/record-read-validate.js"
import {
  permissionFields,
  type PermissionTarget,
} from "../application/permission-target.js"
import { checkedRequests } from "./checked-requests.js"
import { checkedShape, fitsProductShape } from "../protocol/product-shape.js"
import type { ProductShapeName } from "../generated/product-shapes.js"

/** Which of the caller's conversations `list()` returns. */
export type ConversationListOptions = {
  /** True for archived conversations only; false or omitted for the rest. */
  archived?: boolean
}

/** One page of `observe()`. */
export type ConversationObserveOptions = {
  /** True for archived conversations only; false or omitted for the rest. */
  archived?: boolean
  /** Absent on the first page. Later pages echo the cursor the previous page returned. */
  cursor?: ConversationObserveCursor
}

/** Optional caller-managed action identity. The client generates it when omitted. */
export type ConversationActionOptions = {
  /** Stable action attribution. Creation, message admission and the idempotent `releaseApp` control support same-ID retries; other controls require a fresh read and a new deliberate action. */
  requestId?: string
}
/** Whether a chat's deletion also deletes the artifacts of its owner that no other chat shows. Omitted, they stay in the Library. */
export type ConversationDeleteOptions = ConversationActionOptions & {
  deleteArtifacts?: boolean
}
/** Optional IDs and delivery mode, filled by the client preparation wrapper. */
export type ConversationPrepareOptions = ConversationActionOptions & {
  expectedAskId?: string
  returnsAsk?: true
  voiceGrantId?: string
  expectedSelection?: Readonly<ConversationExpectedSelection>
  /** Original stored inputs. Files are placed where the agent executes. */ uploads?: readonly UploadedFileAttachment[]
  /** Reuse only for the same logical message. */ executionId?: string
  /** Queued by default; steering uses the agent's supported behavior. */ mode?:
    "queued" | "steering"
  /** The person said it aloud; recorded as this client's claim. */ spoken?: boolean
}
/** How a prepared message is submitted. */
export type ConversationSubmitOptions = {
  /** The conversation runs away from this machine: its workspace may be woken or made first. */
  waitsOnWorkspace?: boolean
}
/** A share or revoke, built on the grant as it was read. */
export type ConversationShareOptions = ConversationActionOptions & {
  /**
   * The `policyRevision` of the device's grant this change was built on, as
   * `shares()` listed it or an earlier `share()` answered it. The gateway
   * makes the change only while the grant is still at that revision, and
   * otherwise refuses it `share_grant_changed`, changing nothing. 0 names no
   * grant held (a revision starts at 1), so a first grant built on a list
   * without one is refused once another lands. Omitted, the change is made
   * whatever the device holds.
   */
  expectedPolicyRevision?: number
}
/** Create a named conversation, or omit its identity to generate a UUID. */
export type ConversationCreateOptions = ConversationActionOptions & {
  /** Stable conversation identity within the authenticated organization. */
  conversationId?: string
  /** The coding agent this conversation runs on for the rest of its life.
   * Omitted takes the gateway's own default. A conversation that already exists
   * reopens on the agent it was created with, whatever is passed here. A name
   * this gateway does not run is refused by the gateway, as a
   * NessaConversationMutationError with `uncertain` false. */
  agent?: string
  /** Initial catalog model when a new conversation is created. */
  model?: string
  /** Initial provider preset; omitted selects ask, or the channel's preset. */
  approvalMode?: ApprovalMode
  /** The channel this conversation is in for its whole life: one
   * `channels.list()` returned. Omitted is the default channel. Its agent,
   * model and preset fill in what is omitted here. One the gateway does not
   * name for this person is refused as `channel_not_found`, with `uncertain`
   * false. */
  channelId?: string
  /** The SSH destination this conversation's agent runs on for its whole
   * life: one `agents.list` returned under `environments`. Omitted runs it on
   * the gateway's own machine. One the gateway does not name is refused as
   * `environment_not_configured`, with `uncertain` false. */
  environment?: string
}
/** Message admission receipt with the client-owned action identity. */
export type ConversationSubmission = Readonly<ConversationReceipt> & {
  /** Original conversation identity. */ readonly conversationId: string
  /** Target owned before the admission request started. */ readonly target: ExecutionTarget
  /** Original action identifier. */ readonly requestId: string
}

/** Agent conversation commands. Creation and message admission failures expose NessaConversationMutationError.retry(). Controls expose NessaConversationControlError with uncertain effect status and require a fresh read before another deliberate action. Read returns a bounded full replacement view, suitable for serialized polling. */
/**
 * The title the gateway keeps for what a person typed to rename a
 * conversation, or `null` when nothing is left to call it: one line, every
 * run of whitespace or control characters one space, none at either end, cut
 * to the published maximum of code points. The gateway refuses any other
 * title (`invalid_request`), so pass this to `rename`. It folds at least what
 * the gateway calls whitespace or a control character, so what it returns
 * the gateway always takes.
 */
export function conversationTitle(text: string): string | null {
  const line = text.replace(/[\s\p{Cc}]+/gu, " ").trim()
  const cut = Array.from(line).slice(0, bounds.maxConversationRenameCharacters)
  return cut.join("").trimEnd() || null
}

export type ConversationApi = {
  /** Create or reopen a conversation. The gateway answers when the original attachment is ready. IDs are generated when options are omitted. */
  create: (options?: ConversationCreateOptions) => Promise<ConversationCreateResult>
  /** Change the provider preset using its native application boundary; pending reviews retain their identity. */
  setApprovalMode: (
    conversationId: string,
    mode: ApprovalMode,
    options?: ConversationActionOptions,
  ) => Promise<ConversationSetApprovalModeResult>
  /**
   * Turn this gateway's usage-limit continuation preference on or off.
   * The preference is shared by every conversation on this gateway.
   * Turning it on schedules a continuation for each currently blocked
   * eligible turn. Turning it off cancels open schedules.
   */
  setUsageLimitAutoContinue: (
    enabled: boolean,
    options?: ConversationActionOptions,
  ) => Promise<ConversationSetUsageLimitAutoContinueResult>
  setModel: (
    conversationId: string,
    model: string,
    options?: ConversationActionOptions & { agent?: string },
  ) => Promise<ConversationSetModelResult>
  /**
   * Carry the conversation on under another agent and model. The next message
   * opens a new session of that agent, which is given the earlier turns as
   * text; `read()` lists the switch in `handoffs`, where the transcript draws
   * a line. Refused while a turn runs or waits, and for the agent the
   * conversation already runs on (use `setModel`). `applied` is false when
   * the switch was not made.
   */
  switchAgent: (
    conversationId: string,
    agent: string,
    model: string,
    options?: ConversationActionOptions,
  ) => Promise<ConversationSwitchAgentResult>
  startFresh: (
    conversationId: string,
    options?: ConversationActionOptions,
  ) => Promise<ConversationMutationResult>
  /**
   * Start a new conversation from a copy of `sourceConversationId`'s turns, on
   * its agent, model, approval preset and environment. The source must be
   * the caller's own. The new one's first `read()` lists the copied turns in
   * `handoffs`. IDs are generated when
   * options are omitted, and a retry of one request opens the same fork.
   */
  fork: (
    sourceConversationId: string,
    options?: Pick<ConversationCreateOptions, "conversationId" | "requestId">,
  ) => Promise<ConversationCreateResult>
  /** Read current provider lifecycle, output, queue, tools, and complete actionable permission choices. */
  read: (conversationId: string) => Promise<ConversationView>
  /**
   * Read what came before `before` in the conversation's saved history: the
   * turns nearest it that fit one frame, oldest first, ending where `before`
   * is. A view lists them only as `earlier`; its first message's start is
   * where to read before. With `after`, only what comes after that point, to
   * fill the gap between two points. Either end can instead be a turn's
   * place in the history (each message's `turn`): a number names that
   * turn's start. A point or place the gateway's history does not hold is
   * refused as invalid input. Opens nothing.
   */
  readEarlier: (
    conversationId: string,
    before: ConversationPoint | number,
    after?: ConversationPoint | number,
  ) => Promise<ConversationEarlier>
  whoami: (conversationId: string) => Promise<SessionIdentity>
  readTranscript: (
    conversationId: string,
    options?: Omit<ConversationReadTranscriptParams, "conversationId">,
  ) => Promise<TranscriptPage>
  searchTranscript: (
    conversationId: string,
    options: Omit<ConversationSearchTranscriptParams, "conversationId">,
  ) => Promise<TranscriptPage>
  readAttachment: (
    conversationId: string,
    options: Omit<ConversationReadAttachmentParams, "conversationId">,
  ) => Promise<TranscriptAttachmentRange>
  /**
   * List the conversations the authenticated caller owns, most recently
   * updated first, at most 500: each with its title, the last thing said in
   * it, when, and whether it is running. Closed conversations are included;
   * archived ones only when `options.archived` asks for them, and then only
   * they. Listing opens no provider, so it is cheap to call when a list is shown.
   */
  list: (options?: ConversationListOptions) => Promise<ConversationListResult>
  /**
   * Read one catalogue page of the conversations `list()` would name.
   * Walk the cursor until `complete` is true to see every stored summary
   * under that filter. A page with `complete: false` is not that set,
   * including when it has no cursor. The page holds at most one catalogue
   * page, not a larger list. Observing opens no provider.
   */
  observe: (options?: ConversationObserveOptions) => Promise<ConversationObserveResult>
  /** Fill optional identities and capture a complete message before effects.
   * Text is at most 8 KiB UTF-8 and may be blank only beside an image/file.
   * Images are references returned by attachments staging, not original bytes;
   * files are absolute paths on the gateway's machine. `options.uploads` names
   * original stored files delivered into the execution environment. The shared published
   * attachment validators own their bounds. Caller lists and entries are copied.
   * Throws TypeError before create or admission when any argument is invalid.
   */
  prepare: (
    conversationId: string,
    text: string,
    attachments?: readonly ImageAttachment[],
    files?: readonly LinkedFile[],
    options?: ConversationPrepareOptions,
  ) => PreparedSubmission
  /**
   * Submit the exact immutable message prepared before any asynchronous effects.
   * `options.waitsOnWorkspace` says the conversation runs away from this
   * machine, so its workspace may have to be woken or made before the message
   * is taken: the request then waits as long as a channel create does
   * (`conversationWorkspaceTimeoutMs`) rather than the configured timeout.
   */
  submit: (
    prepared: PreparedSubmission,
    options?: ConversationSubmitOptions,
  ) => Promise<ConversationSubmission>
  /**
   * Leave a note in this conversation: saved with who left it, it starts and
   * steers no turn. A `record_only` note is only kept; a `next_turn` note
   * waits for the next turn a person starts while the agent is idle, which
   * hands it to the model labelled with its author. The same `requestId`
   * with the same text and delivery answers the first note again, so a
   * failure's `retry()` saves it at most once.
   * @param text - 1 to 8 KiB UTF-8, not all blank, kept exactly.
   * @param delivery - `record_only` or `next_turn`.
   * @throws TypeError before anything is sent when the text breaks these bounds.
   */
  message: (
    conversationId: string,
    text: string,
    delivery: ConversationMessageDelivery,
    options?: ConversationActionOptions,
  ) => Promise<ConversationMessageReceipt>
  /**
   * Where the caller's own note left under `requestId` stands now: pending,
   * taken by a turn (`executionId`), or retired (`retiredReason`). `found` is
   * false while no note is saved under it; send the same request again to
   * save it at most once. This writes nothing.
   */
  messageStatus: (
    conversationId: string,
    requestId: string,
  ) => Promise<ConversationMessageStatusResult>
  /** Remove the captured waiting input before provider dispatch. */
  remove: (
    target: ExecutionTarget,
    options?: ConversationActionOptions,
  ) => Promise<ConversationMutationResult>
  /** Atomically reorder the complete waiting queue. Include every waiting execution once (at most 64); steering must remain ahead of ordinary input. A changed queue or priority conflict leaves it unchanged. Refresh after either outcome or an uncertain acknowledgement. */
  reorder: (
    conversationId: string,
    executionIds: readonly string[],
    options?: ConversationActionOptions,
  ) => Promise<ConversationReorderResult>
  /** Select an exact offered option for the identified pending review. */
  answer: (
    target: PermissionTarget,
    optionId: string,
    options?: ConversationActionOptions,
  ) => Promise<ConversationMutationResult>
  /**
   * Read what one waiting review shows: who asked, its whole input, every
   * choice, and any deadline.
   *
   * A view lists each waiting review by its key alone. Read it here, and offer
   * no choice on it until this returns. Ranges of
   * `bounds.maxReviewRangeBytes` are asked one after another, each held to the
   * range asked; the assembled bytes are parsed only when they are the whole
   * length and UTF-8, and returned only when they are a valid review.
   * @param conversationId - The conversation whose view lists the review.
   * @param review - The review's key, as the view lists it.
   * @param options - `signal` abandons the read between ranges.
   * @returns The review, as its live owner holds it.
   * @throws The session's refusal, `stale_permission` once the review no
   * longer waits; `Error` for an answer that is not the range asked for or
   * not a review.
   */
  permissionReview: (
    conversationId: string,
    review: string,
    options?: { signal?: AbortSignal },
  ) => Promise<ConversationPermission>
  /**
   * Read all one waiting question asks: the agent's message and every
   * question, with its options.
   *
   * A view lists each waiting question by a small entry under its key. Read
   * it here, and offer no answer to it until this returns; it is read as
   * {@link ConversationApi.permissionReview} reads a review.
   * @param conversationId - The conversation whose view lists the question.
   * @param question - The question's key, as the view lists it.
   * @param options - `signal` abandons the read between ranges.
   * @returns The question, as the agent's live invocation holds it.
   * @throws The session's refusal, `stale_permission` once the question no
   * longer waits; `Error` for an answer that is not the range asked for or
   * not that question.
   */
  questionReview: (
    conversationId: string,
    question: string,
    options?: { signal?: AbortSignal },
  ) => Promise<ConversationQuestion>
  /**
   * Answer one question the agent asked, or decline it.
   *
   * `choices` of null declines: the agent is told it was asked and answered
   * with nothing, which is an answer rather than silence. A question left out
   * of `choices` is skipped, which every ask permits.
   * A failed acknowledgement is a control error without replay; read the
   * current question before making a new deliberate answer.
   */
  answerQuestion: (
    target: QuestionTarget,
    choices: readonly QuestionChoice[] | null,
    options?: ConversationActionOptions,
  ) => Promise<ConversationMutationResult>
  /** Withdraw the identified review with a human-readable reason recorded by the gateway. */
  cancel: (
    target: PermissionTarget,
    reason: string,
    options?: ConversationActionOptions,
  ) => Promise<ConversationMutationResult>
  /** Close the provider context and stop admitted work; saved conversation history remains. */
  close: (
    conversationId: string,
    options?: ConversationActionOptions,
  ) => Promise<ConversationMutationResult>
  /** Stop the named turn. A queued turn is withdrawn and the active turn is cancelled. The attachment stays open. */
  stop: (
    target: ExecutionTarget,
    options?: ConversationActionOptions,
  ) => Promise<{ requestId: string; stage: string; outcome?: string }>
  /** Archive a conversation: `list()` stops showing it unless archived ones are asked for. Nothing is stopped or removed, and a new message unarchives it. `applied` is false when it was already archived, or when the gateway has no summary for it (nothing was said in it, or its summary was never written) — such a conversation is never listed, so there is nothing to archive. */
  archive: (
    conversationId: string,
    options?: ConversationActionOptions,
  ) => Promise<ConversationMutationResult>
  /** Undo `archive`. `applied` is false when it was not archived. */
  unarchive: (
    conversationId: string,
    options?: ConversationActionOptions,
  ) => Promise<ConversationMutationResult>
  /** Rename a conversation: `list()` and `read()` show `title` from now on, and a later message does not rename it back. `title` must be one the gateway keeps, as `conversationTitle` makes it; the gateway refuses anything else with `invalid_request`. `applied` is false when it already has that title, or when the gateway has no summary for it, as for `archive`. */
  rename: (
    conversationId: string,
    title: string,
    options?: ConversationActionOptions,
  ) => Promise<ConversationMutationResult>
  unpublish: (
    conversationId: string,
    artifactId: string,
    options?: ConversationActionOptions,
  ) => Promise<ConversationMutationResult>
  /** What `conversationId`'s agents asked its owner with `ask_owner`, and what became of each — waiting, decided by the owner's next message, or replaced by a newer ask — newest first, at most 100. The owner's alone: anyone else is refused `conversation_not_found`. */
  decisions: (conversationId: string) => Promise<ConversationDecisionsResult>
  /** How the caller's decisions behave: whether an ask its agent allowed it on, whose recommended choice is easy to undo, is answered with that choice after `autoPickAfterSeconds` with no answer. Until set: on, after 300 seconds. */
  decisionSettings: () => Promise<DecisionSettings>
  /** Keep how the caller's decisions behave; answers with what was kept. A wait outside 60 to 86,400 seconds is refused here, before it is sent. */
  setDecisionSettings: (settings: DecisionSettings) => Promise<DecisionSettings>
  /** Hold, or let go, auto-pick on one decision still waiting in `conversationId`. `applied` is false when that ask is not waiting any more. The owner's alone, as for `decisions`. */
  pauseAutoPick: (
    conversationId: string,
    askId: string,
    paused: boolean,
  ) => Promise<boolean>
  explainDecision: (
    askId: string,
    reason: string,
    conversationId?: string,
  ) => Promise<DecisionExplainResult>
  decisionLog: (options?: {
    projectId?: string
    cursor?: string
    limit?: number
  }) => Promise<DecisionLogResult>
  decisionOverview: (projectId?: string) => Promise<DecisionOverviewResult>
  projectRules: (
    projectId: string,
    options?: Omit<ProjectRulesParams, "projectId">,
  ) => Promise<ProjectRulesResult>
  changeRule: (params: RuleChangeParams) => Promise<RuleChangeResult>
  setDecisionHelper: (params: DecisionSetHelperParams) => Promise<DecisionSetHelperResult>
  decisionHelperQueue: (projectId?: string) => Promise<DecisionHelperQueueResult>
  showDecisionAnyway: (
    conversationId: string,
    askId: string,
  ) => Promise<DecisionShowAnywayResult>
  forgetDecisionNote: (noteId: string) => Promise<DecisionForgetNoteResult>
  /**
   * The owner's remembered permission rules, in the order they were stored.
   * A shared user is refused. A rule is one tool in one workspace.
   */
  permissionRules: (
    options?: ConversationActionOptions,
  ) => Promise<ConversationPermissionRulesResult>
  /**
   * Delete one remembered rule. `applied` is false when no rule has that id.
   * A shared user is refused. Later reviews of that tool ask again.
   */
  revokePermissionRule: (
    ruleId: string,
    options?: ConversationActionOptions,
  ) => Promise<ConversationRevokePermissionRuleResult>
  /**
   * Delete a conversation permanently: the gateway stops it, asks its agent to
   * delete the agent's own session, records who deleted it, and erases its
   * history, uploads and summary; audit evidence is kept, and so are the
   * artifacts made in it unless `deleteArtifacts` is true. Every later command
   * on it rejects with `conversation_deleted` — except its owner deleting it
   * again, which resolves with `applied: true` for a repeat of the deciding
   * request (same caller, surface and `requestId`) and `applied: false`
   * otherwise — so a surface holding it
   * should let it go; anyone else is told `conversation_not_found`. A rejection
   * with `conversation_erasure_incomplete` means it *was* deleted and some
   * stored data remains; one with `audit_unavailable` means it *was* deleted
   * and what did not finish is the record of it — the deletion record, or the
   * uploads' own evidence. Any other rejection from a delete means only that
   * whether it was deleted is not known: list it, or delete again. Deleting again, and each gateway start, tries the
   * erasure again; an agent that keeps refusing to delete its own session, or
   * a damaged history, needs the operator.
   */
  delete: (
    conversationId: string,
    options?: ConversationDeleteOptions,
  ) => Promise<ConversationMutationResult>
  /**
   * Grant one paired device or peer gateway a capability set on one of the
   * caller's conversations, or change the capabilities and constraints it
   * holds there (`conversation.share`, `credential.manage`). `credentialId`
   * is one `client.credentials.list()` names. The only sets are `read`,
   * `read` and `comment`, and those plus `drive`. A set that includes
   * `drive` needs `policy`; the others take none, and the gateway refuses
   * either mistake `invalid_request`, as it does a set that is not one of
   * those three and a policy past the schema's bounds (published in
   * `bounds`: `maxToolPolicyPatterns`, `maxToolPatternBytes`). Comment and drive are the
   * capability on the grant, including for a gateway principal. A credential
   * that is not a paired reader is refused `capabilities_refused`.
   * `details.policies` names the Cedar policy ids, and is empty when no
   * permit matched. Nothing is written.
   * The answer names the grant's `policyRevision`, the grant epoch, once the
   * share is made. `applied` is false when that same receiver and credential
   * already held those capabilities and constraints, and the epoch is kept.
   * Replacing the receiver or the credential applies and moves the catalogue
   * revision. The epoch stays when the capabilities and constraints do.
   * With `expectedPolicyRevision`, a grant no longer at that revision is
   * refused `share_grant_changed`. The same `requestId` answers what it
   * answered first, its revision included, so a failure's `retry()` grants at
   * most once.
   * @throws TypeError before anything is sent for a malformed conversation ID,
   * a blank or over-long credential or request ID, or an expected revision
   * that is not a whole number from 0 to 2^53 - 1.
   */
  share: (
    conversationId: string,
    credentialId: string,
    capabilities: readonly ConversationCapability[],
    policy?: ConversationToolPolicy,
    options?: ConversationShareOptions,
  ) => Promise<ConversationShareResult>
  /**
   * Revoke one paired party's grant on one of the caller's conversations,
   * whatever capabilities it holds (`conversation.unshare`). It needs only ownership, so it
   * works on a deleted conversation and for a party since unpaired. `applied`
   * is false when no grant was held; either way none is held afterwards. With
   * `expectedPolicyRevision`, a grant no longer at that revision is refused
   * `share_grant_changed`. Retried under the same `requestId`, it answers
   * what it answered first.
   * @throws TypeError as `share` does.
   */
  unshare: (
    conversationId: string,
    credentialId: string,
    options?: ConversationShareOptions,
  ) => Promise<ConversationMutationResult>
  /**
   * One page of the grants on one of the caller's conversations, oldest first
   * (`conversation.shares`). `pageSize` is a whole number from 1 through the
   * published page size (`sharePage.pageSize`). The first page names no
   * cursor. A later page echoes the cursor the previous page returned, and is
   * the grants after that one. The answer's cursor is present when further
   * grants remain, and names that page's last grant. Every page names the
   * catalogue revision (`changeRevision`) it was read at. A conversation holds
   * at most `sharePage.grants`. An answer with more grants than the page size
   * this call sent is refused, the same as any other answer the client will
   * not read.
   * @throws TypeError before anything is sent for a malformed conversation ID,
   * a page size outside that range, or a cursor whose credential or time is
   * not one the schema takes.
   */
  shares: (
    conversationId: string,
    options: { pageSize: number; cursor?: ConversationSharesCursor },
  ) => Promise<ConversationSharesResult>
  /** Read the owner's registered webhook checkpoint. Optional source Head follows
   * the native snapshot as a separate, non-atomic observation; compare the whole
   * scope before comparing positions. Omitted/false performs no source I/O.
   * Its requestId is available only while frozen and is the server-issued reset
   * identity; a scope in this result grants no receiver/read/send authority.
   */
  webhookCursor: (
    conversationId: string,
    credentialId: string,
    options?: Omit<ConversationWebhookCursorParams, "conversationId" | "credentialId">,
  ) => Promise<ConversationWebhookCursorResult>
  /** Select an observed incarnation for one frozen server-issued capture.
   * Explicit retries use that same requestId and receive the original receipt;
   * they do not rewind again. Fresh server authorization applies to every call.
   * The result is not a current-status or resumed-delivery promise.
   */
  resetWebhookCursor: (
    conversationId: string,
    credentialId: string,
    requestId: string,
  ) => Promise<ConversationWebhookResetResult>
}

const utf8 = new TextEncoder()
/** The expected revision a share or revoke sends, when it names one: a whole number the schema takes. */
function expectedRevision(options: ConversationShareOptions): {
  expectedPolicyRevision?: number
} {
  const expected = options.expectedPolicyRevision
  if (expected === undefined) return {}
  if (
    !Number.isInteger(expected) ||
    expected < minExpectedPolicyRevision ||
    expected > maxPolicyRevision
  )
    throw new TypeError(
      "Expected policy revision must be a whole number from 0 to 2^53 - 1",
    )
  return { expectedPolicyRevision: expected }
}
/** The page size `conversation.shares` sends: a whole number the schema takes. */
function sharePageSize(pageSize: number): number {
  if (!Number.isInteger(pageSize) || pageSize < 1 || pageSize > bounds.maxSharePage)
    throw new TypeError(
      `Page size must be a whole number from 1 to ${bounds.maxSharePage}`,
    )
  return pageSize
}

/** The cursor a later shares page echoes, copied so the caller cannot change it after. */
function shareCursor(cursor: ConversationSharesCursor | undefined): {
  cursor?: ConversationSharesCursor
} {
  if (cursor === undefined) return {}
  boundedText(cursor.credentialId, "Credential ID", 256)
  if (!Number.isSafeInteger(cursor.grantedAtMs) || cursor.grantedAtMs < 0)
    throw new TypeError("Cursor time must be a whole number from 0 to 2^53 - 1")
  return {
    cursor: { credentialId: cursor.credentialId, grantedAtMs: cursor.grantedAtMs },
  }
}

function boundedText(value: string, name: string, maxBytes: number): string {
  if (
    typeof value !== "string" ||
    !value.trim() ||
    utf8.encode(value).byteLength > maxBytes
  )
    throw new TypeError(`${name} must contain 1-${maxBytes} UTF-8 bytes`)
  return value
}
function observeOwner(owner: { kind: string; id: string }): {
  kind: "person" | "group"
  id: string
} {
  if (owner.kind !== "person" && owner.kind !== "group")
    throw new TypeError("Invalid conversation observe cursor")
  return {
    kind: owner.kind,
    id: boundedText(owner.id, "Owner", bounds.maxPrincipalIdBytes),
  }
}

function observeDecimal(value: string): string {
  if (!decimal(value)) throw new TypeError("Invalid observation cursor")
  return value
}
function validConversationId(value: string): string {
  if (typeof value !== "string" || !conversationIdPattern.test(value))
    throw new TypeError("Conversation ID must be a canonical lowercase UUID")
  return value
}

/** Complete logical message intent before create/admission starts. */
export type SubmissionInput = {
  readonly expectedAskId?: string
  readonly returnsAsk?: true
  readonly voiceGrantId?: string
  readonly expectedSelection?: Readonly<ConversationExpectedSelection>
  readonly conversationId: string
  readonly executionId: string
  readonly requestId: string
  readonly mode: "queued" | "steering"
  readonly text: string
  readonly attachments?: readonly ImageAttachment[]
  readonly files?: readonly LinkedFile[]
  readonly uploads?: readonly UploadedFileAttachment[]
  /**
   * The person said it aloud and it was transcribed. The gateway keeps it on
   * the turn's origin record as this client's claim; nothing else changes.
   */
  readonly spoken?: boolean
  readonly artifact?: ConversationArtifactReference
}
declare const preparedSubmission: unique symbol
/** Process-local immutable message and its captured control target. */
export type PreparedSubmission = Omit<
  SubmissionInput,
  "attachments" | "files" | "uploads"
> & {
  readonly attachments: readonly Readonly<ImageAttachment>[]
  readonly files: readonly Readonly<LinkedFile>[]
  readonly uploads: readonly Readonly<UploadedFileAttachment>[]
  readonly target: ExecutionTarget
  readonly [preparedSubmission]: true
}
const preparedValues = new WeakSet<PreparedSubmission>()

/** Validate and copy one complete message; no external effect runs here. */
export function prepareSubmission(input: SubmissionInput): PreparedSubmission {
  const { conversationId, text, mode } = input
  const attachments = input.attachments ?? []
  const linked = input.files ?? []
  const inputUploads = input.uploads ?? []
  validConversationId(conversationId)
  if (mode !== "queued" && mode !== "steering")
    throw new TypeError("Invalid submission mode")
  const executionId = boundedText(input.executionId, "Execution ID", 256)
  const requestId = boundedText(input.requestId, "Request ID", 256)
  // Capture into owned plain arrays, not caller slice/map/iterator results.
  // Bounds cap the copy before any entry is retained; final validation remains
  // with the published attachment validators (PS19).
  const imageCount = Array.isArray(attachments) ? attachments.length : NaN
  const fileCount = Array.isArray(linked) ? linked.length : NaN
  if (
    !Number.isSafeInteger(imageCount) ||
    imageCount < 0 ||
    imageCount > bounds.maxMessageImages
  )
    throw new TypeError("Invalid message attachments: too many images or not a list")
  if (
    !Number.isSafeInteger(fileCount) ||
    fileCount < 0 ||
    fileCount > bounds.maxMessageFiles
  )
    throw new TypeError("Invalid message files: too many files or not a list")
  if (
    !Array.isArray(inputUploads) ||
    inputUploads.length + fileCount > bounds.maxMessageFiles
  )
    throw new TypeError("Invalid message uploads: too many files")
  const uploads: Readonly<UploadedFileAttachment>[] = []
  for (let index = 0; index < inputUploads.length; index++) {
    const item = inputUploads[index]
    uploads.push(
      item && typeof item === "object" && !Array.isArray(item)
        ? Object.freeze({ ...item })
        : item,
    )
  }
  const uploadProblem = uploadedFilesProblem(uploads)
  if (uploadProblem) throw new TypeError(`Invalid message uploads: ${uploadProblem}`)
  const images: Readonly<ImageAttachment>[] = []
  const files: Readonly<LinkedFile>[] = []
  for (let index = 0; index < imageCount; index++) {
    const item = attachments[index]
    images.push(
      item && typeof item === "object" && !Array.isArray(item)
        ? Object.freeze({ ...item })
        : item,
    )
  }
  for (let index = 0; index < fileCount; index++) {
    const item = linked[index]
    files.push(
      item && typeof item === "object" && !Array.isArray(item)
        ? Object.freeze({ ...item })
        : item,
    )
  }
  const problem = imageAttachmentsProblem(images)
  if (problem) throw new TypeError(`Invalid message attachments: ${problem}`)
  const filesProblem = linkedFilesProblem(files)
  if (filesProblem) throw new TypeError(`Invalid message files: ${filesProblem}`)
  // The copied payload decides whether text may be blank, not a changing source.
  if (images.length === 0 && files.length === 0 && uploads.length === 0)
    boundedText(text, "Message", 8192)
  else if (typeof text !== "string" || utf8.encode(text).byteLength > 8192)
    throw new TypeError("Message must contain at most 8192 UTF-8 bytes")
  const expectedAskId = input.expectedAskId
  if (expectedAskId !== undefined && !validOwnerAskId(expectedAskId))
    throw new TypeError("Invalid expected ask ID")
  if (
    input.returnsAsk !== undefined &&
    (input.returnsAsk !== true || expectedAskId === undefined)
  )
    throw new TypeError("Only an answer to an expected ask can send it back")
  const expectedSelection = input.expectedSelection
  const expected =
    expectedSelection === undefined ? undefined : Object.freeze({ ...expectedSelection })
  if (expected && !fitsProductShape(expected, "ConversationExpectedSelection"))
    throw new TypeError("Invalid expected conversation selection")
  const prepared = Object.freeze({
    ...(expectedAskId === undefined ? {} : { expectedAskId }),
    ...(input.returnsAsk === true ? { returnsAsk: true as const } : {}),
    ...(input.voiceGrantId === undefined ? {} : { voiceGrantId: input.voiceGrantId }),
    ...(expected ? { expectedSelection: expected } : {}),
    conversationId,
    executionId,
    requestId,
    mode,
    text,
    attachments: Object.freeze(images),
    files: Object.freeze(files),
    uploads: Object.freeze(uploads),
    ...(input.spoken === true ? { spoken: true } : {}),
    ...(input.artifact ? { artifact: Object.freeze({ ...input.artifact }) } : {}),
    target: issueExecutionTarget(conversationId, executionId),
  }) as PreparedSubmission
  preparedValues.add(prepared)
  return prepared
}

/** Check a prepared value before a substitute or transport consumes it. */
export function preparedSubmissionFields(
  prepared: PreparedSubmission,
): PreparedSubmission {
  if (!preparedValues.has(prepared))
    throw new TypeError("Use an original prepared submission")
  return prepared
}

function record(value: unknown): Record<string, unknown> | null {
  return typeof value === "object" && value !== null
    ? (value as Record<string, unknown>)
    : null
}

function field(value: Record<string, unknown>, name: string): unknown {
  return Object.hasOwn(value, name) ? value[name] : undefined
}

function rememberedRules(
  value: unknown,
  requestId: string,
): ConversationPermissionRulesResult {
  const body = record(value)
  const rules = body && field(body, "rules")
  if (!body || field(body, "requestId") !== requestId || !Array.isArray(rules))
    throw new TypeError("Invalid permission rules")
  return {
    requestId,
    rules: rules.map((rule) => {
      const row = record(rule)
      const effect = row && field(row, "effect")
      const source = row && field(row, "source")
      const site = row && field(row, "site")
      if (
        !row ||
        typeof field(row, "id") !== "string" ||
        typeof field(row, "revision") !== "string" ||
        typeof field(row, "workspace") !== "string" ||
        typeof source !== "string" ||
        typeof field(row, "tool") !== "string" ||
        (site !== undefined && typeof site !== "string") ||
        (effect !== "allow" && effect !== "deny")
      )
        throw new TypeError("Invalid permission rule")
      const listed: PermissionRule = {
        id: field(row, "id") as string,
        revision: field(row, "revision") as string,
        workspace: field(row, "workspace") as string,
        source: source as PermissionRule["source"],
        tool: field(row, "tool") as string,
        ...(typeof site === "string" ? { site } : {}),
        effect,
      }
      return listed
    }),
  }
}

function revokedRule(
  value: unknown,
  requestId: string,
): ConversationRevokePermissionRuleResult {
  const body = record(value)
  const applied = body && field(body, "applied")
  if (!body || field(body, "requestId") !== requestId || typeof applied !== "boolean")
    throw new TypeError("Invalid permission rule revocation")
  return { requestId, applied }
}

export function createConversationApi(
  port: RpcRequester,
  newId: () => string,
): ConversationApi {
  const session = checkedRequests(port)
  function mutate<T>(
    method: string,
    params: { conversationId: string; requestId: string; executionId?: string } & Record<
      string,
      | string
      | readonly string[]
      | readonly ImageAttachment[]
      | readonly LinkedFile[]
      | readonly UploadedFileAttachment[]
      | readonly QuestionChoice[]
      | readonly ConversationQuestionChoice[]
      | ConversationToolPolicy
      | ConversationArtifactReference
      | Readonly<ConversationExpectedSelection>
      | number
      | boolean
      | null
      | undefined
    >,
    validate: (value: unknown) => T,
    retryable = true,
    permissionAnswer = false,
    deadline?: RequestDeadline,
  ): Promise<T> {
    const command = Object.freeze({ ...params })
    const perform = async (): Promise<T> => {
      try {
        return validate(
          await (deadline === undefined
            ? session.request(method, command)
            : session.request(method, command, deadline)),
        )
      } catch (cause) {
        if (!retryable) {
          throw new NessaConversationControlError(
            command.conversationId,
            command.requestId,
            command.executionId,
            cause,
            permissionAnswer,
            method === ProductMethod.ConversationSetModel ||
              method === ProductMethod.ConversationSwitchAgent,
          )
        }
        throw new NessaConversationMutationError(
          command.conversationId,
          command.requestId,
          command.executionId,
          cause,
          perform,
          command.expectedAskId !== undefined,
        )
      }
    }
    return perform()
  }
  function action(
    method: string,
    conversationId: string,
    fields: Record<string, string | boolean>,
    options: ConversationActionOptions = {},
    permissionAnswer = false,
    deadline?: RequestDeadline,
  ) {
    validConversationId(conversationId)
    const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
    for (const [name, value] of Object.entries(fields))
      if (typeof value === "string")
        boundedText(value, name, name === "reason" ? 1024 : 256)
    return mutate(
      method,
      { conversationId, requestId, ...fields },
      (value) => conversationMutation(value, requestId),
      false,
      permissionAnswer,
      deadline,
    )
  }
  /**
   * The whole of what one listed review or question shows, read range by
   * range from its live owner with `method`, `key` naming it, each range held
   * to the one asked; parsed only once whole and UTF-8.
   */
  async function readWhole(
    method: string,
    conversationId: string,
    key: { review: string } | { question: string },
    shape: ProductShapeName,
    signal?: AbortSignal,
  ): Promise<unknown> {
    validConversationId(conversationId)
    if (!reviewKeyPattern.test(Object.values(key)[0] as string))
      throw new TypeError("Use a key from a view")
    const maxBytes = bounds.maxReviewRangeBytes
    const parts: Uint8Array[] = []
    let offset = 0
    let totalBytes: number | undefined
    do {
      signal?.throwIfAborted()
      const range = permissionReviewRange(
        await session.request(method, { conversationId, ...key, offset, maxBytes }),
        offset,
        maxBytes,
        totalBytes,
      )
      totalBytes = range.totalBytes
      parts.push(range.bytes)
      offset += range.bytes.byteLength
    } while (offset < totalBytes)
    const whole = new Uint8Array(offset)
    let at = 0
    for (const part of parts) {
      whole.set(part, at)
      at += part.byteLength
    }
    return checkedShape(
      method,
      JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(whole)),
      shape,
    )
  }
  async function transcriptPage(
    id: string,
    method:
      | typeof ProductMethod.ConversationReadTranscript
      | typeof ProductMethod.ConversationSearchTranscript,
    options:
      | Omit<ConversationReadTranscriptParams, "conversationId">
      | Omit<ConversationSearchTranscriptParams, "conversationId">,
  ) {
    const params = { ...options, conversationId: validConversationId(id) }
    checkedShape(
      method,
      params,
      method === ProductMethod.ConversationReadTranscript
        ? "ConversationReadTranscriptParams"
        : "ConversationSearchTranscriptParams",
    )
    const page = checkedShape(
      method,
      await session.request(method, params),
      "TranscriptPage",
    ) as TranscriptPage
    if (
      page.conversationId !== id ||
      (options.before !== undefined &&
        page.next !== undefined &&
        page.next >= options.before)
    )
      throw new Error("Mismatched transcript page")
    return page
  }
  return {
    whoami: async (id) => {
      const method = ProductMethod.ConversationWhoami
      const result = checkedShape(
        method,
        await session.request(method, { conversationId: validConversationId(id) }),
        "SessionIdentity",
      ) as SessionIdentity
      if (result.conversationId !== id) throw new Error("Mismatched session identity")
      return result
    },
    readTranscript: (id, options = {}) =>
      transcriptPage(id, ProductMethod.ConversationReadTranscript, options),
    searchTranscript: (id, options) =>
      transcriptPage(id, ProductMethod.ConversationSearchTranscript, options),
    readAttachment: async (id, options) => {
      const method = ProductMethod.ConversationReadAttachment
      const params = { ...options, conversationId: validConversationId(id) }
      checkedShape(method, params, "ConversationReadAttachmentParams")
      const range = checkedShape(
        method,
        await session.request(method, params),
        "TranscriptAttachmentRange",
      ) as TranscriptAttachmentRange
      if (
        range.attachmentId !== params.attachmentId ||
        range.offset !== (params.offset ?? 0) ||
        (range.nextOffset !== undefined &&
          (range.nextOffset <= range.offset || range.nextOffset >= range.size))
      )
        throw new Error("Mismatched attachment range")
      return range
    },
    create: (options = {}) => {
      const id = validConversationId(options.conversationId ?? newId())
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      // An agent name the gateway does not know is the gateway's to refuse, and
      // it already refuses one: an unparseable name becomes `RequestedAgent::
      // Unknown`, which is `invalid_request` on the wire and so arrives here as
      // a `NessaConversationMutationError` with `uncertain` false and a working
      // `retry()`, like every other pre-admission refusal. Bounding the name
      // here instead sorted the blank and the over-long out of that answer and
      // into a bare `TypeError` thrown before `mutate` is even entered: no
      // `uncertain`, no `retry()`, no reason — and thrown for a value that is
      // usually remembered rather than typed, which made one bad remembered
      // name fail the launch. One refuser, one shape of refusal.
      const agent = options.agent === undefined ? {} : { agent: options.agent }
      const model = options.model === undefined ? {} : { model: options.model }
      const approvalMode =
        options.approvalMode === undefined ? {} : { approvalMode: options.approvalMode }
      const environment =
        options.environment === undefined ? {} : { environment: options.environment }
      const channelId =
        options.channelId === undefined ? {} : { channelId: options.channelId }
      return mutate(
        ProductMethod.ConversationCreate,
        {
          conversationId: id,
          requestId,
          ...agent,
          ...model,
          ...approvalMode,
          ...environment,
          ...channelId,
        },
        (value) => conversationId(value, id),
        true,
        false,
        options.channelId !== undefined || options.environment === "boat:thread"
          ? { atLeastMs: conversationWorkspaceTimeoutMs }
          : undefined,
      )
    },
    setModel: (id, model, options = {}) => {
      validConversationId(id)
      boundedText(model, "Model", 256)
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      return mutate(
        ProductMethod.ConversationSetModel,
        {
          conversationId: id,
          requestId,
          model,
          ...(options.agent === undefined
            ? {}
            : { agent: boundedText(options.agent, "Agent", 32) }),
        },
        (value) => conversationModel(value, requestId, model),
        false,
      )
    },
    switchAgent: (id, agent, model, options = {}) => {
      validConversationId(id)
      boundedText(model, "Model", 256)
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      // The agent name is the gateway's to refuse, as for `create`.
      return mutate(
        ProductMethod.ConversationSwitchAgent,
        { conversationId: id, requestId, agent, model },
        (value) => conversationSwitch(value, requestId),
        false,
      )
    },
    startFresh: (id, options = {}) => {
      validConversationId(id)
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      return mutate(
        ProductMethod.ConversationStartFresh,
        { conversationId: id, requestId },
        (value) => conversationMutation(value, requestId),
        false,
      )
    },
    fork: (source, options = {}) => {
      validConversationId(source)
      const id = validConversationId(options.conversationId ?? newId())
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      return mutate(
        ProductMethod.ConversationFork,
        { conversationId: id, requestId, sourceConversationId: source },
        (value) => conversationId(value, id),
      )
    },
    setApprovalMode: (id, mode, options = {}) => {
      validConversationId(id)
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      return mutate(
        ProductMethod.ConversationSetApprovalMode,
        { conversationId: id, requestId, mode },
        (value) => conversationApprovalMode(value, requestId, mode),
        false,
      )
    },
    setUsageLimitAutoContinue: async (enabled, options = {}) => {
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      return conversationUsageLimitAutoContinue(
        await session.request(ProductMethod.ConversationSetUsageLimitAutoContinue, {
          requestId,
          enabled,
        }),
        requestId,
        enabled,
      )
    },
    list: async (options = {}) =>
      conversationList(
        await session.request(
          ProductMethod.ConversationList,
          options.archived === undefined ? {} : { archived: options.archived },
        ),
        options.archived ?? false,
      ),
    observe: async (options = {}) => {
      const cursor =
        options.cursor === undefined
          ? {}
          : {
              cursor: {
                incarnation: boundedText(
                  options.cursor.incarnation,
                  "Incarnation",
                  bounds.maxSyncIdBytes,
                ),
                boundary: observeDecimal(options.cursor.boundary),
                creation: observeDecimal(options.cursor.creation),
                id: validConversationId(options.cursor.id),
                ...(options.cursor.owner === undefined
                  ? {}
                  : { owner: observeOwner(options.cursor.owner) }),
              },
            }
      return conversationObserve(
        await session.request(ProductMethod.ConversationObserve, {
          ...(options.archived === undefined ? {} : { archived: options.archived }),
          ...cursor,
        }),
        options.archived ?? false,
      )
    },
    read: async (id) =>
      conversationView(
        await session.request(ProductMethod.ConversationRead, {
          conversationId: validConversationId(id),
        }),
        id,
      ),
    readEarlier: async (id, before, after) =>
      conversationEarlier(
        await session.request(ProductMethod.ConversationReadEarlier, {
          conversationId: validConversationId(id),
          ...(typeof before === "number" ? { beforeTurn: before } : { before }),
          ...(after === undefined
            ? {}
            : typeof after === "number"
              ? { fromTurn: after }
              : { after }),
        }),
        id,
      ),
    prepare: (conversationId, text, attachments, files, options = {}) =>
      prepareSubmission({
        conversationId,
        text,
        attachments,
        files,
        uploads: options.uploads,
        expectedAskId: options.expectedAskId,
        ...(options.returnsAsk === true ? { returnsAsk: true as const } : {}),
        ...(options.voiceGrantId === undefined
          ? {}
          : { voiceGrantId: options.voiceGrantId }),
        expectedSelection: options.expectedSelection,
        ...(options.spoken === true ? { spoken: true } : {}),
        mode: options.mode ?? "queued",
        executionId: options.executionId ?? newId(),
        requestId: options.requestId ?? newId(),
      }),
    submit: (prepared, options = {}) => {
      const {
        conversationId,
        executionId,
        requestId,
        text,
        attachments,
        files,
        mode,
        uploads,
        spoken,
        artifact,
        expectedAskId,
        returnsAsk,
        voiceGrantId,
        expectedSelection,
        target,
      } = preparedSubmissionFields(prepared)
      return mutate(
        mode === "steering"
          ? ProductMethod.ConversationSteer
          : ProductMethod.ConversationSend,
        {
          conversationId,
          executionId,
          requestId,
          text,
          attachments,
          files,
          ...(uploads.length ? { uploads } : {}),
          ...(spoken ? { spoken: true } : {}),
          ...(artifact ? { artifact } : {}),
          ...(expectedAskId === undefined ? {} : { expectedAskId }),
          ...(returnsAsk === true ? { returnsAsk: true } : {}),
          ...(voiceGrantId === undefined ? {} : { voiceGrantId }),
          ...(expectedSelection ? { expectedSelection } : {}),
        },
        (value) =>
          Object.freeze({
            ...conversationReceipt(value, executionId),
            conversationId,
            requestId,
            target,
          }),
        true,
        false,
        options.waitsOnWorkspace === true
          ? { atLeastMs: conversationWorkspaceTimeoutMs }
          : undefined,
      )
    },
    message: (id, text, delivery, options = {}) => {
      validConversationId(id)
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      boundedText(text, "Note", 8192)
      if (delivery !== "record_only" && delivery !== "next_turn")
        throw new TypeError("Note delivery must be record_only or next_turn")
      return mutate(
        ProductMethod.ConversationMessage,
        { conversationId: id, requestId, text, delivery },
        (value) => conversationMessageReceipt(value, requestId),
      )
    },
    messageStatus: async (id, requestId) =>
      conversationMessageStatus(
        await session.request(ProductMethod.ConversationMessageStatus, {
          conversationId: validConversationId(id),
          requestId: boundedText(requestId, "Request ID", 256),
        }),
        requestId,
      ),
    remove: (target, options) => {
      const { conversationId, executionId } = executionFields(target)
      return action(
        ProductMethod.ConversationRemove,
        conversationId,
        { executionId },
        options,
      )
    },
    reorder: async (id, executionIds, options = {}) => {
      validConversationId(id)
      if (
        executionIds.length > 64 ||
        new Set(executionIds).size !== executionIds.length ||
        executionIds.some(
          (value) =>
            typeof value !== "string" ||
            !value.trim() ||
            utf8.encode(value).byteLength > 256,
        )
      ) {
        throw new TypeError("Queue order requires at most 64 unique execution IDs")
      }
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      return mutate(
        ProductMethod.ConversationReorder,
        { conversationId: id, requestId, executionIds: Object.freeze([...executionIds]) },
        (value) => conversationReorder(value, requestId),
        false,
      )
    },
    answerQuestion: (target, choices, options = {}) => {
      const capturedChoices = captureQuestionChoices(choices)
      const {
        conversationId: id,
        question,
        executionId,
        questionId,
      } = questionFields(target, capturedChoices)
      validConversationId(id)
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      return mutate(
        ProductMethod.ConversationAnswerQuestion,
        {
          conversationId: id,
          requestId,
          executionId,
          question,
          questionId,
          choices: capturedChoices,
        },
        (value) => conversationMutation(value, requestId),
        false,
      )
    },
    answer: (target, optionId, options) => {
      const { conversationId, review, executionId, permissionId } = permissionFields(
        target,
        optionId,
      )
      return action(
        ProductMethod.ConversationAnswer,
        conversationId,
        { executionId, review, permissionId, optionId },
        options,
        true,
      )
    },
    permissionReview: async (conversationId, review, options = {}) => {
      const shown = conversationPermission(
        await readWhole(
          ProductMethod.ConversationPermissionReview,
          conversationId,
          { review },
          "ConversationPermission",
          options.signal,
        ),
      )
      if (shown.review !== review) throw new Error("Review response is another review")
      return shown
    },
    questionReview: async (conversationId, question, options = {}) => {
      const shown = conversationQuestion(
        await readWhole(
          ProductMethod.ConversationQuestionReview,
          conversationId,
          { question },
          "ConversationQuestion",
          options.signal,
        ),
      )
      if (shown.question !== question)
        throw new Error("Question response is another question")
      return shown
    },
    cancel: (target, reason, options) => {
      const { conversationId, review, executionId, permissionId } =
        permissionFields(target)
      return action(
        ProductMethod.ConversationCancel,
        conversationId,
        { executionId, review, permissionId, reason },
        options,
      )
    },
    close: (id, options) => action(ProductMethod.ConversationClose, id, {}, options),
    stop: (target, options = {}) => {
      const { conversationId: id, executionId } = executionFields(target)
      validConversationId(id)
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      boundedText(executionId, "Execution ID", 256)
      return mutate(
        ProductMethod.ConversationStop,
        { conversationId: id, requestId, executionId },
        (value) => conversationCommandReceipt(value, requestId),
        false,
      )
    },
    permissionRules: async (options = {}) => {
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      return rememberedRules(
        await session.request(ProductMethod.ConversationPermissionRules, { requestId }),
        requestId,
      )
    },
    revokePermissionRule: async (ruleId, options = {}) => {
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      boundedText(ruleId, "Rule ID", 256)
      return revokedRule(
        await session.request(ProductMethod.ConversationRevokePermissionRule, {
          requestId,
          ruleId,
        }),
        requestId,
      )
    },
    archive: (id, options) => action(ProductMethod.ConversationArchive, id, {}, options),
    unarchive: (id, options) =>
      action(ProductMethod.ConversationUnarchive, id, {}, options),
    // Not through `action`: its text bound is not a title's, and the gateway
    // owns what a title may be.
    rename: (id, title, options = {}) => {
      validConversationId(id)
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      return mutate(
        ProductMethod.ConversationRename,
        { conversationId: id, requestId, title },
        (value) => conversationMutation(value, requestId),
        false,
      )
    },
    unpublish: (id, artifactId, options = {}) => {
      validConversationId(id)
      if (!/^[0-9a-f]{32}$/.test(artifactId))
        throw new TypeError("Artifact ID must be 32 lowercase hexadecimal digits")
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      return mutate(
        ProductMethod.ArtifactUnpublish,
        { conversationId: id, requestId, artifactId },
        (value) => conversationMutation(value, requestId),
        false,
      )
    },
    decisions: async (id) =>
      conversationDecisions(
        await session.request(ProductMethod.ConversationDecisions, {
          conversationId: validConversationId(id),
        }),
      ),
    decisionSettings: async () =>
      decisionSettings(
        await session.request(ProductMethod.ConversationDecisionSettings, {}),
      ),
    setDecisionSettings: async (settings) => {
      if (!fitsProductShape(settings, "DecisionSettings"))
        throw new TypeError("Invalid decision settings")
      return decisionSettings(
        await session.request(
          ProductMethod.ConversationSetDecisionSettings,
          decisionSettings(settings),
        ),
      )
    },
    pauseAutoPick: async (id, askId, paused) => {
      if (!validOwnerAskId(askId)) throw new Error("Invalid ask ID")
      const answer = await session.request(ProductMethod.ConversationPauseAutoPick, {
        conversationId: validConversationId(id),
        askId,
        paused,
      })
      return pauseAutoPickApplied(answer)
    },
    explainDecision: async (askId, reason, conversationId) => {
      if (!validOwnerAskId(askId)) throw new Error("Invalid ask ID")
      const trimmed = reason.trim()
      if (!trimmed) throw new Error("Reason cannot be empty")
      const params: { askId: string; reason: string; conversationId?: string } = {
        askId,
        reason: trimmed,
      }
      if (conversationId !== undefined) {
        params.conversationId = validConversationId(conversationId)
      }
      if (!fitsProductShape(params, "DecisionExplainParams"))
        throw new TypeError("Invalid decision explain params")
      return decisionExplain(await session.request(ProductMethod.DecisionExplain, params))
    },
    decisionLog: async (options = {}) => {
      const params: { projectId?: string; cursor?: string; limit?: number } = {}
      if (options.projectId !== undefined) params.projectId = options.projectId
      if (options.cursor !== undefined) params.cursor = options.cursor
      if (options.limit !== undefined) params.limit = options.limit
      if (!fitsProductShape(params, "DecisionLogParams"))
        throw new TypeError("Invalid decision log params")
      return decisionLog(await session.request(ProductMethod.DecisionLog, params))
    },
    decisionOverview: async (projectId) => {
      const params: { projectId?: string } = {}
      if (projectId !== undefined) params.projectId = projectId
      if (!fitsProductShape(params, "DecisionOverviewParams"))
        throw new TypeError("Invalid decision overview params")
      return decisionOverview(
        await session.request(ProductMethod.DecisionOverview, params),
      )
    },
    projectRules: async (projectId, options = {}) => {
      const params: ProjectRulesParams = {
        projectId,
        ...(options.ruleId === undefined ? {} : { ruleId: options.ruleId }),
        ...(options.includeHistory === undefined
          ? {}
          : { includeHistory: options.includeHistory }),
        ...(options.includeInactive === undefined
          ? {}
          : { includeInactive: options.includeInactive }),
      }
      if (!fitsProductShape(params, "ProjectRulesParams"))
        throw new TypeError("Invalid project rules params")
      return projectRules(await session.request(ProductMethod.ProjectRules, params))
    },
    changeRule: async (input) => {
      const params: RuleChangeParams = {
        ...input,
        ...(input.text === undefined ? {} : { text: input.text.trim() }),
      }
      if (!fitsProductShape(params, "RuleChangeParams"))
        throw new TypeError("Invalid rule change params")
      return ruleChange(await session.request(ProductMethod.RuleChange, params))
    },
    setDecisionHelper: async (params) => {
      if (!fitsProductShape(params, "DecisionSetHelperParams"))
        throw new TypeError("Invalid decision setHelper params")
      return decisionSetHelper(
        await session.request(ProductMethod.DecisionSetHelper, params),
      )
    },
    decisionHelperQueue: async (projectId) => {
      const params = projectId === undefined ? {} : { projectId }
      if (!fitsProductShape(params, "DecisionHelperQueueParams"))
        throw new TypeError("Invalid decision helperQueue params")
      return decisionHelperQueue(
        await session.request(ProductMethod.DecisionHelperQueue, params),
      )
    },
    showDecisionAnyway: async (convId, askId) => {
      const params = { conversationId: convId, askId }
      if (!fitsProductShape(params, "DecisionShowAnywayParams"))
        throw new TypeError("Invalid decision showAnyway params")
      return decisionShowAnyway(
        await session.request(ProductMethod.DecisionShowAnyway, params),
      )
    },
    forgetDecisionNote: async (noteId) => {
      const params = { noteId }
      if (!fitsProductShape(params, "DecisionForgetNoteParams"))
        throw new TypeError("Invalid decision forgetNote params")
      return decisionForgetNote(
        await session.request(ProductMethod.DecisionForgetNote, params),
      )
    },
    delete: (id, { deleteArtifacts, ...options } = {}) =>
      action(
        ProductMethod.ConversationDelete,
        id,
        deleteArtifacts === undefined ? {} : { deleteArtifacts },
        options,
        false,
        { atLeastMs: conversationDeleteTimeoutMs },
      ),
    share: (id, credentialId, capabilities, policy, options = {}) => {
      validConversationId(id)
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      boundedText(credentialId, "Credential ID", 256)
      // Copied, so a caller changing its policy or the set between a failure
      // and its retry cannot send another grant under the same request ID.
      const frozen =
        policy === undefined
          ? undefined
          : (JSON.parse(JSON.stringify(policy)) as ConversationToolPolicy)
      const granted = [...capabilities]
      return mutate(
        ProductMethod.ConversationShare,
        {
          conversationId: id,
          requestId,
          credentialId,
          capabilities: granted,
          ...(frozen === undefined ? {} : { policy: frozen }),
          ...expectedRevision(options),
        },
        (value) => conversationShareResult(value, requestId),
      )
    },
    unshare: (id, credentialId, options = {}) => {
      validConversationId(id)
      const requestId = boundedText(options.requestId ?? newId(), "Request ID", 256)
      boundedText(credentialId, "Credential ID", 256)
      return mutate(
        ProductMethod.ConversationUnshare,
        { conversationId: id, requestId, credentialId, ...expectedRevision(options) },
        (value) => conversationMutation(value, requestId),
      )
    },
    webhookCursor: async (id, credentialId, options = {}) => {
      validConversationId(id)
      boundedText(credentialId, "Credential ID", 256)
      const includeSourceHead = options.includeSourceHead
      if (includeSourceHead !== undefined && typeof includeSourceHead !== "boolean")
        throw new TypeError("includeSourceHead must be boolean")
      const params = {
        conversationId: id,
        credentialId,
        ...(includeSourceHead === undefined ? {} : { includeSourceHead }),
      }
      const value = includeSourceHead
        ? await session.request(ProductMethod.ConversationWebhookCursor, params, {
            atLeastMs: passiveReadTiming.minRequestTimeoutMs,
          })
        : await session.request(ProductMethod.ConversationWebhookCursor, params)
      return webhookCursorResult(value, id, includeSourceHead === true)
    },
    resetWebhookCursor: (id, credentialId, requestId) => {
      validConversationId(id)
      boundedText(credentialId, "Credential ID", 256)
      if (typeof requestId !== "string" || !conversationIdPattern.test(requestId))
        throw new TypeError("Reset request ID must be the server-issued canonical UUID")
      return mutate(
        ProductMethod.ConversationWebhookReset,
        { conversationId: id, credentialId, requestId },
        (value) => webhookResetResult(value, id, requestId),
      )
    },
    shares: async (id, options) => {
      const pageSize = sharePageSize(options.pageSize)
      const page = conversationShares(
        await session.request(ProductMethod.ConversationShares, {
          conversationId: validConversationId(id),
          pageSize,
          ...shareCursor(options.cursor),
        }),
      )
      // The schema allows up to the published page size. This call asked for
      // `pageSize`, and an answer past that is not the page it asked for.
      if (page.items.length > pageSize)
        throw new Error("Invalid conversation shares page")
      return page
    },
  }
}

function webhookCursorResult(
  value: unknown,
  conversation: string,
  includeSourceHead: boolean,
): ConversationWebhookCursorResult {
  const item = record(value)
  if (
    !item ||
    (item.observedSourceHead !== undefined) !== includeSourceHead ||
    !validRecordScope(item.scope) ||
    item.scope.stream !== conversation ||
    (item.resetRequired ? item.requestId === null : item.requestId !== null)
  ) {
    throw new TypeError("Invalid registered webhook checkpoint")
  }
  if (includeSourceHead) {
    const head = recordHead(item.observedSourceHead)
    if (
      head.scope.stream !== conversation ||
      head.scope.receiver !== item.scope.receiver ||
      head.scope.accessEpoch !== item.scope.accessEpoch
    )
      throw new TypeError("Invalid registered webhook source selector")
  }
  return item as unknown as ConversationWebhookCursorResult
}
function webhookResetResult(
  value: unknown,
  conversation: string,
  requestId: string,
): ConversationWebhookResetResult {
  const item = record(value)
  if (
    !item ||
    item.requestId !== requestId ||
    item.receiptId === requestId ||
    !validRecordScope(item.scope) ||
    item.scope.stream !== conversation ||
    item.position !== "0"
  ) {
    throw new TypeError("Invalid observed-incarnation reset receipt")
  }
  return item as unknown as ConversationWebhookResetResult
}
