import { Paperclip, Plus } from "lucide-react"
import { AgentNotification } from "@nessa-ui/react/agent-notification"
import { isImageFile, linkedFile, type FileAttachment } from "../../conversation"
import {
  attachmentNotices,
  type AttachmentNotice,
  type AttachmentRefusal,
} from "../application/attachment-notice"

function AttachmentNotification({
  notice,
  onRetryUploads,
  onChooseFiles,
  onDismiss,
}: {
  notice: AttachmentNotice
  onRetryUploads: (files: readonly string[]) => void
  onChooseFiles: () => void
  onDismiss?: () => void
}) {
  const action = notice.action
  return (
    <AgentNotification
      className="mb-2"
      state="disconnected"
      icon={Paperclip}
      title={notice.title}
      description={notice.description}
      retryIcon={action?.kind === "choose-files" ? Plus : undefined}
      retryLabel={action?.kind === "choose-files" ? "Choose files" : "Retry"}
      onRetry={
        action === null
          ? undefined
          : action.kind === "choose-files"
            ? onChooseFiles
            : () => onRetryUploads(action.files)
      }
      onDismiss={onDismiss}
    />
  )
}

export function AttachmentNotices({
  refusal,
  files,
  imageInput,
  canChoosePaths,
  onRetryUploads,
  onChooseFiles,
  onDismissRefusal,
}: {
  refusal: AttachmentRefusal | null
  files: readonly FileAttachment[]
  imageInput: boolean | undefined
  canChoosePaths: boolean
  onRetryUploads: (files: readonly string[]) => void
  onChooseFiles: () => void
  onDismissRefusal: () => void
}) {
  const notices = attachmentNotices({
    refusal,
    files: files.map((file) => ({
      placementId: file.placementId,
      name: file.resource.name,
      image: isImageFile(file.resource.mimeType),
      linked: linkedFile(file.resource),
      upload: file.upload,
    })),
    imageInput,
    canChoosePaths,
  })
  return (
    <>
      {notices.map((notice) => (
        <AttachmentNotification
          key={notice.kind}
          notice={notice}
          onRetryUploads={onRetryUploads}
          onChooseFiles={onChooseFiles}
          onDismiss={notice.kind === "refusal" ? onDismissRefusal : undefined}
        />
      ))}
    </>
  )
}

export function AttachmentReadingStatus({ reading }: { reading: boolean }) {
  return (
    <span role="status" aria-live="polite" className="sr-only">
      {reading ? "Getting files ready…" : ""}
    </span>
  )
}
