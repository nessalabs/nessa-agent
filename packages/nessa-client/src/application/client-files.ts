import { appliedOf, type Applied, type CallFailure } from "../domain/model/call.js"
import { bounds } from "../generated/product.js"
import type { ArtifactsReadParams, ArtifactsReadResult } from "../generated/product.js"
import type { AttachmentUploadTransport } from "../ports/attachment-upload.js"
import type { Clock } from "../ports/clock.js"
import type { McpResourceTransport } from "../ports/mcp-resource-fetch.js"
import {
  artifactReadRange,
  MAX_UPLOAD_BYTES,
  storedAttachment,
  validArtifactId,
  validDigest,
  validMediaType,
  validSize,
  validUploadTicket,
  type StoredAttachment,
} from "../protocol/attachment-validate.js"
import { conversationIdPattern } from "../protocol/conversation-validate.js"
import {
  validResourceDigest,
  validResourceSize,
  validResourceTicket,
} from "../protocol/mcp-app-validate.js"
import { UPLOAD_DEADLINE_MS, uploadRefusal } from "./attachment-upload.js"
import { CallFailed, Refusal } from "./call-errors.js"
import { requestWithin } from "./gateway-http.js"
import {
  HELD_FILE_BUSY_RETRY_DELAYS_MS,
  HELD_FILE_RANGE_BYTES,
} from "./held-file-read.js"
import { NessaSessionUnavailableError } from "./managed-session.js"
import { refusalCode } from "./refusal-code.js"
import { sha256Hex } from "./sha256-hex.js"
import { wait } from "./wait.js"

export type FileOptions = { readonly signal?: AbortSignal }

export type FileUpload = {
  readonly ticket: string
  readonly mediaType: string
  readonly bytes: Blob
}

export type HeldFileParams = Omit<ArtifactsReadParams, "offset" | "maxBytes">

export type AppResourceParams = {
  readonly ticket: string
  readonly size: number
  readonly sha256: string
}

export class FileMismatch extends Error {
  constructor() {
    super("The bytes are not the ones named")
    this.name = "FileMismatch"
  }
}

export interface ChatFiles {
  upload(file: FileUpload, options?: FileOptions): Promise<StoredAttachment>
  read(file: HeldFileParams, options?: FileOptions): Promise<Blob>
}

export interface ClientFiles extends ChatFiles {
  readAppResource(
    resource: AppResourceParams,
    options?: FileOptions,
  ): Promise<Uint8Array<ArrayBuffer>>
}

export type ChatFileParts = {
  readonly upload: AttachmentUploadTransport
  readonly readRange: (
    range: ArtifactsReadParams,
    options: FileOptions,
  ) => Promise<ArtifactsReadResult>
  readonly clock: Clock
}

export type FileParts = ChatFileParts & { readonly resources: McpResourceTransport }

const UPLOAD = "PUT /attachments"
const RESOURCE = "GET /mcp-resources"
const READ = "artifacts.read"

const failed = (method: string, reason: CallFailure, applied: Applied, cause?: unknown) =>
  new CallFailed(method, reason, applied, { cause })

function overHttp<Reply>(
  method: string,
  deadlineMs: number,
  clock: Clock,
  signal: AbortSignal | undefined,
  send: (signal: AbortSignal) => Promise<Reply>,
): Promise<Reply> {
  let applied: Applied = "no"
  return requestWithin(
    (ending) => {
      applied = "unknown"
      return send(ending)
    },
    signal,
    clock.after.bind(clock),
    deadlineMs,
    {
      aborted: () => failed(method, "cancelled", applied, signal?.reason),
      timeout: () => failed(method, "timed_out", applied),
      unreachable: (cause) => {
        if (cause instanceof Refusal || cause instanceof CallFailed) return cause
        return cause instanceof NessaSessionUnavailableError
          ? failed(method, "not_connected", "no", cause)
          : failed(method, "lost", applied, cause)
      },
    },
  )
}

function refusedOverHttp(method: string, code: string, status: number, said?: unknown) {
  return new Refusal(method, code, appliedOf(said), {
    message: `${method} was refused (${code})`,
    listed: true,
    details: { status },
  })
}

const unreadable = (method: string, applied: Applied, problem: string) =>
  failed(method, "unreadable", applied, new Error(problem))

const mismatched = (method: string, applied: Applied) =>
  failed(method, "unreadable", applied, new FileMismatch())

function heldFile(file: HeldFileParams): HeldFileParams {
  const {
    sessionId: conversationId,
    artifactId,
    digest,
    mediaType: mimeType,
    size,
  } = file
  if ((conversationId === undefined) === (artifactId === undefined))
    throw new TypeError("Name a conversation or an artifact, and not both")
  if (conversationId !== undefined && !conversationIdPattern.test(conversationId))
    throw new TypeError("Conversation ID must be a canonical lowercase UUID")
  if (artifactId !== undefined && !validArtifactId(artifactId))
    throw new TypeError("Artifact ID must be 32 lowercase hexadecimal digits")
  if (!validDigest(digest))
    throw new TypeError("Digest must be sha256: and 64 lowercase hexadecimal digits")
  if (!validMediaType(mimeType))
    throw new TypeError("Media type must be lowercase, without parameters")
  if (!validSize(size, MAX_UPLOAD_BYTES))
    throw new TypeError(`Size must be 1-${MAX_UPLOAD_BYTES} bytes`)
  const holder =
    conversationId === undefined ? { artifactId } : { sessionId: conversationId }
  return { ...holder, digest, mediaType: mimeType, size }
}

export function chatFiles({ upload, readRange, clock }: ChatFileParts): ChatFiles {
  async function rangeWhenFree(range: ArtifactsReadParams, options: FileOptions) {
    for (let tried = 0; ; tried++) {
      try {
        return await readRange(range, options)
      } catch (error) {
        const delay = HELD_FILE_BUSY_RETRY_DELAYS_MS[tried]
        if (refusalCode(error) !== "busy" || delay === undefined) throw error
        await wait(clock, delay, options.signal).catch((reason: unknown) => {
          throw failed(READ, "cancelled", "no", reason)
        })
      }
    }
  }
  return Object.freeze({
    async upload(
      { ticket, mediaType: mimeType, bytes }: FileUpload,
      { signal }: FileOptions = {},
    ) {
      if (!validUploadTicket(ticket))
        throw new TypeError("Upload ticket must be 64 lowercase hexadecimal digits")
      if (!validMediaType(mimeType))
        throw new TypeError("Media type must be lowercase, without parameters")
      if (!validSize(bytes.size, MAX_UPLOAD_BYTES))
        throw new TypeError(`Upload must contain 1-${MAX_UPLOAD_BYTES} bytes`)
      const { status, body } = await overHttp(
        UPLOAD,
        UPLOAD_DEADLINE_MS,
        clock,
        signal,
        (ending) => upload.put({ ticket, mimeType, bytes, signal: ending }),
      )
      if (status !== 200) {
        const code = uploadRefusal(body)
        if (code === "unexpected_response")
          throw unreadable(UPLOAD, "unknown", `The gateway answered ${status}`)
        throw refusedOverHttp(
          UPLOAD,
          code,
          status,
          (body as { applied?: unknown }).applied,
        )
      }
      try {
        return storedAttachment(body)
      } catch (cause) {
        throw failed(UPLOAD, "unreadable", "unknown", cause)
      }
    },
    async read(file: HeldFileParams, options: FileOptions = {}) {
      const asked = heldFile(file)
      const { size, digest, mediaType: mimeType } = asked
      const { signal } = options
      const bytes = new Uint8Array(size)
      for (let offset = 0; offset < size; offset += HELD_FILE_RANGE_BYTES) {
        const range = { ...asked, offset, maxBytes: HELD_FILE_RANGE_BYTES }
        const answer = await rangeWhenFree(range, signal ? { signal } : {})
        const length = Math.min(HELD_FILE_RANGE_BYTES, size - offset)
        bytes.set(artifactReadRange(answer, offset, length), offset)
      }
      const actual = `sha256:${await sha256Hex(bytes)}`
      if (signal?.aborted) throw failed(READ, "cancelled", "no", signal.reason)
      if (actual !== digest) throw mismatched(READ, "no")
      return new Blob([bytes], { type: mimeType })
    },
  })
}

export function clientFiles({ resources, clock, ...parts }: FileParts): ClientFiles {
  return Object.freeze({
    ...chatFiles({ ...parts, clock }),
    async readAppResource(
      { ticket, size, sha256 }: AppResourceParams,
      { signal }: FileOptions = {},
    ) {
      if (!validResourceTicket(ticket))
        throw new TypeError("Resource ticket must be 43 base64url characters")
      if (!validResourceSize(size))
        throw new TypeError(`Resource size must be 0-${bounds.maxMcpResourceBytes} bytes`)
      if (!validResourceDigest(sha256))
        throw new TypeError("Resource sha256 must be 64 lowercase hexadecimal digits")
      const { status, bytes } = await overHttp(
        RESOURCE,
        bounds.mcpResourceTicketMs,
        clock,
        signal,
        (ending) => resources.get({ ticket, maxBytes: size, signal: ending }),
      )
      if (status === 404) throw refusedOverHttp(RESOURCE, "not_found", status)
      if (status === 503) throw refusedOverHttp(RESOURCE, "unavailable", status)
      if (status !== 200)
        throw unreadable(RESOURCE, "unknown", `The gateway answered ${status}`)
      const asDescribed = bytes.byteLength === size && (await sha256Hex(bytes)) === sha256
      if (signal?.aborted) throw failed(RESOURCE, "cancelled", "unknown", signal.reason)
      if (!asDescribed) throw mismatched(RESOURCE, "unknown")
      return bytes
    },
  })
}
