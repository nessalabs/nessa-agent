import type {
  McpResourceReply,
  McpResourceTransport,
} from "../ports/mcp-resource-fetch.js"

export type ResourceFetch = (
  url: string,
  init: {
    method: "GET"
    headers: Record<string, string>
    credentials: "omit"
    redirect: "error"
    cache: "no-store"
    signal?: AbortSignal
  },
) => Promise<{ status: number; body: ReadableStream<Uint8Array> | null }>

const TICKET_HEADER = "x-nessa-resource-ticket"

export function fetchMcpResource(
  url: string,
  fetch: ResourceFetch,
): McpResourceTransport {
  return {
    async get({ ticket, maxBytes, signal }): Promise<McpResourceReply> {
      const response = await fetch(url, {
        method: "GET",
        headers: { [TICKET_HEADER]: ticket },
        credentials: "omit",
        redirect: "error",
        cache: "no-store",
        signal,
      })
      if (response.status !== 200) {
        await response.body?.cancel().catch(() => {})
        return { status: response.status, bytes: new Uint8Array() }
      }
      return { status: 200, bytes: await readAtMost(response.body, maxBytes + 1) }
    },
  }
}

async function readAtMost(
  body: ReadableStream<Uint8Array> | null,
  limit: number,
): Promise<Uint8Array<ArrayBuffer>> {
  if (!body) return new Uint8Array()
  const reader = body.getReader()
  const chunks: Uint8Array[] = []
  let length = 0
  while (length < limit) {
    const { done, value } = await reader.read()
    if (done) break
    chunks.push(value)
    length += value.byteLength
  }
  if (length >= limit) await reader.cancel().catch(() => {})
  const bytes = new Uint8Array(Math.min(length, limit))
  let offset = 0
  for (const chunk of chunks) {
    const part = chunk.subarray(0, bytes.byteLength - offset)
    bytes.set(part, offset)
    offset += part.byteLength
  }
  return bytes
}
