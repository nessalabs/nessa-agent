/**
 * Putting one image's bytes where a conversation holds them, and answering the
 * reference a message names it by — one owner for every surface that sends
 * images: the panel stages each image as it is attached, the desktop window as
 * its message is sent.
 */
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
  type AttachmentBeginRefusal,
  type UploadRefusalCode,
  type StoredAttachment,
  type UploadedFileAttachment,
} from "@nessa/client/internal"
import { AttachmentStagingError, type UploadedFile } from "../../application/ports"
import type { ImageReference } from "../../model"

/**
 * How long to wait before offering the same ticket again after the gateway said
 * it had no room for another upload. That refusal is the one that does not spend
 * the ticket, and the gateway allows only a few uploads at once, holding each
 * slot until the image is normalized — so a short wait is usually all it takes.
 * Bounded: after the last wait the tile fails as `busy`, with its retry.
 */
export const BUSY_RETRY_DELAYS_MS: readonly number[] = [1000, 2000, 4000]

export type UploadingClient = {
  readonly calls: {
    readonly sessions: Pick<ClientGroups["sessions"], "beginAttachmentUpload">
  }
  readonly files: Pick<ClientFiles, "upload">
}

type StagingFailure = AttachmentStagingError["reason"]

type RefusalCode = UploadRefusalCode | Exclude<AttachmentBeginRefusal, "unexpected">

const refusals: Readonly<Record<RefusalCode, StagingFailure>> = {
  attachment_capacity: "busy",
  temporarily_unavailable: "busy",
  attachment_storage_unavailable: "unavailable",
  storage_unavailable: "unavailable",
  audit_unavailable: "unavailable",
  agent_not_configured: "unavailable",
  conversation_not_found: "unavailable",
  ticket_invalid: "unavailable",
  conversation_deleted: "conversation-deleted",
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
      Object.hasOwn(refusals, code) ? refusals[code as RefusalCode] : "rejected",
      error,
    )
  if (
    error instanceof CallFailed &&
    error.reason === "timed_out" &&
    error.method === ProductMethod.AttachmentBegin
  )
    return new AttachmentStagingError("unavailable", error)
  if (error instanceof CallFailed)
    return new AttachmentStagingError(callFailures[error.reason], error)
  if (error instanceof TypeError) return new AttachmentStagingError("rejected", error)
  return new AttachmentStagingError("unavailable", error)
}

/**
 * Why a file the conversation now holds is not an image a message may name.
 *
 * Three separate facts, told apart because the tile offers a retry for one of
 * them and says something different for each: an encoding no message names
 * (`unsupported-image` — a stored PDF, or an image the gateway left as HEIC),
 * one of the four encodings over the protocol's per-image bound (`too-large`),
 * and a reference malformed in some other way, which is the gateway answering
 * something this window cannot use (`rejected`).
 */
function storedImageRefusal(stored: StoredAttachment): AttachmentStagingError {
  if (!(IMAGE_ATTACHMENT_TYPES as readonly string[]).includes(stored.mimeType))
    return new AttachmentStagingError("unsupported-image")
  if (stored.size > MAX_IMAGE_ATTACHMENT_BYTES)
    return new AttachmentStagingError("too-large")
  return new AttachmentStagingError("rejected")
}

/** What a staging is given besides the bytes: when to stop, and the busy retries' clock. */
type StagingOptions = {
  /** Aborted when the file stops being wanted; the upload stops with it. */
  signal: AbortSignal
  /** Resolves after `ms`: the busy retries' clock. */
  wait: (ms: number) => Promise<void>
}

/**
 * Upload `bytes` into conversation `conversationId` and answer what the
 * gateway stored them as — the one upload every staging shares. Rejects with
 * {@link AttachmentStagingError}, whatever went wrong.
 */
async function stageStored(
  client: () => UploadingClient,
  conversationId: string,
  file: UploadedFile,
  bytes: Blob,
  { signal, wait }: StagingOptions,
): Promise<StoredAttachment> {
  try {
    if (signal.aborted) throw new AttachmentStagingError("interrupted")
    const { digest, mimeType, size } = file
    const beginning = await client().calls.sessions.beginAttachmentUpload(
      { conversationId, digest, mimeType, size },
      { signal },
    )
    const { ticket, digest: held, mimeType: heldAs, size: heldSize } = beginning
    if (ticket === null)
      return storedAttachment({ digest: held, mimeType: heldAs, size: heldSize })
    for (let attempt = 0; ; attempt++) {
      try {
        return await client().files.upload({ ticket, mimeType, bytes }, { signal })
      } catch (error) {
        const delay = BUSY_RETRY_DELAYS_MS[attempt]
        const busy = refusalCode(error) === "temporarily_unavailable"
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
  // Storage keeps any file. A message names only the four image
  // encodings, within the protocol's bound, and this is where that is
  // decided — separately for each of those, because a readable 6 MiB PNG
  // and a stored PDF are not the same news for the tile.
  const image = asImageAttachment(stored)
  if (!image) throw storedImageRefusal(stored)
  return image
}

/**
 * Upload any file into conversation `conversationId`, which must already
 * exist on the gateway, and answer the original stored input a message names
 * it by (`conversation.prepare`'s `uploads`): what the gateway stored, under
 * the name the person sees. The gateway places it where the agent works —
 * on this machine, or in the cloud computer or host the conversation runs
 * on — when the message is sent. Rejects with {@link AttachmentStagingError},
 * whatever went wrong.
 */
export async function stageFile(
  client: () => UploadingClient,
  conversationId: string,
  file: UploadedFile & { name: string },
  bytes: Blob,
  options: StagingOptions,
): Promise<UploadedFileAttachment> {
  const { name, ...described } = file
  const stored = await stageStored(client, conversationId, described, bytes, options)
  return { digest: stored.digest, mimeType: stored.mimeType, size: stored.size, name }
}
