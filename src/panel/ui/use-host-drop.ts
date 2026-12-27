import * as React from "react"
import { onAttachmentDragging, onAttachmentDropped, type ChosenFile } from "../../host"
import { droppedImageUrl } from "../adapters/dropped-image"
import { droppedText } from "../adapters/dropped-text"
import { pickerRefusal, type AttachmentRefusal } from "../application/attachment-notice"
import type { AttachmentDestination } from "./use-file-attachments"

type HostDropActions = {
  captureDestination: () => AttachmentDestination
  addChosenFiles: (
    chosen: readonly ChosenFile[],
    destination: AttachmentDestination,
  ) => void
  consumeDropDestination: (batch: string) => AttachmentDestination | undefined
  addImageUrl: (url: string, destination: AttachmentDestination) => void
  focusComposer: () => void
  pasteAttachment: (text: string) => void
  refuse: (refusal: AttachmentRefusal, destination: AttachmentDestination) => void
}

function asTransfer(text: {
  plain: string
  uriList: string
  html: string
}): Pick<DataTransfer, "getData"> {
  const flavours: Record<string, string> = {
    "text/plain": text.plain,
    "text/uri-list": text.uriList,
    "text/html": text.html,
  }
  return { getData: (type: string) => flavours[type] ?? "" }
}

export function useHostDrop(actions: HostDropActions) {
  const [dragging, setDragging] = React.useState(false)
  const latest = React.useRef(actions)
  React.useLayoutEffect(() => {
    latest.current = actions
  })
  React.useEffect(() => {
    let live = true
    const subscriptions = Promise.all([
      onAttachmentDragging((over) => {
        if (live) setDragging(over)
      }),
      onAttachmentDropped((dropped) => {
        if (!live) return
        setDragging(false)
        if (dropped.refused) {
          const destination = latest.current.consumeDropDestination(dropped.batch)
          if (destination)
            latest.current.refuse(pickerRefusal(dropped.refused), destination)
          return
        }
        if (dropped.files.length > 0) {
          const destination = latest.current.consumeDropDestination(dropped.batch)
          if (destination) latest.current.addChosenFiles(dropped.files, destination)
          return
        }
        const transfer = asTransfer(dropped.text)
        const image = droppedImageUrl(transfer)
        if (image) {
          latest.current.addImageUrl(image, latest.current.captureDestination())
          return
        }
        const text = droppedText(transfer)
        if (!text) return
        latest.current.focusComposer()
        latest.current.pasteAttachment(text)
      }),
    ])
    return () => {
      live = false
      void subscriptions.then((unlisten) => unlisten.forEach((stop) => stop()))
    }
  }, [])
  return { dragging }
}
