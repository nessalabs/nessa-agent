import { Download, RotateCw } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { FocusView } from "@nessa-ui/react/focus-view"
import {
  FilePreview,
  FilePreviewContent,
  FilePreviewFallback,
} from "@nessa-ui/react/file-preview"
import { Tooltip } from "@nessa-ui/react/tooltip"
import {
  heldFileFailureText,
  useHeldFile,
  useRetryHeldFile,
  useSaveHeldFile,
  type ImageReference,
  type OpenedImage,
} from "../../../../conversation"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession } from "../../adapters/store/selectors"
import "../artifacts/artifacts.css"
import type { ViewFrame } from "./view-frame"

export function ChatImage({
  sessionId,
  image,
  frame,
}: {
  sessionId: string
  image: OpenedImage
  frame: ViewFrame
}) {
  const title = useWorkspaceSelector((state) => selectSession(state, sessionId)?.title)
  return (
    <FocusView
      container={frame.container}
      open
      onOpenChange={(next) => {
        if (!next) frame.onClose()
      }}
      title="Image"
      description={title}
      className="chat-image-view"
      data-image-view={image.name}
      sideChat={frame.sideChat}
      toolbar={
        <div className="artifact-toolbar">
          <span className="artifact-toolbar-title">{image.name}</span>
          <span className="artifact-toolbar-spacer" />
          {image.kind === "held" ? (
            <SaveImage sessionId={sessionId} image={image.image} name={image.name} />
          ) : null}
        </div>
      }
    >
      {image.kind === "held" ? (
        <HeldImage sessionId={sessionId} image={image.image} name={image.name} />
      ) : (
        <Preview
          src={image.url}
          name={image.name}
          mimeType={image.mimeType}
          size={image.size}
        />
      )}
    </FocusView>
  )
}

function HeldImage({
  sessionId,
  image,
  name,
}: {
  sessionId: string
  image: ImageReference
  name: string
}) {
  const shown = useHeldFile(sessionId, image)
  const retry = useRetryHeldFile(sessionId, image)
  if (shown?.state === "shown")
    return (
      <Preview src={shown.url} name={name} mimeType={image.mimeType} size={image.size} />
    )
  if (shown?.state === "failed")
    return (
      <div className="chat-image-note" data-held-file="failed">
        <span>{heldFileFailureText(shown.reason)}</span>
        {shown.reason === "unavailable" && retry ? (
          <Button type="button" variant="plain" size="sm" onClick={retry}>
            <RotateCw aria-hidden="true" />
            Retry
          </Button>
        ) : null}
      </div>
    )
  return (
    <div
      className="chat-image-note"
      aria-busy={shown ? true : undefined}
      data-held-file={shown?.state ?? "unread"}
    >
      <div className="chat-image-pending" aria-hidden="true" />
    </div>
  )
}

function Preview({
  src,
  name,
  mimeType,
  size,
}: {
  src: string
  name: string
  mimeType: string
  size: number
}) {
  return (
    <FilePreview file={{ src, name, mimeType, size }} className="chat-image-preview">
      {src ? (
        <FilePreviewContent />
      ) : (
        <FilePreviewFallback message="This image is not held here." />
      )}
    </FilePreview>
  )
}

function savedName(name: string, image: ImageReference): string {
  const extension = image.mimeType === "image/jpeg" ? "jpg" : image.mimeType.split("/")[1]
  return /\.[a-z0-9]+$/i.test(name) ? name : `image.${extension}`
}

function SaveImage({
  sessionId,
  image,
  name,
}: {
  sessionId: string
  image: ImageReference
  name: string
}) {
  const { saving, save } = useSaveHeldFile(sessionId, image, savedName(name, image))
  if (!save) return null
  return (
    <Tooltip side="bottom">
      <Button
        variant="ghost"
        size="icon"
        className="artifact-action"
        label={saving.state === "failed" ? "Not saved · Try again" : "Save a copy…"}
        data-image-save=""
        disabled={saving.state === "saving"}
        onClick={save}
      >
        <Download />
      </Button>
    </Tooltip>
  )
}
