import { useState } from "react"
import { RotateCw } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { FocusView } from "@nessa-ui/react/focus-view"
import { FilePreview, FilePreviewContent } from "@nessa-ui/react/file-preview"
import {
  agentFileRenderers,
  heldFileFailureText,
  useHeldFile,
  useRetryHeldFile,
  type HeldFile,
  type OpenedImage,
} from "../../../../conversation"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession } from "../../adapters/store/selectors"
import "../artifacts/artifacts.css"
import { SaveHeldFile } from "./save-held-file"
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
  const [opener] = useState(() =>
    document.activeElement instanceof HTMLElement ? document.activeElement : null,
  )
  return (
    <FocusView
      container={frame.container}
      open
      onCloseAutoFocus={(event) => {
        if (opener && opener !== document.body && opener.isConnected) return
        event.preventDefault()
        document
          .querySelector<HTMLElement>('[data-pane-focused] [aria-label="Message"]')
          ?.focus()
      }}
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
            <SaveHeldFile
              sessionId={sessionId}
              file={image.image}
              name={image.fileName}
              data-image-save=""
            />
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
  image: HeldFile
  name: string
}) {
  const shown = useHeldFile(sessionId, image)
  const retry = useRetryHeldFile(sessionId, image)
  if (shown?.state === "shown")
    return (
      <Preview src={shown.url} name={name} mimeType={image.mediaType} size={image.size} />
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
    <FilePreview
      file={{ src, name, mimeType, size }}
      renderers={agentFileRenderers}
      className="chat-image-preview"
    >
      <FilePreviewContent />
    </FilePreview>
  )
}
