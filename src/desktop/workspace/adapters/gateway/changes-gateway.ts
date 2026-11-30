/**
 * The `ChangesSource` over a gateway's `client.changes`: a listing read page by
 * page into one answer, a side read range by range into one text, and the
 * guide kept for the folder's repository. A session's id names its gateway and
 * its conversation (`gateway-id.ts`).
 */
import {
  NessaRpcError,
  type ChangesApi,
  type ChangesFileResult,
  type ChangesReadResult,
} from "@nessa/client"
import type { ChangesSource } from "../../application/ports"
import type {
  ChangedFile,
  ChangeGuide,
  GuideAnswer,
  ReadAnswer,
  Side,
  SideAnswer,
} from "../../model/changes"
import { parseQualifiedId } from "../../model/gateway-id"

export interface ChangesClient {
  readonly changes: Pick<ChangesApi, "read" | "file" | "guideRead">
}

export const rangeBytes = 32_768

export function asChangesClient(client: object): ChangesClient {
  const candidate = client as Partial<ChangesClient>
  if (candidate.changes === undefined)
    throw new Error("This gateway cannot read a chat's changes.")
  return candidate as ChangesClient
}

export function changesGateway(
  client: (gatewayId: string) => Promise<ChangesClient>,
): ChangesSource {
  const reach = async (sessionId: string) => {
    const { gatewayId, rawId } = parseQualifiedId(sessionId)
    return { changes: (await client(gatewayId)).changes, conversationId: rawId }
  }
  return {
    async read(sessionId) {
      const { changes, conversationId } = await reach(sessionId)
      return refused(() => readListing(changes, conversationId))
    },
    async file(sessionId, version, file, side) {
      const { changes, conversationId } = await reach(sessionId)
      return refused(() => readSide(changes, conversationId, version, file, side))
    },
    async guide(sessionId) {
      const { changes, conversationId } = await reach(sessionId)
      return refused(async () => guideFrom(await changes.guideRead({ conversationId })))
    },
  }
}

async function readListing(
  changes: ChangesClient["changes"],
  conversationId: string,
): Promise<ReadAnswer> {
  const first = await changes.read({ conversationId })
  if (first.state !== "ready") return { state: first.state }
  const head = readyPage(first)
  const files: ChangedFile[] = [...head.files]
  let next = first.next
  while (next !== undefined) {
    const page = await changes.read({
      conversationId,
      page: { version: head.version, offset: next },
    })
    if (page.state !== "ready" || page.version !== head.version) return { state: "moved" }
    files.push(...readyPage(page).files)
    next = page.next
  }
  return {
    state: "ready",
    version: head.version,
    root: head.root,
    repository: head.repository,
    files,
    totals: head.totals,
    truncated: head.truncated,
  }
}

function readyPage(page: ChangesReadResult) {
  const { version, root, repository, files, totals, truncated } = page
  if (
    version === undefined ||
    root === undefined ||
    repository === undefined ||
    files === undefined ||
    totals === undefined ||
    truncated === undefined
  )
    throw new TypeError("Invalid changes.read answer")
  return { version, root, repository, files, totals, truncated }
}

async function readSide(
  changes: ChangesClient["changes"],
  conversationId: string,
  version: string,
  file: ChangedFile,
  side: Side,
): Promise<SideAnswer> {
  const chunks: Uint8Array[] = []
  let offset = 0
  for (;;) {
    const range = await changes.file({
      conversationId,
      version,
      path: file.path,
      side,
      oldBlob: file.oldBlob,
      newBlob: file.newBlob,
      offset,
      maxBytes: rangeBytes,
    })
    if (range.state !== "ready") return sideFrom(range)
    const bytes = fromBase64(range.data ?? "")
    const size = range.size ?? 0
    if (range.offset !== offset || (bytes.length === 0 && offset < size))
      throw new TypeError("Invalid changes.file answer")
    chunks.push(bytes)
    offset += bytes.length
    if (offset >= size) break
  }
  return textOf(chunks)
}

function sideFrom(range: ChangesFileResult): SideAnswer {
  switch (range.state) {
    case "tooLarge":
      return { state: "tooLarge", limit: range.limit ?? 0 }
    case "binary":
    case "changed":
    case "missing":
    case "moved":
      return { state: range.state }
    case "ready":
      throw new TypeError("Invalid changes.file answer")
  }
}

function textOf(chunks: readonly Uint8Array[]): SideAnswer {
  const whole = new Uint8Array(chunks.reduce((sum, chunk) => sum + chunk.length, 0))
  let at = 0
  for (const chunk of chunks) {
    whole.set(chunk, at)
    at += chunk.length
  }
  try {
    return {
      state: "ready",
      text: new TextDecoder("utf-8", { fatal: true }).decode(whole),
    }
  } catch {
    return { state: "binary" }
  }
}

function fromBase64(data: string): Uint8Array {
  const raw = atob(data)
  const bytes = new Uint8Array(raw.length)
  for (let index = 0; index < raw.length; index += 1) bytes[index] = raw.charCodeAt(index)
  return bytes
}

function guideFrom(answer: {
  root?: string
  guide?: ChangeGuide
  version?: string
}): GuideAnswer | null {
  if (answer.root === undefined) return null
  return {
    root: answer.root,
    guide: answer.guide ?? null,
    version: answer.version ?? null,
  }
}

async function refused<T>(read: () => Promise<T>): Promise<T> {
  try {
    return await read()
  } catch (error) {
    if (error instanceof NessaRpcError && error.code === "changes_git_unavailable")
      throw new Error("Git 2.44 or newer is not installed where this chat's folder is.", {
        cause: error,
      })
    throw error
  }
}
