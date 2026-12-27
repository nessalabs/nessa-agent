import type * as React from "react"
import { FileDropZone } from "@nessa-ui/react/file-drop-zone"
import { MAX_ATTACHMENT_BYTES, MAX_DRAFT_ATTACHMENTS } from "../../conversation"
import {
  droppedFilesRefusal,
  type AttachmentRefusal,
} from "../application/attachment-notice"

export function AttachmentDropZone({
  onFiles,
  onRefused,
  children,
}: {
  onFiles: (files: File[]) => void
  onRefused: (refusal: AttachmentRefusal) => void
  children: React.ReactNode
}) {
  return (
    <FileDropZone
      asChild
      onFiles={onFiles}
      onRejectedFiles={(rejections) => {
        const refusal = droppedFilesRefusal(rejections)
        if (refusal) onRefused(refusal)
      }}
      maxFiles={MAX_DRAFT_ATTACHMENTS}
      maxSize={MAX_ATTACHMENT_BYTES}
    >
      {children}
    </FileDropZone>
  )
}
