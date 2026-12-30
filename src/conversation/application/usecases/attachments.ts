import {
  isImageFile,
  validDraftAttachments,
  validImageReference,
  type FileAttachment,
  AttachmentResource,
} from "../../model"
import type { LocalTabs } from "../local-tabs"
import type { UploadChange } from "../ports"
import {
  findConversation,
  replaceConversation,
  withDraft,
  takePlacementId,
} from "../internal"

export function attachFiles(
  tabs: LocalTabs,
  files: AttachmentResource[],
  conversationId: string,
): LocalTabs {
  const current = findConversation(tabs, conversationId)
  const count = files.length
  if (!current || count === 0) return tabs
  const inputs: AttachmentResource[] = []
  for (let index = 0; index < count; index++) {
    const resource = files[index]
    if (!AttachmentResource.is(resource)) return tabs
    inputs.push(resource)
  }
  const proposed = [...current.draft, ...inputs]
  if (!validDraftAttachments(proposed)) return tabs
  let allocated = tabs
  const admitted = inputs.map((file): FileAttachment => {
    const next = takePlacementId(allocated)
    allocated = next.tabs
    return {
      type: "file",
      resource: file,
      placementId: next.id,
      upload: { status: "not-started" },
    }
  })
  return replaceConversation(
    allocated,
    withDraft({ ...current, sendsWhenReady: undefined }, [...current.draft, ...admitted]),
  )
}

export function removeFile(tabs: LocalTabs, id: string): LocalTabs {
  const current = findConversation(tabs, tabs.activeId)
  if (
    !current ||
    !current.draft.some((part) => part.type === "file" && part.placementId === id)
  )
    return tabs
  return replaceConversation(
    tabs,
    withDraft(
      { ...current, sendsWhenReady: undefined },
      current.draft.filter((part) => part.type !== "file" || part.placementId !== id),
    ),
  )
}

export function changeUpload(tabs: LocalTabs, change: UploadChange): LocalTabs {
  const current = findConversation(tabs, change.conversationId)
  const file = current?.draft.find(
    (part): part is FileAttachment =>
      part.type === "file" && part.placementId === change.placementId,
  )
  if (!current || !file) return tabs
  const next = changedFile(file, change)
  if (!next) return tabs
  return replaceConversation(
    tabs,
    withDraft(
      current,
      current.draft.map((part) => (part === file ? next : part)),
    ),
  )
}

function changedFile(
  file: FileAttachment,
  change: UploadChange,
): FileAttachment | undefined {
  const from = file.upload.status
  switch (change.to) {
    case "uploading":
      return from === "not-started"
        ? { ...file, upload: { status: "uploading" } }
        : undefined
    case "not-started":
      return from === "failed"
        ? { ...file, upload: { status: "not-started" } }
        : undefined
    case "failed":
      return from === "uploading"
        ? { ...file, upload: { status: "failed", reason: change.reason } }
        : undefined
    case "stored":
      if (from !== "uploading") return undefined
      if (!isImageFile(file.resource.mimeType) || !validImageReference(change.image))
        return { ...file, upload: { status: "failed", reason: "rejected" } }
      return {
        ...file,
        upload: {
          status: "stored",
          image: {
            digest: change.image.digest,
            mediaType: change.image.mediaType,
            size: change.image.size,
          },
        },
      }
  }
}
