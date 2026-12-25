/**
 * Floating-panel conversation projection.
 *
 * application/view + usecases -> pure local submission and server-view mapping;
 *   queries/roster -> the Messages list joined to the open tabs
 * adapters/store -> supervised UI commands and stale-read fences; the gateway's
 *                   conversation list, paired catalogue follows, archive and delete (history.ts)
 * ui -> transcript with sent-image tiles, exact permission choices, queue/stop/retry controls;
 *       the Messages list of every conversation written in; files the agent
 *       published, and referenced images, read back verified (held-files.tsx)
 *
 * A message is text plus image references. Bytes are staged at attach time and
 * a draft file carries its own upload state; `sendDraft` is the one place that
 * declines a draft, always with a reason.
 *
 * The gateway Agent owns work. Local tabs only retain drafts, server identity,
 * and displayed receipts; closing a tab never stops another surface's Agent.
 * application/saved-tabs restores remote references under fresh local names from
 * the existing allocator, fencing retired callbacks (restored-lifetimes tests).
 * attachFiles owns placement identity; resources.ts exposes immutable resource values.
 * queries/attachment-resources owns shared original retention classification
 * and resource-wide preview eviction.
 */
export {
  AGENT_HUES,
  AGENT_ICON_TONE,
  AGENT_SEED,
  questionAnswerReady,
  questionChoices,
  questionChoicesReady,
  questionFieldReady,
  textContent,
  personName,
  UNNAMED_PERSON,
} from "./model"
export { ConversationNotification } from "./ui/conversation-notification"
export { ConversationQueue } from "./ui/conversation-queue"
export { ConversationList } from "./ui/conversation-list"
export { commandErrorCleared } from "./adapters/store/history"
export { Transcript } from "./ui/transcript"
export {
  AgentMarkdown,
  AgentMessageMarkdown,
  agentDocumentImage,
  agentFileRenderers,
  agentMarkdownElements,
} from "./ui/agent-markdown"
export { UsageLimitCard } from "./ui/usage-limit-card"
// A decision an agent asked the person: the panel's and the desktop window's card.
export { OwnerAskCard, OwnerAskScreening } from "./ui/owner-ask-card"
export {
  AccessRequestCard,
  AccessRequestHost,
  isAccessRequest,
} from "./ui/access-request-card"
export type { RaiseOutcome } from "./model/access-approval"
export { forgetChatApprovals } from "./ui/access-approvals"
export { waitsOnPerson } from "./adapters/store/asks"
export { useOwnerAsks } from "./ui/use-owner-asks"
export type { OwnerAskAccessView, OwnerAskView } from "./model/owner-ask"
export { isScreeningAsk, screeningLabel, undoLabels } from "./model/owner-ask"
export { usageLimitOnClientClock } from "./model"
// Files a conversation holds, read back verified and shown: the panel's
// transcripts and the desktop window's alike.
export {
  HeldFilesProvider,
  heldFileFailureText,
  useHeldFile,
  HELD_FILE_NOT_SAVED_TEXT,
  useReadHeldFile,
  useSaveBytes,
  useRetryHeldFile,
  useSaveHeldFile,
  type HeldFileSaving,
} from "./ui/held-files"
// Input reference tiles, also used by desktop metadata placeholders.
export { MessageImages } from "./ui/message-images"
export { PublishedFiles, SaveButton as SavePublishedFile } from "./ui/published-files"
export { heldFileReader } from "./adapters/gateway/held-files"
export { shownNote } from "./adapters/gateway/notes"
// Staging an image into a conversation: every surface that sends one uploads it here.
export {
  stageFile,
  stageImage,
  type UploadingClient,
} from "./adapters/gateway/stage-image"
export { sha256Digest } from "./adapters/browser/sha256"
export { AttachmentStagingError } from "./application/ports"
export { monotonicWallClock } from "./adapters/browser/wall-clock"
export {
  HeldFileReadError,
  type HeldFileReader,
  type HeldFileSaver,
  type UploadChange,
} from "./application/ports"
// Notes left in a conversation, placed and shown: the panel's transcripts and
// the desktop window's alike.
export { TranscriptNote } from "./ui/transcript-note"
export {
  UnreadableOverflowLine,
  UnreadablePartLine,
  UNREADABLE_MORE_SENTENCE,
  UNREADABLE_SENTENCE,
} from "./ui/unreadable-part"
export {
  referencedContent,
  nudgeList,
  nudgeNames,
  wordsAlone,
  historyExtent,
  historyNotices,
  placeNotes,
  placePublished,
  type HistoryExtent,
  type AgentSource,
  type Note,
  type UsageLimitNotice,
  type HeldFile,
  type HeldFileFailure,
  type PublishedFile,
} from "./model"
export { useConversation } from "./ui/use-conversation"

export { composerChips } from "./ui/composer-chips"
export { fromEditor, toEditor, pastedTextLabel } from "./ui/composer-content"

export {
  type FileAttachment,
  AttachmentResource,
  type AttachmentResourceData,
  type ImageReference,
  type MessageContent,
  type OpenedImage,
  STORED_IMAGE_EXTENSION,
  type ImageReferencePart,
  type LinkedFileReferencePart,
  type UploadedFileReference,
  type UploadedFileReferencePart,
  type UploadFailure,
  MAX_ATTACHMENT_BYTES,
  MAX_DRAFT_ATTACHMENT_BYTES,
  MAX_DRAFT_ATTACHMENTS,
  declaredMediaType,
  isImageFile,
  linkablePath,
  linkedFile,
  previewableImage,
  validDraftAttachments,
} from "./model"

// Why an upload failed, in words, and whether to offer a retry. The reasons are
// this vertical's, so the sentences for them are too; the panel says them.
export {
  uploadFailureSummary,
  uploadFailureText,
  worthRetrying,
} from "./application/usecases/upload-failure"

export { ConversationTabMenu, ConversationDetails } from "./ui/conversation-details"
// The approval modes' words, shared by the details sheet and the composer tray.
export type { ApprovalMode, ApprovalModeChoice, ConversationSelection } from "./model"
export { restoreConversations } from "./adapters/store/slice"
export {
  conversationTabSnapshot,
  parseConversationTabSnapshot,
  restoreConversationTabs,
  type SavedConversationTab,
  type SavedConversationTabs,
} from "./application/saved-tabs"

export {
  attachmentResourceUsage,
  type AttachmentResourceUsage,
} from "./application/queries/attachment-resources"

export { ClipboardProvider, SendFailure, useClipboardWrite } from "./ui/send-failure"
