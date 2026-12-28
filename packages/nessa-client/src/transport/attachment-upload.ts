import type {
  AttachmentUploadReply,
  AttachmentUploadTransport,
} from "../ports/attachment-upload.js"

export type UploadFetch = (
  url: string,
  init: {
    method: "PUT"
    headers: Record<string, string>
    body: Blob
    credentials: "omit"
    redirect: "error"
    signal?: AbortSignal
  },
) => Promise<{ status: number; text(): Promise<string> }>

const TICKET_HEADER = "x-nessa-upload-ticket"
const MAX_ANSWER_CHARS = 1024

export function fetchAttachmentUpload(
  url: string,
  fetch: UploadFetch,
): AttachmentUploadTransport {
  return {
    async put({ ticket, mimeType, bytes, signal }): Promise<AttachmentUploadReply> {
      const response = await fetch(url, {
        method: "PUT",
        headers: { [TICKET_HEADER]: ticket, "content-type": mimeType },
        body: bytes,
        credentials: "omit",
        redirect: "error",
        signal,
      })
      return { status: response.status, body: await jsonBody(response) }
    },
  }
}

async function jsonBody(response: { text(): Promise<string> }): Promise<unknown> {
  try {
    const text = await response.text()
    return text.length > MAX_ANSWER_CHARS ? undefined : (JSON.parse(text) as unknown)
  } catch {
    return undefined
  }
}
