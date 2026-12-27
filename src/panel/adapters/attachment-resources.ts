import {
  AttachmentResource,
  type AttachmentResourceUsage,
} from "../../conversation/resources"
import type { ChosenFile } from "../../host"

export const MAX_SESSION_ATTACHMENT_BYTES = 256 * 1024 * 1024

export function createAttachmentResources() {
  const entries = new Map<AttachmentResource, Blob>()
  let previewOnly = new Set<AttachmentResource>()
  const budgeted = () => {
    let total = 0
    for (const resource of entries.keys())
      if (!previewOnly.has(resource)) total += resource.size
    return total
  }
  function release(resource: AttachmentResource) {
    const entry = entries.get(resource)
    if (!entry) return
    URL.revokeObjectURL(resource.previewUrl)
    entries.delete(resource)
  }
  function retain(usage: AttachmentResourceUsage) {
    previewOnly = new Set(usage.previews)
    for (const resource of entries.keys()) {
      if (usage.needed.has(resource) || previewOnly.has(resource)) continue
      release(resource)
    }
  }
  return {
    add(files: readonly File[]): AttachmentResource[] {
      const selected: Array<{
        bytes: Blob
        name: string
        mimeType: string
        size: number
      }> = []
      const count = files.length
      for (let index = 0; index < count; index++) {
        const file = files[index]
        if (!file) throw new TypeError("Missing attachment bytes")
        const name = file.name
        const readType = Object.getOwnPropertyDescriptor(Blob.prototype, "type")?.get
        if (!readType) throw new TypeError("Missing native Blob type accessor")
        const mimeType = readType.call(file) as string
        const bytes = Object.freeze(
          Blob.prototype.slice.call(file, 0, undefined, mimeType),
        ) as Blob
        selected.push({ bytes, name, mimeType, size: bytes.size })
      }
      const selectedBytes = selected.reduce((total, file) => total + file.size, 0)
      if (budgeted() + selectedBytes > MAX_SESSION_ATTACHMENT_BYTES)
        throw new Error("Attachment session budget exceeded")
      const previous = new Set(entries.keys())
      try {
        return selected.map((file) => {
          const previewUrl = URL.createObjectURL(file.bytes)
          try {
            const resource = AttachmentResource.create({
              name: file.name,
              mimeType: file.mimeType,
              size: file.size,
              previewUrl,
              path: null,
            })
            entries.set(resource, file.bytes)
            return resource
          } catch (error) {
            URL.revokeObjectURL(previewUrl)
            throw error
          }
        })
      } catch (error) {
        for (const resource of entries.keys())
          if (!previous.has(resource)) release(resource)
        throw error
      }
    },
    addChosen(chosen: readonly ChosenFile[]): AttachmentResource[] {
      const resources: AttachmentResource[] = []
      const count = chosen.length
      for (let index = 0; index < count; index++) {
        const file = chosen[index]
        if (!file) throw new TypeError("Missing attachment path")
        const { name, mimeType, size, path } = file
        resources.push(
          AttachmentResource.create({ name, mimeType, size, previewUrl: "", path }),
        )
      }
      return resources
    },
    canAdd(size: number) {
      return budgeted() + size <= MAX_SESSION_ATTACHMENT_BYTES
    },
    bytes(resource: AttachmentResource): Blob | undefined {
      return entries.get(resource)
    },
    retain,
  }
}

export type AttachmentResources = ReturnType<typeof createAttachmentResources>
