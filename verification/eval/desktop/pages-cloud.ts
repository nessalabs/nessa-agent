import type { IncomingMessage, ServerResponse } from "node:http"
import { startLiveRooms, type LiveRooms } from "./live-rooms.ts"
import { PretendKeyService } from "./pretend-key-service.ts"
import { cloudUser, startStandInCloud } from "./stand-in-cloud.ts"

const USERNAME = "eval-octo"
const OWNER = {
  member: `member_${"0".repeat(32)}`,
  revision: 1,
  role: "owner",
  state: "joined",
  account: cloudUser,
  name: USERNAME,
  here: true,
}

type StoredFile = {
  readonly digest: string
  readonly bytes: number
  readonly path: string
  readonly mediaType: string
}
type StoredRelease = {
  readonly release: string
  readonly createdBy: string
  readonly createdAtMs: number
  lastLiveAtMs: number | null
  readonly content: {
    readonly mode: string
    readonly key?: { readonly key: string; readonly version: number }
    readonly files: readonly StoredFile[]
  }
  missing: string[]
}
type StoredPage = {
  readonly view: {
    readonly page: string
    readonly kind: string
    address: string
    url: string
    mode: string
    readonly options: { readonly copies: boolean; readonly searchable: boolean }
    room: string
    standing: Record<string, unknown>
    readonly draft: null
    readonly stoppedByNessa: boolean
    revision: number
    readonly createdAtMs: number
  }
  live: { revision: number; together: boolean; anyone: string | null }
  key: object | null
  generation: number
  before: {
    readonly room: string
    readonly mode: string
    readonly key: object | null
  } | null
  waits: boolean
  readonly releases: StoredRelease[]
  readonly files: Map<string, Buffer>
}

type Access = { readonly mode: string; readonly name?: string }

export type PagesCloud = {
  writeConfig(directory: string): string
  readonly switches: readonly string[]
  readonly rooms: Pick<LiveRooms, "joined" | "joins" | "text" | "changes">
  roomOf(page: string): string
  readonly keys: PretendKeyService
  pages(): readonly { readonly page: string; readonly url: string }[]
  live(page: string): StoredRelease["content"] | undefined
  served(page: string, path: string): string | undefined
  loseNextSwitchAnswer(): void
  close(): Promise<void>
}

async function bodyOf(request: IncomingMessage): Promise<Buffer> {
  const parts: Buffer[] = []
  for await (const part of request) parts.push(part as Buffer)
  return Buffer.concat(parts)
}

function answer(response: ServerResponse, status: number, body?: unknown): void {
  response.writeHead(status, { "content-type": "application/json" })
  response.end(body === undefined ? undefined : JSON.stringify(body))
}

function refuse(response: ServerResponse, status: number, error: object): void {
  answer(response, status, { error: { message: "Refused.", ...error } })
}

export async function startPagesCloud(now: () => number): Promise<PagesCloud> {
  const pages = new Map<string, StoredPage>()
  const answers = new Map<string, unknown>()
  const switches: string[] = []
  const rooms = await startLiveRooms(now)
  const keys = new PretendKeyService(cloudUser)
  let losesNextSwitch = false
  let count = 0
  let pagesUrl = ""

  const nextId = (kind: string): string => `${kind}_${String(++count).padStart(32, "0")}`

  const placeFor = (access: Access) => {
    const address = `${access.name ?? "private"}-${USERNAME}`
    const url = `http://${address}.${new URL(pagesUrl).host}/`
    return { address, url, mode: access.mode, room: nextId("room") }
  }

  const create = (body: { kind: string; access: Access }) => {
    const page: StoredPage = {
      view: {
        page: nextId("page"),
        kind: body.kind,
        ...placeFor(body.access),
        options: { copies: false, searchable: false },
        standing: { state: "unpublished" },
        draft: null,
        stoppedByNessa: false,
        revision: 1,
        createdAtMs: now(),
      },
      live: { revision: 1, together: false, anyone: null },
      key: null,
      generation: 1,
      before: null,
      waits: false,
      releases: [],
      files: new Map(),
    }
    pages.set(page.view.page, page)
    return page.view
  }

  const start = (page: StoredPage, content: StoredRelease["content"]): StoredRelease => {
    const release: StoredRelease = {
      release: nextId("release"),
      createdBy: cloudUser,
      createdAtMs: now(),
      lastLiveAtMs: null,
      content,
      missing: [...new Set(content.files.map((file) => file.digest))].filter(
        (digest) => !page.files.has(digest),
      ),
    }
    page.releases.push(release)
    return release
  }

  const livePage = ({ view, live, key, generation, before, waits }: StoredPage) => ({
    page: view.page,
    room: view.room,
    ...live,
    mode: view.mode,
    key,
    generation,
    role: "owner",
    liveRole: "owner",
    waitsForContent: waits,
    ...(before === null ? {} : { movedFrom: before.room }),
  })

  const roomBefore = (page: StoredPage) => ({
    ...livePage(page),
    ...page.before,
    generation: 1,
    waitsForContent: false,
  })

  const changeMode = (page: StoredPage, access: Access) => {
    const { room, mode } = page.view
    page.before = { room, mode, key: page.key }
    page.waits = rooms.text(room) !== ""
    page.key = null
    page.generation = 1
    page.live = { ...page.live, revision: page.live.revision + 1 }
    page.releases.length = 0
    Object.assign(page.view, placeFor(access), { standing: { state: "unpublished" } })
    page.view.revision += 1
    return page.view
  }

  const inRoom = async (
    room: string,
    [what, digest]: readonly string[],
    request: IncomingMessage,
    response: ServerResponse,
  ): Promise<void> => {
    const page = [...pages.values()].find(
      ({ view, before }) => view.room === room || before?.room === room,
    )
    if (page === undefined) return refuse(response, 404, { code: "not_found" })
    const raw = await bodyOf(request)
    if (what === "content" && digest !== undefined) {
      if (request.method === "PUT")
        return answer(response, 200, rooms.upload(room, digest, raw))
      const bytes = rooms.uploaded(room, digest)
      if (bytes === undefined) return refuse(response, 404, { code: "not_found" })
      response.writeHead(200, { "content-type": "application/octet-stream" }).end(bytes)
      return
    }
    const body = JSON.parse(raw.toString("utf8"))
    const known = answers.get(body.requestId)
    if (known !== undefined) return answer(response, 200, known)
    if (body.revision !== page.live.revision || room !== page.view.room)
      return refuse(response, 409, { code: "changed", current: page.live.revision })
    page.live = { ...page.live, revision: page.live.revision + 1 }
    if (what === "key") {
      page.key = body.key
      const changed = livePage(page)
      answers.set(body.requestId, changed)
      return answer(response, 200, changed)
    }
    if (what !== "replace") return refuse(response, 404, { code: "not_found" })
    page.waits = false
    page.generation += 1
    const { requestId, content, key } = body
    rooms.replace(room, { requestId, content, key })
    const replaced = { replaced: null, page: livePage(page) }
    answers.set(requestId, replaced)
    answer(response, 200, replaced)
  }

  const handle = async (
    asked: URL,
    request: IncomingMessage,
    response: ServerResponse,
  ): Promise<void> => {
    const parts = asked.pathname.split("/").slice(1)
    if (parts[2] === "live" && parts[3] === "rooms")
      return inRoom(parts[4] ?? "", parts.slice(5), request, response)
    if (parts[2] === "live") {
      const page = pages.get(parts[4] ?? "")
      if (page === undefined) return refuse(response, 404, { code: "not_found" })
      if (request.method === "GET" && parts.length === 5)
        return answer(response, 200, livePage(page))
      if (request.method === "GET" && parts[5] === "people")
        return answer(response, 200, { items: [OWNER], next: null })
      if (request.method !== "POST" || parts[5] !== "settings")
        return refuse(response, 404, { code: "not_found" })
      const body = JSON.parse((await bodyOf(request)).toString("utf8"))
      const known = answers.get(body.requestId)
      if (known !== undefined) return answer(response, 200, known)
      if (body.revision !== page.live.revision)
        return refuse(response, 409, { code: "changed", current: page.live.revision })
      const { together, anyone } = body
      page.live = { revision: page.live.revision + 1, together, anyone }
      const changed = livePage(page)
      answers.set(body.requestId, changed)
      return answer(response, 200, changed)
    }
    if (parts[0] !== "_api" || parts[1] !== "v1" || parts[2] !== "pages")
      return refuse(response, 404, { code: "not_found" })
    const raw = await bodyOf(request)
    if (parts.length === 3 && request.method === "GET")
      return answer(response, 200, {
        items: [...pages.values()].map((page) => page.view),
        next: null,
      })
    const page = pages.get(parts[3] ?? "")
    if (parts.length > 3 && page === undefined)
      return refuse(response, 404, { code: "not_found" })
    if (parts.length === 4 && request.method === "GET")
      return answer(response, 200, page?.view)
    if (parts.length === 5 && parts[4] === "releases" && request.method === "GET")
      return answer(response, 200, {
        items: (page?.releases ?? []).map(
          ({ release, createdBy, createdAtMs, lastLiveAtMs }) => ({
            release,
            createdBy,
            createdAtMs,
            lastLiveAtMs,
          }),
        ),
        next: null,
      })
    if (request.method === "PUT" && page !== undefined) {
      const digest = parts[7] ?? ""
      page.files.set(digest, raw)
      for (const release of page.releases)
        release.missing = release.missing.filter((missing) => missing !== digest)
      response.writeHead(204).end()
      return
    }
    if (request.method !== "POST") return refuse(response, 404, { code: "not_found" })
    const body = JSON.parse(raw.toString("utf8"))
    const known = answers.get(body.requestId)
    if (known !== undefined) return answer(response, 200, known)
    if (page === undefined) {
      const made = structuredClone(create(body))
      answers.set(body.requestId, made)
      return answer(response, 200, made)
    }
    if (parts[4] === "releases") {
      const started = structuredClone(start(page, body.content))
      answers.set(body.requestId, started)
      return answer(response, 200, started)
    }
    if (parts[4] === "mode") {
      if (body.revision !== page.view.revision)
        return refuse(response, 409, { code: "changed", current: page.view.revision })
      const moved = structuredClone(changeMode(page, body.access))
      answers.set(body.requestId, moved)
      return answer(response, 200, moved)
    }
    if (parts[4] === "delete") {
      if (body.revision !== page.view.revision)
        return refuse(response, 409, { code: "changed", current: page.view.revision })
      pages.delete(page.view.page)
      answers.set(body.requestId, {})
      return answer(response, 200, {})
    }
    if (parts[4] !== "switch") return refuse(response, 404, { code: "not_found" })
    if (body.revision !== page.view.revision)
      return refuse(response, 409, { code: "changed", current: page.view.revision })
    page.view.standing = { state: "live", release: body.release, sinceMs: now() }
    page.view.revision += 1
    for (const each of page.releases)
      if (each.release === body.release) each.lastLiveAtMs = now()
    switches.push(body.release)
    const switched = structuredClone(page.view)
    answers.set(body.requestId, switched)
    if (losesNextSwitch) {
      losesNextSwitch = false
      request.socket.destroy()
      return
    }
    answer(response, 200, switched)
  }

  const cloud = await startStandInCloud({
    wallNow: now,
    routes: (asked, request, response) => {
      pagesUrl = asked.origin
      keys.accepts(cloud.accountToken())
      if (keys.answers(request, response)) return true
      handle(asked, request, response).catch((problem: unknown) => {
        refuse(response, 500, { code: "unavailable", message: String(problem) })
      })
      return true
    },
    sockets: (asked, request, socket, head) => {
      const room = asked.pathname.split("/").at(-2) ?? ""
      const all = [...pages.values()]
      const page = all.find(({ view }) => view.room === room)
      const left = all.find(({ before }) => before?.room === room)
      const shown = page === undefined ? left && roomBefore(left) : undefined
      if (page === undefined && shown === undefined) return void socket.destroy()
      const now = page === undefined ? () => ({ ...shown }) : () => livePage(page)
      rooms.open(room, now, request, socket, head)
    },
  })

  const liveContent = (page: StoredPage | undefined) =>
    page?.releases.find((release) => release.release === page.view.standing.release)
      ?.content

  return {
    writeConfig: cloud.writeConfig,
    switches,
    rooms,
    roomOf: (id) => pages.get(id)?.view.room ?? "",
    keys,
    pages: () =>
      [...pages.values()].map(({ view }) => ({ page: view.page, url: view.url })),
    live: (id) => liveContent(pages.get(id)),
    served: (id, path) => {
      const page = pages.get(id)
      const file = liveContent(page)?.files.find((each) => each.path === path)
      return file === undefined
        ? undefined
        : page?.files.get(file.digest)?.toString("utf8")
    },
    loseNextSwitchAnswer: () => {
      losesNextSwitch = true
    },
    close: () => {
      rooms.close()
      return cloud.close()
    },
  }
}
