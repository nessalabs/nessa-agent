import { uploadRefusal } from "../application/attachment-upload.js"
import { HELD_FILE_RANGE_BYTES } from "../application/held-file-read.js"
import type { AttachmentUploadTransport } from "../ports/attachment-upload.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import type { RpcRequester } from "../ports/session-port.js"
import { ProductMethod, type ConversationErrorCode } from "../generated/product.js"

const refusals: Readonly<Partial<Record<ConversationErrorCode, string>>> = {
  upload_ticket_invalid: "ticket_invalid",
  upload_failed: "upload_unresolved",
  attachment_storage_unavailable: "storage_unavailable",
}

function refusedAs(code: string): string {
  return Object.hasOwn(refusals, code)
    ? (refusals[code as ConversationErrorCode] ?? code)
    : code
}

function base64(bytes: Uint8Array): string {
  let text = ""
  for (const byte of bytes) text += String.fromCharCode(byte)
  return btoa(text)
}

export function pieceUpload(session: RpcRequester): AttachmentUploadTransport {
  return {
    async put({ ticket, bytes, signal }) {
      for (let offset = 0; ; offset += HELD_FILE_RANGE_BYTES) {
        signal?.throwIfAborted()
        const end = offset + HELD_FILE_RANGE_BYTES
        const last = end >= bytes.size
        const piece = new Uint8Array(await bytes.slice(offset, end).arrayBuffer())
        try {
          const body = await session.request(ProductMethod.AttachmentWrite, {
            ticket,
            offset,
            data: base64(piece),
            last,
          })
          if (last || (body as { received?: unknown }).received !== end)
            return { status: 200, body: stored(body) }
        } catch (cause) {
          if (!(cause instanceof NessaRpcError)) throw cause
          const code = refusedAs(cause.code)
          if (uploadRefusal({ code }) === "unexpected_response") throw cause
          return { status: 422, body: { code } }
        }
      }
    },
  }
}

function stored(answer: unknown): unknown {
  const { digest, mimeType, size } = (answer ?? {}) as Record<string, unknown>
  return { digest, mimeType, size }
}
