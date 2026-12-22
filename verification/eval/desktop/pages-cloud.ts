import { createHash, generateKeyPairSync, sign } from "node:crypto"
import { createServer } from "node:http"
import type { IncomingMessage, ServerResponse } from "node:http"
import type { AddressInfo } from "node:net"

const ADMISSION_CONTEXT = "nessa-hooks-admission-v1\0"
const ACCOUNT_CONTEXT = "nessa-cloud-token-v1\0"
const DEVICE_CONTEXT = "nessa-cloud-device-v1\0"
const ACCOUNT = "user_eval_pages_1"
const USERNAME = "eval-octo"
const DAY_MS = 24 * 3_600_000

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
  readonly content: { readonly mode: string; readonly files: readonly StoredFile[] }
  missing: string[]
}
type StoredPage = {
  readonly view: {
    readonly page: string
    readonly kind: string
    readonly address: string
    readonly url: string
    readonly mode: string
    readonly options: { readonly copies: boolean; readonly searchable: boolean }
    readonly room: string
    standing: Record<string, unknown>
    readonly draft: null
    readonly stoppedByNessa: boolean
    revision: number
    readonly createdAtMs: number
  }
  readonly releases: StoredRelease[]
  readonly files: Map<string, Buffer>
}

export type PagesCloud = {
  readonly origin: string
  readonly pagesUrl: string
  readonly issuerPublicKey: string
  readonly switches: readonly string[]
  pages(): readonly { readonly page: string; readonly url: string }[]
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
  const { publicKey, privateKey } = generateKeyPairSync("ed25519")
  const issuerPublicKey = publicKey
    .export({ format: "der", type: "spki" })
    .subarray(-32)
    .toString("hex")
  const pages = new Map<string, StoredPage>()
  const answers = new Map<string, unknown>()
  const switches: string[] = []
  let losesNextSwitch = false
  let count = 0
  let origin = ""
  let pagesUrl = ""

  const nextId = (kind: string): string => `${kind}_${String(++count).padStart(32, "0")}`

  const signed = (context: string, claims: object): string => {
    const payload = Buffer.from(JSON.stringify(claims), "utf8")
    const signature = sign(
      null,
      Buffer.concat([Buffer.from(context), payload]),
      privateKey,
    )
    return `${payload.toString("base64url")}.${signature.toString("base64url")}`
  }

  const enroll = (asked: URL, response: ServerResponse): void => {
    const gatewayKey = asked.searchParams.get("gateway_key") ?? ""
    const device = createHash("sha256")
      .update(DEVICE_CONTEXT)
      .update(Buffer.from(gatewayKey, "hex"))
      .digest("hex")
      .slice(0, 32)
    const issued = now()
    const expiresAt = Math.floor((issued + 30 * DAY_MS) / 1000)
    const admission = signed(ADMISSION_CONTEXT, {
      user_id: ACCOUNT,
      gateway_key: gatewayKey,
      tier: "pro",
      max_gateways: 500,
      limits: {
        max_body_bytes: 262_144,
        max_header_bytes: 8_192,
        burst_per_min_per_hook: 60,
        daily_ingest_events: 1_000,
        daily_egress_bytes: 52_428_800,
        max_hooks_per_gateway: 10,
        max_gateways_per_user: 500,
        max_queued_events: 250,
        max_queued_bytes: 10_485_760,
        delivery_ttl_secs: 172_800,
      },
      iat: Math.floor(issued / 1000) - 60,
      exp: expiresAt,
    })
    const bundle = {
      userId: ACCOUNT,
      username: USERNAME,
      email: "eval-octo@example.com",
      tier: "pro",
      expiresAt,
      hooksUrl: origin,
      relayUrl: "127.0.0.1:443",
      hooksAdmissionToken: admission,
      accountToken: signed(ACCOUNT_CONTEXT, {
        kind: "account",
        account: ACCOUNT,
        device: `device_${device}`,
        issuedAtMs: issued,
        expiresAtMs: issued + DAY_MS,
      }),
    }
    const callback = new URL(asked.searchParams.get("redirect_uri") ?? "")
    callback.searchParams.set("state", asked.searchParams.get("state") ?? "")
    callback.searchParams.set(
      "bundle",
      Buffer.from(JSON.stringify(bundle), "utf8").toString("base64url"),
    )
    response.writeHead(302, { location: callback.toString() }).end()
  }

  const create = (body: { kind: string; access: { mode: string; name?: string } }) => {
    const address = `${body.access.name ?? "private"}-${USERNAME}`
    const page: StoredPage = {
      view: {
        page: nextId("page"),
        kind: body.kind,
        address,
        url: `http://${address}.${new URL(pagesUrl).host}/`,
        mode: body.access.mode,
        options: { copies: false, searchable: false },
        room: nextId("room"),
        standing: { state: "unpublished" },
        draft: null,
        stoppedByNessa: false,
        revision: 1,
        createdAtMs: now(),
      },
      releases: [],
      files: new Map(),
    }
    pages.set(page.view.page, page)
    return page.view
  }

  const start = (page: StoredPage, content: StoredRelease["content"]): StoredRelease => {
    const release: StoredRelease = {
      release: nextId("release"),
      createdBy: ACCOUNT,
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

  const livePage = ({ view }: StoredPage) => ({
    page: view.page,
    room: view.room,
    revision: 1,
    mode: view.mode,
    together: false,
    anyone: null,
    key: null,
    generation: 1,
    role: "owner",
    liveRole: "owner",
  })

  const handle = async (
    request: IncomingMessage,
    response: ServerResponse,
  ): Promise<void> => {
    const asked = new URL(request.url ?? "/", origin)
    if (asked.pathname === "/desktop/enroll") return enroll(asked, response)
    const parts = asked.pathname.split("/").slice(1)
    if (parts[2] === "live" && request.method === "GET") {
      const page = pages.get(parts[4] ?? "")
      return page === undefined
        ? refuse(response, 404, { code: "not_found" })
        : answer(response, 200, livePage(page))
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
    if (parts[4] !== "switch") return refuse(response, 404, { code: "not_found" })
    if (body.revision !== page.view.revision)
      return refuse(response, 409, { code: "changed", current: page.view.revision })
    page.view.standing = { state: "live", release: body.release, sinceMs: now() }
    page.view.revision += 1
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

  const server = createServer((request, response) => {
    handle(request, response).catch((problem: unknown) => {
      refuse(response, 500, { code: "unavailable", message: String(problem) })
    })
  })
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve))
  const { port } = server.address() as AddressInfo
  origin = `http://127.0.0.1:${port}`
  pagesUrl = `http://localhost:${port}`

  return {
    origin,
    pagesUrl,
    issuerPublicKey,
    switches,
    pages: () =>
      [...pages.values()].map(({ view }) => ({ page: view.page, url: view.url })),
    served: (id, path) => {
      const page = pages.get(id)
      const live = page?.releases.find(
        (release) => release.release === page.view.standing.release,
      )
      const file = live?.content.files.find((each) => each.path === path)
      return file === undefined
        ? undefined
        : page?.files.get(file.digest)?.toString("utf8")
    },
    loseNextSwitchAnswer: () => {
      losesNextSwitch = true
    },
    close: async () => {
      server.closeAllConnections()
      await new Promise<void>((resolve) => server.close(() => resolve()))
    },
  }
}
