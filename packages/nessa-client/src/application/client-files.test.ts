import { createHash } from "node:crypto"
import { readFileSync } from "node:fs"
import { expect, it, vi } from "vitest"

import { bounds } from "../generated/product.js"
import type { ArtifactsReadParams } from "../generated/product.js"
import { ManualClock } from "../ports/testing/manual-clock.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { UPLOAD_DEADLINE_MS } from "./attachment-upload.js"
import { CallFailed, Refusal } from "./call-errors.js"
import { clientFiles, FileMismatch, type FileParts } from "./client-files.js"
import {
  HELD_FILE_BUSY_RETRY_DELAYS_MS,
  HELD_FILE_RANGE_BYTES,
} from "./held-file-read.js"
import { refusalCode } from "./refusal-code.js"
import { NessaSessionUnavailableError } from "./managed-session.js"

const ticket = "cd".repeat(32)
const pageTicket = "a".repeat(43)
const bytes = new Blob(["raw"])
const stored = { digest: `sha256:${"ef".repeat(32)}`, mediaType: "image/jpeg", size: 2 }
const page = new TextEncoder().encode("<!doctype html>")
const sha256 = (value: Uint8Array) => createHash("sha256").update(value).digest("hex")
const described = { ticket: pageTicket, size: page.byteLength, sha256: sha256(page) }
const image = { ticket, mediaType: "image/heic", bytes }

const artifactId = "ab".repeat(16)
const sized = (size: number) =>
  Object.defineProperty(new Blob([]), "size", { value: size })

const neverAsked = () => Promise.reject(new Error("The test expected no request"))

function files(parts: Partial<FileParts> = {}) {
  const clock = new ManualClock()
  return {
    clock,
    files: clientFiles({
      upload: { put: neverAsked },
      resources: { get: neverAsked },
      readRange: neverAsked,
      clock,
      ...parts,
    }),
  }
}

const failure = (work: Promise<unknown>) =>
  work.then(
    () => undefined,
    (error: unknown) => error,
  )

const content = (count: number) =>
  Uint8Array.from({ length: count }, (_, index) => (index * 7 + 3) % 251)
const named = (value: Uint8Array) => ({
  sessionId: "00000000-0000-4000-8000-000000000001",
  digest: `sha256:${sha256(value)}`,
  mediaType: "application/pdf",
  size: value.byteLength,
})
const holding = (value: Uint8Array) =>
  vi.fn(async ({ offset, maxBytes }: ArtifactsReadParams) => ({
    offset,
    data: Buffer.from(value.subarray(offset, offset + maxBytes)).toString("base64"),
  }))
const refusedRead = (code: string) =>
  new Refusal("artifacts.read", code, "no", {
    message: code,
    listed: true,
    cause: new NessaRpcError(code, code),
  })
const busy = () => refusedRead("busy")

it("[GROUPS-009|test|upload-ends-once] sends the bytes with their ticket and answers what was stored", async () => {
  const put = vi.fn(async () => ({ status: 200, body: stored }))
  const { files: client, clock } = files({ upload: { put } })
  await expect(client.upload(image)).resolves.toEqual(stored)
  expect(put).toHaveBeenCalledExactlyOnceWith({
    ticket,
    mimeType: "image/heic",
    bytes,
    signal: expect.any(AbortSignal),
  })
  expect(clock.waiting).toBe(0)
})

it("[GROUPS-009|test|upload-ends-once] tells a refusal by its code, and `applied` only as the gateway says it", async () => {
  const refused = async (status: number, body: unknown) =>
    failure(
      files({ upload: { put: async () => ({ status, body }) } }).files.upload(image),
    )
  const large = await refused(413, { code: "image_too_large" })
  expect(large).toBeInstanceOf(Refusal)
  expect(large).toMatchObject({
    code: "image_too_large",
    applied: "unknown",
    listed: true,
    details: { status: 413 },
  })
  expect(refusalCode(large)).toBe("image_too_large")
  const unnamed = new Refusal("issues.follow", "", "no", { message: "", listed: false })
  expect(refusalCode(unnamed)).toBeUndefined()
  expect(refusalCode(new Error("Not added", { cause: large }))).toBe("image_too_large")
  expect(await refused(503, { code: "audit_unavailable", applied: "no" })).toMatchObject({
    code: "audit_unavailable",
    applied: "no",
  })
  for (const [status, body] of [
    [500, { code: "out_of_cheese" }],
    [502, undefined],
    [204, undefined],
    [500, stored],
    [200, { ...stored, size: 0 }],
    [200, { ...stored, url: "https://elsewhere" }],
  ] as const) {
    const error = await refused(status, body)
    expect(error).toBeInstanceOf(CallFailed)
    expect(error).toMatchObject({ reason: "unreadable", applied: "unknown" })
    expect((error as Error).cause).toBeInstanceOf(Error)
    expect(String((error as Error).cause)).not.toContain(ticket)
  }
})

it("[GROUPS-009|test|upload-ends-once] says why an upload got no answer, and stops it", async () => {
  let ending: AbortSignal | undefined
  const silent = {
    put: vi.fn(({ signal }: { signal?: AbortSignal }) => {
      ending = signal
      return new Promise<never>(() => {})
    }),
  }
  const late = files({ upload: silent })
  const timedOut = failure(late.files.upload(image))
  await late.clock.advance(UPLOAD_DEADLINE_MS)
  expect(await timedOut).toMatchObject({ reason: "timed_out", applied: "unknown" })
  expect(ending?.aborted).toBe(true)

  const caller = new AbortController()
  const left = failure(files({ upload: silent }).files.upload(image, caller))
  caller.abort()
  expect(await left).toMatchObject({ reason: "cancelled", applied: "unknown" })
  expect(ending?.aborted).toBe(true)

  silent.put.mockClear()
  const unsent = failure(files({ upload: silent }).files.upload(image, caller))
  expect(await unsent).toMatchObject({ reason: "cancelled", applied: "no" })
  expect(silent.put).not.toHaveBeenCalled()

  const cause = new TypeError("Failed to fetch")
  const lost = files({ upload: { put: () => Promise.reject(cause) } })
  expect(await failure(lost.files.upload(image))).toMatchObject({
    reason: "lost",
    applied: "unknown",
    cause,
  })
  const away = files({
    upload: { put: () => Promise.reject(new NessaSessionUnavailableError()) },
  })
  expect(await failure(away.files.upload(image))).toMatchObject({
    reason: "not_connected",
    applied: "no",
  })
})

it("[GROUPS-009|test|refused-before-sending] sends nothing that could not be what was meant", async () => {
  const { files: client } = files()
  const held = named(content(1))
  for (const wrong of [
    client.upload({ ...image, ticket: "not-a-ticket" }),
    client.upload({ ...image, mediaType: "image/png; q=1" }),
    client.upload({ ...image, bytes: new Blob([]) }),
    client.upload({ ...image, bytes: sized(bounds.maxUploadBytes + 1) }),
    client.read({ ...held, sessionId: "x" }),
    client.read({ ...held, artifactId }),
    client.read({ ...held, sessionId: undefined }),
    client.read({ ...held, sessionId: undefined, artifactId: "x" }),
    client.read({ ...held, digest: "nope" }),
    client.read({ ...held, mediaType: "image/png; q=1" }),
    client.read({ ...held, size: 0 }),
    client.read({ ...held, size: bounds.maxUploadBytes + 1 }),
    client.readAppResource({ ...described, ticket: `${pageTicket}\n` }),
    client.readAppResource({ ...described, size: bounds.maxMcpResourceBytes + 1 }),
    client.readAppResource({ ...described, sha256: "ab" }),
  ])
    expect(await failure(wrong)).toBeInstanceOf(TypeError)
})

it("[GROUPS-009|test|app-page-as-described] hands an app's page over only when it is the one described", async () => {
  const answering = (status: number, answer: Uint8Array<ArrayBuffer>) =>
    files({ resources: { get: async () => ({ status, bytes: answer }) } }).files
  await expect(answering(200, page).readAppResource(described)).resolves.toEqual(page)
  const outcome = (status: number, answer: Uint8Array<ArrayBuffer>) =>
    failure(answering(status, answer).readAppResource(described))
  expect(await outcome(404, new Uint8Array())).toMatchObject({
    name: "Refusal",
    code: "not_found",
    applied: "unknown",
  })
  expect(await outcome(503, new Uint8Array())).toMatchObject({
    name: "Refusal",
    code: "unavailable",
  })
  const changed = page.slice()
  changed[0] = 0
  for (const error of [
    await outcome(500, new Uint8Array()),
    await outcome(200, page.slice(1)),
    await outcome(200, changed),
  ])
    expect(error).toMatchObject({
      name: "CallFailed",
      reason: "unreadable",
      applied: "unknown",
    })
  const longer = { ...described, size: described.size + 1 }
  expect(await failure(answering(200, page).readAppResource(longer))).toMatchObject({
    name: "CallFailed",
    reason: "unreadable",
  })
})

it("[GROUPS-009|test|upload-ends-once] sends a file at exactly the contract's bound", async () => {
  const put = vi.fn(async () => ({ status: 200, body: stored }))
  const largest = { ...image, bytes: sized(bounds.maxUploadBytes) }
  await expect(files({ upload: { put } }).files.upload(largest)).resolves.toEqual(stored)
})

it("[GROUPS-009|test|app-page-as-described] stops for a caller who leaves, also while the page is checked", async () => {
  let ending: AbortSignal | undefined
  const get = vi.fn(({ signal }: { signal?: AbortSignal }) => {
    ending = signal
    return new Promise<never>(() => {})
  })
  const caller = new AbortController()
  const left = failure(
    files({ resources: { get } }).files.readAppResource(described, caller),
  )
  caller.abort()
  expect(await left).toMatchObject({ reason: "cancelled", applied: "unknown" })
  expect(ending?.aborted).toBe(true)

  const late = new AbortController()
  const digest = vi.spyOn(crypto.subtle, "digest").mockImplementationOnce(async () => {
    late.abort()
    return createHash("sha256").update(page).digest().buffer as ArrayBuffer
  })
  const answered = files({
    resources: { get: async () => ({ status: 200, bytes: page }) },
  })
  expect(await failure(answered.files.readAppResource(described, late))).toMatchObject({
    reason: "cancelled",
  })
  digest.mockRestore()
})

it("[GROUPS-009|test|app-page-as-described] gives up on a page when its ticket has run out", async () => {
  const get = vi.fn(() => new Promise<never>(() => {}))
  const { files: client, clock } = files({ resources: { get } })
  const ended = failure(client.readAppResource(described))
  expect(get).toHaveBeenCalledExactlyOnceWith({
    ticket: pageTicket,
    maxBytes: described.size,
    signal: expect.any(AbortSignal),
  })
  await clock.advance(bounds.mcpResourceTicketMs)
  expect(await ended).toMatchObject({ reason: "timed_out" })
})

it("asks for the contract's largest range", () => {
  const contract = new URL(
    "../../../../protocol/product/areas/work/schema.json",
    import.meta.url,
  )
  const schema = JSON.parse(readFileSync(contract, "utf8"))
  expect(schema.$defs.ArtifactsReadParams.properties.maxBytes.maximum).toBe(
    HELD_FILE_RANGE_BYTES,
  )
})

it.each([1, HELD_FILE_RANGE_BYTES, 2 * HELD_FILE_RANGE_BYTES + 1000])(
  "[GROUPS-009|test|held-file-as-named] reads a file of %i bytes in ranges, in order",
  async (count) => {
    const value = content(count)
    const readRange = holding(value)
    const file = await files({ readRange }).files.read(named(value))
    expect(file.type).toBe("application/pdf")
    expect(new Uint8Array(await file.arrayBuffer())).toEqual(value)
    expect(readRange.mock.calls.map(([range]) => range)).toEqual(
      Array.from({ length: Math.ceil(count / HELD_FILE_RANGE_BYTES) }, (_, index) => ({
        ...named(value),
        offset: index * HELD_FILE_RANGE_BYTES,
        maxBytes: HELD_FILE_RANGE_BYTES,
      })),
    )
  },
)

it("[GROUPS-009|test|held-file-as-named] names the file and nothing else the caller's object holds", async () => {
  const value = content(3)
  const { sessionId: _, ...file } = named(value)
  const readRange = holding(value)
  const shown = { ...file, artifactId, title: "Plan" }
  await files({ readRange }).files.read(shown)
  expect(readRange).toHaveBeenCalledExactlyOnceWith(
    { ...file, artifactId, offset: 0, maxBytes: HELD_FILE_RANGE_BYTES },
    {},
  )
})

it("[GROUPS-009|test|held-file-as-named] hands over nothing when the bytes are not the ones named", async () => {
  const value = content(100)
  const other = { ...named(value), digest: `sha256:${"0".repeat(64)}` }
  const error = await failure(files({ readRange: holding(value) }).files.read(other))
  expect(error).toBeInstanceOf(CallFailed)
  expect(error).toMatchObject({ method: "artifacts.read", reason: "unreadable" })
  expect((error as Error).cause).toBeInstanceOf(FileMismatch)
})

it("[GROUPS-009|test|busy-range-asked-again] asks a busy range again after each wait, and starts over for the next", async () => {
  const value = content(HELD_FILE_RANGE_BYTES + 1)
  const held = holding(value)
  const answers = [busy, busy, busy, undefined, busy, busy, busy, undefined]
  const readRange = vi.fn(async (range: ArtifactsReadParams) => {
    const refusal = answers.shift()
    if (refusal) throw refusal()
    return held(range)
  })
  const { files: client, clock } = files({ readRange })
  const read = client.read(named(value))
  for (const wait of [
    ...HELD_FILE_BUSY_RETRY_DELAYS_MS,
    ...HELD_FILE_BUSY_RETRY_DELAYS_MS,
  ]) {
    await vi.waitFor(() => expect(clock.waiting).toBe(1))
    await clock.advance(wait - 1)
    expect(clock.waiting).toBe(1)
    await clock.advance(1)
  }
  expect(new Uint8Array(await (await read).arrayBuffer())).toEqual(value)
  expect(readRange).toHaveBeenCalledTimes(8)
})

it("[GROUPS-009|test|busy-range-asked-again] ends as busy after the last wait, and at once on any other refusal", async () => {
  const always = vi.fn(() => Promise.reject(busy()))
  const { files: client, clock } = files({ readRange: always })
  const ended = failure(client.read(named(content(1))))
  for (const wait of HELD_FILE_BUSY_RETRY_DELAYS_MS) {
    await vi.waitFor(() => expect(clock.waiting).toBe(1))
    await clock.advance(wait)
  }
  expect(await ended).toMatchObject({ code: "busy" })
  expect(always).toHaveBeenCalledTimes(HELD_FILE_BUSY_RETRY_DELAYS_MS.length + 1)

  const gone = refusedRead("attachment_not_found")
  const once = vi.fn(() => Promise.reject(gone))
  expect(await failure(files({ readRange: once }).files.read(named(content(1))))).toBe(
    gone,
  )
  expect(once).toHaveBeenCalledOnce()
})

it("[GROUPS-009|test|busy-range-asked-again] stops waiting when the caller leaves", async () => {
  const caller = new AbortController()
  const readRange = vi.fn(() => Promise.reject(busy()))
  const { files: client, clock } = files({ readRange })
  const ended = failure(client.read(named(content(1)), caller))
  await vi.waitFor(() => expect(clock.waiting).toBe(1))
  caller.abort()
  expect(await ended).toMatchObject({ reason: "cancelled", applied: "no" })
  expect(clock.waiting).toBe(0)
  expect(readRange).toHaveBeenCalledExactlyOnceWith(expect.anything(), {
    signal: caller.signal,
  })
})

it("[GROUPS-009|test|held-file-as-named] hands over nothing to a caller who left as the last range came", async () => {
  const value = content(10)
  const held = holding(value)
  const caller = new AbortController()
  const readRange = (range: ArtifactsReadParams) => {
    caller.abort()
    return held(range)
  }
  expect(
    await failure(files({ readRange }).files.read(named(value), caller)),
  ).toMatchObject({ reason: "cancelled" })
})
