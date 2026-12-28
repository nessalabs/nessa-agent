export type AttachmentUploadRequest = {
  ticket: string
  mimeType: string
  bytes: Blob
  signal?: AbortSignal
}

export type AttachmentUploadReply = { status: number; body: unknown }

export interface AttachmentUploadTransport {
  put(upload: AttachmentUploadRequest): Promise<AttachmentUploadReply>
}
