import { uploadRefusal } from "./attachment-upload.js"
import { HELD_FILE_RANGE_BYTES } from "./held-file-read.js"
import type { AttachmentUploadTransport } from "../ports/attachment-upload.js"
import type {
  AttachmentsWriteUploadParams,
  AttachmentsWriteUploadResult,
  SessionErrorCode,
} from "../generated/product.js"
import { Refusal } from "./call-errors.js"

export type WritePiece = (
  piece: AttachmentsWriteUploadParams,
  options: { readonly signal?: AbortSignal },
) => Promise<AttachmentsWriteUploadResult>

const refusals: Readonly<Partial<Record<SessionErrorCode, string>>> = {
  upload_ticket_invalid: "ticket_invalid",
  upload_failed: "upload_unresolved",
  unavailable: "storage_unavailable",
}

function refusedAs(code: string): string {
  return Object.hasOwn(refusals, code)
    ? (refusals[code as SessionErrorCode] ?? code)
    : code
}

function base64(bytes: Uint8Array): string {
  let text = ""
  for (const byte of bytes) text += String.fromCharCode(byte)
  return btoa(text)
}

export function pieceUpload(write: WritePiece): AttachmentUploadTransport {
  return {
    async put({ ticket, bytes, signal }) {
      for (let offset = 0; ; offset += HELD_FILE_RANGE_BYTES) {
        signal?.throwIfAborted()
        const end = offset + HELD_FILE_RANGE_BYTES
        const last = end >= bytes.size
        const piece = new Uint8Array(await bytes.slice(offset, end).arrayBuffer())
        try {
          const body = await write(
            { ticket, offset, data: base64(piece), last },
            signal ? { signal } : {},
          )
          if (last || body.received !== end) return { status: 200, body: stored(body) }
        } catch (cause) {
          if (!(cause instanceof Refusal)) throw cause
          const code = refusedAs(cause.code)
          if (uploadRefusal({ code }) === "unexpected_response") throw cause
          return { status: 422, body: { code, applied: cause.applied } }
        }
      }
    },
  }
}

function stored({
  digest,
  mediaType: mimeType,
  size,
}: AttachmentsWriteUploadResult): unknown {
  return { digest, mediaType: mimeType, size }
}
