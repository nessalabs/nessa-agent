import type { AttachmentResource } from "../../conversation/resources"
import type { UploadChange, UploadFailure } from "../../conversation"

export type UploadPorts = {
  digest(bytes: Blob): Promise<string>
  bytes(resource: AttachmentResource): Blob | undefined
  change(change: Extract<UploadChange, { to: "uploading" | "failed" }>): boolean
  stage(
    input: {
      conversationId: string
      placementId: string
      file: { digest: string; mediaType: string; size: number }
      bytes: Blob
    },
    signal: AbortSignal,
  ): Promise<void>
}

export async function uploadImage(
  file: {
    conversationId: string
    placementId: string
    resource: AttachmentResource
  },
  ports: UploadPorts,
  signal: AbortSignal,
): Promise<void> {
  const resource = file.resource
  const target = { conversationId: file.conversationId, placementId: file.placementId }
  if (!ports.change({ ...target, to: "uploading" })) return
  const fail = (reason: UploadFailure) => {
    ports.change({ ...target, to: "failed", reason })
  }
  const bytes = ports.bytes(resource)
  if (!bytes || bytes.size < 1) return fail("unreadable")
  try {
    const digest = await ports.digest(bytes)
    if (signal.aborted || ports.bytes(resource) === undefined) return
    await ports.stage(
      {
        ...target,
        file: { digest, mediaType: resource.mimeType, size: bytes.size },
        bytes,
      },
      signal,
    )
  } catch {
    fail("unreadable")
  }
}

export const MAX_UPLOADS_IN_FLIGHT = 3

export function nextUploads<T extends { placementId: string }>(
  waiting: readonly T[],
  inFlight: ReadonlySet<string>,
  limit = MAX_UPLOADS_IN_FLIGHT,
): T[] {
  const free = Math.max(0, limit - inFlight.size)
  return waiting.filter((file) => !inFlight.has(file.placementId)).slice(0, free)
}
