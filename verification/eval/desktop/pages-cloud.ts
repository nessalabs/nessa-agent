import { createHash } from "node:crypto"
import type { IncomingMessage, ServerResponse } from "node:http"
import { startLiveRooms, type LiveRooms } from "./live-rooms.ts"
import { PretendKeyService } from "./pretend-key-service.ts"
import type { SignedInDevices } from "./signed-in-devices.ts"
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
type StoredDraft = {
  readonly release: string
  readonly room: string
  readonly address: string
  readonly url: string
  readonly over: string | null
  readonly by: string
  readonly atMs: number
}
type StoredPerson = {
  readonly member: string
  readonly revision: number
  readonly role: string
  readonly state: string
  readonly account: string
  readonly name: string
  readonly here: boolean
}
type StoredPage = {
  readonly view: {
    readonly page: string
    readonly kind: string
    address: string
    url: string
    reach: string
    locked: boolean
    options: { readonly copies: boolean; readonly searchable: boolean }
    room: string
    standing: Record<string, unknown>
    draft: StoredDraft | null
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
  link: { readonly secret: string; readonly sinceMs: number } | null
  readonly releases: StoredRelease[]
  readonly files: Map<string, Buffer>
  readonly people: StoredPerson[]
  readonly wentLive: string[]
}

type Access = {
  readonly mode: string
  readonly name?: string
  readonly key?: { readonly key: string; readonly version: number } | null
}

export type PagesCloud = {
  writeConfig(directory: string): string
  readonly devices: SignedInDevices
  readonly switches: readonly string[]
  readonly rooms: Pick<LiveRooms, "joined" | "joins" | "text" | "changes">
  roomOf(page: string): string
  readonly keys: PretendKeyService
  pages(): readonly { readonly page: string; readonly url: string }[]
  live(page: string): StoredRelease["content"] | undefined
  served(page: string, path: string): string | undefined
  wentLive(page: string): readonly string[]
  publishAs(name: string, page: string, html: string): string
  shareAppOf(name: string, address: string, html: string): string
  holdNextPageAnswer(): { readonly arrived: Promise<void>; release(): void }
  loseNextSwitchAnswer(): void
  closeDraftBeforeNextSwitch(): void
  allowCopies(page: string): void
  readonly runsThatLostAnAnswer: readonly unknown[]
  goDown(down: boolean): void
  readonly runsWhileDown: readonly unknown[]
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
  const runsThatLostAnAnswer: unknown[] = []
  const runsWhileDown: unknown[] = []
  let losesNextSwitch = false
  let beforePageAnswer = (): Promise<void> | undefined => undefined
  let closesDraftFirst = false
  let isDown = false
  let count = 0
  let pagesUrl = ""

  const nextId = (kind: string): string => `${kind}_${String(++count).padStart(32, "0")}`

  const person = (account: string, name: string, role: string): StoredPerson => ({
    ...OWNER,
    member: nextId("member"),
    role,
    account,
    name,
  })

  const placeFor = (access: Access, owner = USERNAME) => {
    const address = `${access.name ?? "private"}-${owner}`
    const url = `http://${address}.${new URL(pagesUrl).host}/`
    const locked = access.mode !== "public"
    return { address, url, reach: access.mode, locked, room: nextId("room") }
  }

  const create = (
    body: { kind: string; access: Access },
    owner = person(cloudUser, USERNAME, "owner"),
  ) => {
    const page: StoredPage = {
      view: {
        page: nextId("page"),
        kind: body.kind,
        ...placeFor(body.access, owner.name),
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
      link: null,
      releases: [],
      files: new Map(),
      people: [owner],
      wentLive: [],
    }
    pages.set(page.view.page, page)
    return page.view
  }

  const start = (
    page: StoredPage,
    content: StoredRelease["content"],
    createdBy = cloudUser,
  ): StoredRelease => {
    const release: StoredRelease = {
      release: nextId("release"),
      createdBy,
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

  const textOf = (page: StoredPage, id: unknown, path: string): string | undefined => {
    const release = page.releases.find((each) => each.release === id)
    const file = release?.content.files.find((each) => each.path === path)
    return file && page.files.get(file.digest)?.toString("utf8")
  }

  const goLive = (page: StoredPage, id: string): void => {
    for (const release of page.releases)
      if (release.release === id || release.release === page.view.standing.release)
        release.lastLiveAtMs = now()
    page.view.standing = { state: "live", release: id, sinceMs: now() }
    page.wentLive.push(textOf(page, id, "index.html") ?? "")
    if (page.view.draft?.release === id) page.view.draft = null
    page.view.revision += 1
  }

  const accountOf = (name: string): string => `user_eval_${name.toLowerCase()}`

  const publishAs = (name: string, id: string, html: string): string => {
    const page = pages.get(id)
    if (page === undefined) throw new Error(`no page ${id}`)
    if (!page.people.some((each) => each.name === name))
      page.people.push(person(accountOf(name), name, "build"))
    const bytes = Buffer.from(html)
    const digest = `sha256:${createHash("sha256").update(bytes).digest("hex")}`
    page.files.set(digest, bytes)
    const file = {
      digest,
      bytes: bytes.length,
      path: "index.html",
      mediaType: "text/html",
    }
    const content = { mode: "public", files: [file] }
    const { release } = start(page, content, accountOf(name))
    goLive(page, release)
    return release
  }

  const roleHere = ({ people }: StoredPage) =>
    people.find((each) => each.account === cloudUser)?.role ?? null

  const livePage = (page: StoredPage) => ({
    ...liveOf(page),
    role: roleHere(page),
    liveRole: roleHere(page),
  })

  const liveOf = ({ view, live, key, generation, before, waits }: StoredPage) => ({
    page: view.page,
    room: view.room,
    ...live,
    mode: view.locked ? "private" : "public",
    key,
    generation,
    waitsForContent: waits,
    ...(before === null ? {} : { movedFrom: before.room }),
  })

  const roomBefore = (page: StoredPage) => ({
    ...livePage(page),
    ...page.before,
    generation: 1,
    waitsForContent: false,
  })

  const newLink = () => ({
    secret: String(++count).padStart(22, "L"),
    sinceMs: now(),
  })

  const linkOf = ({ view, link, key }: StoredPage) =>
    link && {
      page: view.page,
      revision: view.revision,
      address: view.address,
      secret: link.secret,
      url: `${view.url}_nessa/link/${link.secret}`,
      key,
      linkSinceMs: link.sinceMs,
    }

  const changeReach = (page: StoredPage, access: Access) => {
    const { room, locked } = page.view
    const mode = locked ? "private" : "public"
    page.before = { room, mode, key: page.key }
    page.link = access.mode === "link" ? newLink() : null
    page.waits = rooms.text(room) !== ""
    page.key = access.key ?? null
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

  const toCopy = (
    [address, , , , digest]: readonly string[],
    response: ServerResponse,
  ): void => {
    const page = [...pages.values()].find(({ view }) => view.address === address)
    const live = page?.releases.find(
      ({ release }) => release === page.view.standing.release,
    )
    if (page === undefined || live === undefined)
      return refuse(response, 404, { code: "not_found" })
    if (!page.view.options.copies) return refuse(response, 403, { code: "copies_off" })
    if (digest === undefined)
      return answer(response, 200, { kind: page.view.kind, release: live })
    const file = page.files.get(digest)
    if (file === undefined) return refuse(response, 404, { code: "not_found" })
    response.writeHead(200, { "content-type": "application/octet-stream" }).end(file)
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
      if (request.method === "GET" && parts[5] === "people")
        return answer(response, 200, { items: page.people, next: null })
      if (request.method === "GET" && parts.length === 5)
        return answer(response, 200, livePage(page))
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
    if (parts[2] === "pages-to-copy") return toCopy(parts.slice(3), response)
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
    if (parts[4] === "link" && request.method === "GET" && page !== undefined) {
      const link = linkOf(page)
      return link === null
        ? refuse(response, 404, { code: "not_found" })
        : answer(response, 200, link)
    }
    if (parts[4] === "releases" && request.method === "GET" && page !== undefined) {
      if (parts.length === 5)
        return answer(response, 200, {
          items: page.releases.toReversed().map((each) => ({
            release: each.release,
            createdBy: each.createdBy,
            createdAtMs: each.createdAtMs,
            lastLiveAtMs: each.lastLiveAtMs,
          })),
          next: null,
        })
      const release = page.releases.find((each) => each.release === parts[5])
      if (release === undefined) return refuse(response, 410, { code: "release_gone" })
      if (parts.length === 6) return answer(response, 200, release)
      const file = page.files.get(parts[7] ?? "")
      if (file === undefined) return refuse(response, 404, { code: "not_found" })
      response.writeHead(200, { "content-type": "application/octet-stream" }).end(file)
      return
    }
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
      await beforePageAnswer()
      return answer(response, 200, made)
    }
    if (parts[4] === "releases") {
      const started = structuredClone(start(page, body.content))
      answers.set(body.requestId, started)
      await beforePageAnswer()
      return answer(response, 200, started)
    }
    if (parts[4] === "link" && parts[5] === "replace") {
      if (body.revision !== page.view.revision)
        return refuse(response, 409, { code: "changed", current: page.view.revision })
      if (page.link === null) return refuse(response, 409, { code: "not_link_only" })
      page.link = newLink()
      page.view.revision += 1
      const replaced = structuredClone(linkOf(page))
      answers.set(body.requestId, replaced)
      return answer(response, 200, replaced)
    }
    if (parts[4] === "reach") {
      if (body.revision !== page.view.revision)
        return refuse(response, 409, { code: "changed", current: page.view.revision })
      const moved = structuredClone(
        changeReach(page, { ...body.to, mode: body.to.reach }),
      )
      answers.set(body.requestId, moved)
      return answer(response, 200, moved)
    }
    if (parts[4] === "draft" && parts.length === 5) {
      if ((page.view.draft?.release ?? null) !== body.replaces)
        return refuse(response, 409, { code: "draft_changed", current: page.view.draft })
      const address = `${page.view.address}-draft`
      page.view.draft = {
        release: body.release,
        room: nextId("room"),
        address,
        url: `http://${address}.${new URL(pagesUrl).host}/`,
        over: body.over,
        by: cloudUser,
        atMs: now(),
      }
      const drafted = structuredClone(page.view)
      answers.set(body.requestId, drafted)
      return answer(response, 200, drafted)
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
    if (closesDraftFirst) {
      closesDraftFirst = false
      page.view.draft = null
    }
    if (body.fromDraft && page.view.draft?.release !== body.release)
      return refuse(response, 409, { code: "draft_changed", current: page.view.draft })
    goLive(page, body.release)
    switches.push(body.release)
    const switched = structuredClone(page.view)
    answers.set(body.requestId, switched)
    if (losesNextSwitch) {
      losesNextSwitch = false
      runsThatLostAnAnswer.push(request.headers["x-request-id"])
      request.socket.destroy()
      return
    }
    answer(response, 200, switched)
  }

  const cloud = await startStandInCloud({
    wallNow: now,
    routes: (asked, request, response) => {
      pagesUrl = asked.origin
      if (keys.answers(request, response)) return true
      if (isDown) {
        runsWhileDown.push(request.headers["x-request-id"])
        refuse(response, 503, { code: "unavailable" })
        return true
      }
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
    devices: cloud.devices,
    switches,
    rooms,
    roomOf: (id) => pages.get(id)?.view.room ?? "",
    keys,
    pages: () =>
      [...pages.values()].map(({ view }) => ({ page: view.page, url: view.url })),
    live: (id) => liveContent(pages.get(id)),
    served: (id, path) => {
      const page = pages.get(id)
      return page && textOf(page, page.view.standing.release, path)
    },
    wentLive: (id) => [...(pages.get(id)?.wentLive ?? [])],
    publishAs,
    shareAppOf: (name, address, html) => {
      const access = { mode: "public", name: address }
      const owner = person(accountOf(name), name, "owner")
      const { page: id } = create({ kind: "app", access }, owner)
      pages.get(id)?.people.push(person(cloudUser, USERNAME, "build"))
      publishAs(name, id, html)
      return id
    },
    allowCopies: (id) => {
      const page = pages.get(id)
      if (page !== undefined) page.view.options = { ...page.view.options, copies: true }
    },
    closeDraftBeforeNextSwitch: () => {
      closesDraftFirst = true
    },
    holdNextPageAnswer: () => {
      const arrived = Promise.withResolvers<void>()
      const released = Promise.withResolvers<void>()
      beforePageAnswer = () => {
        beforePageAnswer = () => undefined
        arrived.resolve()
        return released.promise
      }
      return { arrived: arrived.promise, release: () => released.resolve() }
    },
    loseNextSwitchAnswer: () => {
      losesNextSwitch = true
    },
    runsThatLostAnAnswer,
    goDown: (down) => {
      isDown = down
    },
    runsWhileDown,
    close: () => {
      rooms.close()
      return cloud.close()
    },
  }
}
