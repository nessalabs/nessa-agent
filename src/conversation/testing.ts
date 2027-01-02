export {
  attachFiles,
  bindConversation,
  closeConversation,
  closeTab,
  controlConversation,
  openConversation,
  readStarted,
  followConversation,
  unfollowConversation,
  removeFile,
  sendDraft,
  setActive,
  setDraft,
  stageAttachment,
  uploadChanged,
  viewReceived,
} from "./adapters/store/slice"
export { scenarioEffects } from "./adapters/scenario/effects"
import {
  ConversationReadFailedError,
  type ConversationEffects,
} from "./application/ports"
import type { ConversationView } from "./application/view"

export {
  AttachmentStagingError,
  ConversationReadFailedError,
  SubmissionRefusedError,
  type ConversationEffects,
  type ConversationFollower,
} from "./application/ports"
export type { ConversationView } from "./application/view"
export { contentText } from "./model"
export { useConversation } from "./ui/use-conversation"
export { fromEditor, toEditor, pastedTextLabel } from "./ui/composer-content"
export {
  type FileAttachment,
  AttachmentResource,
  type AttachmentResourceData,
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
export {
  uploadFailureSummary,
  uploadFailureText,
  worthRetrying,
} from "./application/usecases/upload-failure"

export function followByReading(
  read: (conversationId: string) => Promise<ConversationView>,
): ConversationEffects["follow"] {
  return (conversationId, follower) => {
    let stopped = false
    void Promise.resolve()
      .then(() => read(conversationId))
      .then(
        (view) => {
          if (!stopped) follower.view(view)
        },
        (error: unknown) => {
          if (stopped) return
          follower.failed(
            error instanceof ConversationReadFailedError ? error.reason : "unavailable",
          )
        },
      )
    return () => {
      stopped = true
    }
  }
}
export { createPullChecks } from "./application/pull-checks"
export { textMessagesThrough } from "./adapters/gateway/text-messages"
export { takesImages } from "./model/model-pick"
