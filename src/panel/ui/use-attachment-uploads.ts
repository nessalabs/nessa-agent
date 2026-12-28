import * as React from "react"
import { isImageFile, type useConversation } from "../../conversation"
import type { AttachmentResources } from "../adapters/attachment-resources"
import { nextUploads, uploadImage } from "../application/upload-image"

type UploadQueue = {
  inFlight: Map<string, AbortController>
  settled: Set<string>
  pump?: () => void
}
const queues = new WeakMap<AttachmentResources, UploadQueue>()
function queueOf(resources: AttachmentResources): UploadQueue {
  let queue = queues.get(resources)
  if (!queue) {
    queue = { inFlight: new Map(), settled: new Set() }
    queues.set(resources, queue)
  }
  return queue
}

export function useAttachmentUploads(
  chat: ReturnType<typeof useConversation>,
  resources: AttachmentResources,
  digest: (bytes: Blob) => Promise<string>,
) {
  const queue = queueOf(resources)
  const latest = React.useRef({ chat, resources, digest, queue })
  const pump = React.useCallback(() => {
    const { chat, resources, digest, queue } = latest.current
    const waiting = chat.conversations.flatMap((conversation) =>
      conversation.remote?.capabilities.imageInput === false
        ? []
        : conversation.draft.flatMap((part) =>
            part.type === "file" &&
            part.upload.status === "not-started" &&
            isImageFile(part.resource.mimeType) &&
            !queue.settled.has(part.placementId)
              ? [
                  {
                    conversationId: conversation.id,
                    placementId: part.placementId,
                    resource: part.resource,
                  },
                ]
              : [],
          ),
    )
    for (const file of nextUploads(waiting, new Set(queue.inFlight.keys()))) {
      const stopping = new AbortController()
      queue.inFlight.set(file.placementId, stopping)
      void uploadImage(
        file,
        {
          digest,
          bytes: resources.bytes,
          change: chat.changeUpload,
          stage: chat.stageAttachment,
        },
        stopping.signal,
      ).finally(() => {
        if (queue.inFlight.get(file.placementId) === stopping)
          queue.inFlight.delete(file.placementId)
        queue.settled.add(file.placementId)
        queue.pump?.()
      })
    }
  }, [])
  React.useEffect(() => {
    latest.current = { chat, resources, digest, queue }
    queue.settled.clear()
    const drafted = new Set(
      chat.conversations.flatMap((conversation) =>
        conversation.draft.flatMap((part) =>
          part.type === "file" ? [part.placementId] : [],
        ),
      ),
    )
    for (const [placementId, stopping] of queue.inFlight) {
      if (drafted.has(placementId)) continue
      stopping.abort()
      queue.inFlight.delete(placementId)
    }
    queue.pump = pump
    pump()
    return () => {
      if (queue.pump === pump) delete queue.pump
    }
  }, [chat, resources, digest, queue, pump])
  return {
    retry: (placementId: string) =>
      chat.changeUpload({
        conversationId: chat.active.id,
        placementId,
        to: "not-started",
      }),
  }
}
