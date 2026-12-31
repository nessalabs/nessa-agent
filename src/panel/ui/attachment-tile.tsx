import * as React from "react"
import { RotateCw, X } from "lucide-react"
import { ChatAttachmentTile } from "@nessa-ui/react/chat-bubbles"
import {
  isImageFile,
  previewableImage,
  uploadFailureText,
  worthRetrying,
  type FileAttachment,
} from "../../conversation"
import { AttachmentIcon } from "./attachment-icon"

export const cornerButton =
  "absolute inline-flex size-5 items-center justify-center rounded-full bg-background text-foreground shadow-sm outline-none focus-visible:[outline-style:solid] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring [&_svg]:size-3"

export function AttachmentTile({
  file,
  onOpen,
  onRemove,
  onRetry,
}: {
  file: FileAttachment
  onOpen: () => void
  onRemove: () => void
  onRetry: () => void
}) {
  const status = file.upload.status
  const uploading = status === "uploading"
  const waiting = status === "not-started" && isImageFile(file.resource.mimeType)
  const failure = file.upload.status === "failed" ? file.upload.reason : undefined
  const [seen, setSeen] = React.useState(status)
  const [finished, setFinished] = React.useState(false)
  if (seen !== status) {
    setSeen(status)
    setFinished(seen === "uploading" && status === "stored")
  }
  const ring = uploading ? "uploading" : finished ? "settled" : undefined
  return (
    <span
      className="relative m-1 inline-flex"
      data-upload={file.upload.status}
      aria-busy={uploading || undefined}
    >
      <ChatAttachmentTile
        label={file.resource.name}
        imageSrc={
          previewableImage(file.resource.mimeType) ? file.resource.previewUrl : undefined
        }
        icon={
          <AttachmentIcon name={file.resource.name} mimeType={file.resource.mimeType} />
        }
        onOpen={onOpen}
        className={
          waiting ? "opacity-60" : failure ? "ring-2 ring-destructive" : undefined
        }
      />
      {waiting && (
        <span
          role="status"
          aria-label={`${file.resource.name} is waiting to upload`}
          title="Waiting to upload"
          className="pointer-events-none absolute inset-0"
        />
      )}
      {ring && (
        <span
          data-state={ring}
          onAnimationEnd={finished ? () => setFinished(false) : undefined}
          role={uploading ? "status" : undefined}
          aria-label={uploading ? `Uploading ${file.resource.name}` : undefined}
          className="nessa-upload-ring rounded-xl"
        />
      )}
      {failure && !worthRetrying(failure) && (
        <span
          role="status"
          aria-label={`${file.resource.name} did not upload: ${uploadFailureText(failure)}`}
          title={`Did not upload: ${uploadFailureText(failure)}`}
          className="pointer-events-none absolute inset-0"
        />
      )}
      {failure && worthRetrying(failure) && (
        <button
          type="button"
          aria-label={`Retry uploading ${file.resource.name}: ${uploadFailureText(failure)}`}
          title={`Did not upload: ${uploadFailureText(failure)}. Retry`}
          onClick={onRetry}
          className={`${cornerButton} -bottom-1.5 -right-1.5`}
        >
          <RotateCw aria-hidden="true" />
        </button>
      )}
      <button
        type="button"
        aria-label={`Remove ${file.resource.name}`}
        title={`Remove ${file.resource.name}`}
        onClick={onRemove}
        className={`${cornerButton} -right-1.5 -top-1.5`}
      >
        <X aria-hidden="true" />
      </button>
    </span>
  )
}
