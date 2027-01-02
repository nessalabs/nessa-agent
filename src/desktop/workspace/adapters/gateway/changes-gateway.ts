import {
  fromBase64,
  refusalCode,
  refusalDetails,
  type ChangesErrorDetails,
  type ChangesReadFileResult,
  type ChangesListResult,
  type ChangesTurn,
  type ClientGroups,
} from "@nessa/client/internal"
import type { ChangesSource } from "../../application/ports"
import type {
  ChangedFile,
  ChangeGuide,
  GuideAnswer,
  ReadAnswer,
  Side,
  SideAnswer,
} from "../../model/changes"
import type { ChangedTurn } from "../../model/changed-turns"
import type { ChatIds } from "../../model/chat-place"

export type ChangesCalls = {
  readonly sessions: Pick<
    ClientGroups["sessions"],
    "listChanges" | "listChangeTurns" | "readChangeFile" | "getChangeGuide"
  >
}

export const rangeBytes = 32_768

export function changesGateway(
  connected: (gatewayId: string) => Promise<ChangesCalls>,
  { runsOn, knownAs }: Pick<ChatIds, "runsOn" | "knownAs">,
): ChangesSource {
  const reach = async (sessionId: string) => {
    const { gatewayId, rawId } = runsOn(sessionId)
    return { sessions: (await connected(gatewayId)).sessions, sessionId: rawId }
  }
  return {
    async glance({ gatewayId, rawId }) {
      const { sessions } = await connected(gatewayId)
      return refused(async () => {
        const first = await sessions.listChanges({ sessionId: rawId })
        if (first.state !== "ready") return { state: first.state }
        const { repository, totals, truncated } = readyPage(first)
        return { state: "ready", repository, totals, truncated }
      })
    },
    async turns(sessionId) {
      const { sessions, sessionId: conversationId } = await reach(sessionId)
      return refused(async () => {
        const told = await sessions.listChangeTurns({ sessionId: conversationId })
        return { turns: told.items.map(changedTurn), isKeeping: told.keeping }
      })
    },
    async read(sessionId, turnId) {
      const { gatewayId } = runsOn(sessionId)
      const { sessions, sessionId: conversationId } = await reach(sessionId)
      const of = turnId === null ? {} : { turnId }
      const read = await refused(() =>
        readListing(sessions, { sessionId: conversationId, ...of }),
      )
      if (read.state !== "ready" || !read.others) return read
      const items = read.others.items.map(({ path, sessionId: other }) =>
        other === undefined ? { path } : { path, sessionId: knownAs(gatewayId, other) },
      )
      return { ...read, others: { files: read.others.files, items } }
    },
    async file(sessionId, version, file, side) {
      const { sessions, sessionId: conversationId } = await reach(sessionId)
      return refused(() => readSide(sessions, conversationId, version, file, side))
    },
    async guide(sessionId) {
      const { sessions, sessionId: conversationId } = await reach(sessionId)
      return refused(async () =>
        guideFrom(await sessions.getChangeGuide({ sessionId: conversationId })),
      )
    },
  }
}

function changedTurn(turn: ChangesTurn): ChangedTurn {
  return {
    turnId: turn.turnId,
    changed: turn.changed ?? null,
    others: turn.others ?? 0,
    isWhole: !turn.truncated,
  }
}

async function readListing(
  sessions: ChangesCalls["sessions"],
  of: { readonly sessionId: string; readonly turnId?: string },
): Promise<ReadAnswer> {
  const first = await sessions.listChanges(of)
  if (first.state !== "ready") return { state: first.state }
  const head = readyPage(first)
  const files: ChangedFile[] = [...head.files]
  let next = first.next
  while (next !== undefined) {
    const page = await sessions.listChanges({
      ...of,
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
    ...(first.others ? { others: first.others } : {}),
  }
}

function readyPage(page: ChangesListResult) {
  const { version, root, repository, items: files, totals, truncated } = page
  if (
    version === undefined ||
    root === undefined ||
    repository === undefined ||
    files === undefined ||
    totals === undefined ||
    truncated === undefined
  )
    throw new TypeError("Invalid changes.list answer")
  return { version, root, repository, files, totals, truncated }
}

async function readSide(
  sessions: ChangesCalls["sessions"],
  conversationId: string,
  version: string,
  file: ChangedFile,
  side: Side,
): Promise<SideAnswer> {
  const chunks: Uint8Array[] = []
  let offset = 0
  for (;;) {
    const range = await sessions.readChangeFile({
      sessionId: conversationId,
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
      throw new TypeError("Invalid changes.readFile answer")
    chunks.push(bytes)
    offset += bytes.length
    if (offset >= size) break
  }
  return textOf(chunks)
}

function sideFrom(range: ChangesReadFileResult): SideAnswer {
  switch (range.state) {
    case "tooLarge":
      return { state: "tooLarge", limit: range.limit ?? 0 }
    case "binary":
    case "changed":
    case "missing":
    case "moved":
      return { state: range.state }
    case "ready":
      throw new TypeError("Invalid changes.readFile answer")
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
    if (refusalCode(error) === "changes_git_unavailable")
      throw new Error("Git 2.44 or newer is not installed where this chat's folder is.", {
        cause: error,
      })
    const said = saidOf(refusalDetails(error))
    if (said !== undefined) throw new Error(said, { cause: error })
    throw error
  }
}

function saidOf(details: unknown): string | undefined {
  if (typeof details !== "object" || details === null) return undefined
  const { message } = details as Partial<ChangesErrorDetails>
  return typeof message === "string" && message !== "" ? message : undefined
}
