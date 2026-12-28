export type McpResourceRequest = {
  ticket: string
  maxBytes: number
  signal?: AbortSignal
}

export type McpResourceReply = { status: number; bytes: Uint8Array<ArrayBuffer> }

export interface McpResourceTransport {
  get(request: McpResourceRequest): Promise<McpResourceReply>
}
