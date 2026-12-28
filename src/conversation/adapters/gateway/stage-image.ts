import {
  asImageAttachment,
  CallFailed,
  IMAGE_ATTACHMENT_TYPES,
  MAX_IMAGE_ATTACHMENT_BYTES,
  ProductMethod,
  refusalCode,
  storedAttachment,
  type ClientFiles,
  type ClientGroups,
  type SessionErrorCode,
  type UploadRefusalCode,
  type StoredAttachment,
  type UploadedFileAttachment,
} from "@nessa/client/internal"
import { AttachmentStagingError, type UploadedFile } from "../../application/ports"
import type { ImageReference } from "../../model"

export const BUSY_RETRY_DELAYS_MS: readonly number[] = [1000, 2000, 4000]

export type UploadingClient = {
  readonly sessions: Pick<ClientGroups["sessions"], "beginAttachmentUpload">
  readonly files: Pick<ClientFiles, "upload">
}

type StagingFailure = AttachmentStagingError["reason"]

const refusals: Readonly<
  Record<UploadRefusalCode, StagingFailure> &
    Partial<Record<SessionErrorCode, StagingFailure>>
> = {
  attachment_limit_reached: "busy",
  busy: "busy",
  unavailable: "unavailable",
  storage_unavailable: "unavailable",
  audit_unavailable: "unavailable",
  agent_not_configured: "unavailable",
  session_not_found: "unavailable",
  ticket_invalid: "unavailable",
  session_deleted: "conversation-deleted",
  image_input_unsupported: "image-input-unsupported",
  unsupported_image: "unsupported-image",
  image_too_large: "too-large",
  upload_interrupted: "interrupted",
  upload_timeout: "interrupted",
  attachment_not_kept: "interrupted",
  upload_unresolved: "interrupted",
  size_mismatch: "rejected",
  digest_mismatch: "rejected",
  invalid_request: "rejected",
}

const callFailures: Readonly<Record<CallFailed["reason"], StagingFailure>> = {
  cancelled: "interrupted",
  timed_out: "interrupted",
  lost: "unavailable",
  not_connected: "unavailable",
  too_large: "rejected",
  unreadable: "rejected",
}

function stagingFailure(error: unknown): AttachmentStagingError {
  const code = refusalCode(error)
  if (code !== undefined)
    return new AttachmentStagingError(
      Object.hasOwn(refusals, code)
        ? (refusals[code as keyof typeof refusals] ?? "rejected")
        : "rejected",
      error,
    )
  if (
    error instanceof CallFailed &&
    error.reason === "timed_out" &&
    error.method === ProductMethod.AttachmentsBeginUpload
  )
    return new AttachmentStagingError("unavailable", error)
  if (error instanceof CallFailed)
    return new AttachmentStagingError(callFailures[error.reason], error)
  if (error instanceof TypeError) return new AttachmentStagingError("rejected", error)
  return new AttachmentStagingError("unavailable", error)
}

function storedImageRefusal(stored: StoredAttachment): AttachmentStagingError {
  if (!(IMAGE_ATTACHMENT_TYPES as readonly string[]).includes(stored.mediaType))
    return new AttachmentStagingError("unsupported-image")
  if (stored.size > MAX_IMAGE_ATTACHMENT_BYTES)
    return new AttachmentStagingError("too-large")
  return new AttachmentStagingError("rejected")
}

type StagingOptions = {
  signal: AbortSignal
  wait: (ms: number) => Promise<void>
}

async function stageStored(
  client: () => UploadingClient,
  conversationId: string,
  file: UploadedFile,
  bytes: Blob,
  { signal, wait }: StagingOptions,
): Promise<StoredAttachment> {
  try {
    if (signal.aborted) throw new AttachmentStagingError("interrupted")
    const { digest, mediaType: mimeType, size } = file
    const beginning = await client().sessions.beginAttachmentUpload(
      { sessionId: conversationId, digest, mediaType: mimeType, size },
      { signal },
    )
    const { ticket, digest: held, mediaType: heldAs, size: heldSize } = beginning
    if (ticket === null)
      return storedAttachment({ digest: held, mediaType: heldAs, size: heldSize })
    for (let attempt = 0; ; attempt++) {
      try {
        return await client().files.upload(
          { ticket, mediaType: mimeType, bytes },
          { signal },
        )
      } catch (error) {
        const delay = BUSY_RETRY_DELAYS_MS[attempt]
        const busy = refusalCode(error) === "busy"
        if (!busy || delay === undefined || signal.aborted) throw error
        await wait(delay)
      }
    }
  } catch (error) {
    throw error instanceof AttachmentStagingError ? error : stagingFailure(error)
  }
}

export async function stageImage(
  client: () => UploadingClient,
  conversationId: string,
  file: UploadedFile,
  bytes: Blob,
  options: StagingOptions,
): Promise<ImageReference> {
  const stored = await stageStored(client, conversationId, file, bytes, options)
  const image = asImageAttachment(stored)
  if (!image) throw storedImageRefusal(stored)
  return image
}

export async function stageFile(
  client: () => UploadingClient,
  conversationId: string,
  file: UploadedFile & { name: string },
  bytes: Blob,
  options: StagingOptions,
): Promise<UploadedFileAttachment> {
  const { name, ...described } = file
  const stored = await stageStored(client, conversationId, described, bytes, options)
  return { digest: stored.digest, mediaType: stored.mediaType, size: stored.size, name }
}
