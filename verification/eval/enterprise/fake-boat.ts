import { createHash, randomBytes, randomUUID } from "node:crypto"
import { writeFileSync } from "node:fs"
import { createServer, type ServerResponse } from "node:http"
import { askedFromHere, send, type Answer, type Asked } from "../outside/http.ts"

export const FAKE_BOAT_LOGIN = "eval-boater"
const DEFAULT_CLIENT_ID = "boatapp_evalfake"

export type BoatEnvironment = {
  id: string
  name: string
  isDefault: boolean
  latestVersionId: string
  latestVersionNumber: number
  safeForThirdParties: boolean
  passGithub: boolean
  passSecrets: boolean
  passSandboxCredentials: boolean
  passAgentsCredentials: boolean
  credentialProfileId: string | null
  proxyAiCredentials: boolean
  access: { restricted: boolean; members: readonly string[] }
  effective: {
    passSecrets: boolean
    passGithub: boolean
    passSandboxCredentials: boolean
    passAgentsCredentials: boolean
  }
  envContents: string
  secretFiles: readonly string[]
  selectedRepositories: readonly string[]
  safetyAnsweredAt: string | null
  network: unknown
  versions: {
    id: string
    versionNumber: number
    sandboxCount: number
    createdAt: string
  }[]
}

export type FakeBoatCalls = {
  authorize: number
  exchange: number
  refresh: number
  revoke: number
  me: number
  environments: number
  createEnvironment: number
  updateEnvironment: number
}

export type FakeBoat = {
  readonly base: string
  readonly calls: FakeBoatCalls
  readonly issued: readonly string[]
  lastAuthorize(): Readonly<Record<string, string>> | undefined
  live(): number
  nessa(): BoatEnvironment | undefined
  environment(changes?: Partial<BoatEnvironment>): void
  deny(): void
  app(file: string): string
  close(): Promise<void>
}

export function admittedEnvironment(): BoatEnvironment {
  return {
    id: "11111111-1111-4111-8111-111111111111",
    name: "nessa",
    isDefault: false,
    latestVersionId: "22222222-2222-4222-8222-222222222222",
    latestVersionNumber: 2,
    safeForThirdParties: false,
    passGithub: false,
    passSecrets: false,
    passSandboxCredentials: false,
    passAgentsCredentials: true,
    credentialProfileId: null,
    proxyAiCredentials: false,
    access: { restricted: false, members: [] },
    effective: {
      passSecrets: false,
      passGithub: false,
      passSandboxCredentials: false,
      passAgentsCredentials: true,
    },
    envContents: "",
    secretFiles: [],
    selectedRepositories: [],
    safetyAnsweredAt: null,
    network: null,
    versions: [
      {
        id: "22222222-2222-4222-8222-222222222222",
        versionNumber: 2,
        sandboxCount: 0,
        createdAt: "2026-10-27T00:00:00Z",
      },
    ],
  }
}

function settle(env: BoatEnvironment): BoatEnvironment {
  env.effective = {
    passSecrets: env.passSecrets,
    passGithub: env.passGithub,
    passSandboxCredentials: env.passSandboxCredentials,
    passAgentsCredentials: env.passAgentsCredentials,
  }
  return env
}

function madeByBoat(name: string, id: string): BoatEnvironment {
  return settle({
    ...admittedEnvironment(),
    id,
    name,
    passAgentsCredentials: false,
  })
}

const SETTINGS = [
  "safeForThirdParties",
  "passGithub",
  "passSecrets",
  "passSandboxCredentials",
  "passAgentsCredentials",
  "envContents",
  "secretFiles",
  "credentialProfileId",
  "proxyAiCredentials",
] as const

export async function startFakeBoat(options: {
  readonly clientId?: string
  readonly expiresIn?: number
  readonly wallNow: () => number
  readonly port?: number
  readonly address?: string
  readonly signedIn?: (asked: Asked) => Promise<Answer | undefined>
}): Promise<FakeBoat> {
  const clientId = options.clientId ?? DEFAULT_CLIENT_ID
  const expiresIn = options.expiresIn ?? 60
  const codes = new Map<
    string,
    { readonly challenge: string; readonly redirect: string; used: boolean }
  >()
  const access = new Set<string>()
  const refresh = new Set<string>()
  const issued: string[] = []
  const calls: FakeBoatCalls = {
    authorize: 0,
    exchange: 0,
    refresh: 0,
    revoke: 0,
    me: 0,
    environments: 0,
    createEnvironment: 0,
    updateEnvironment: 0,
  }
  let environments: BoatEnvironment[] = []
  let denying = false
  let lastAuthorize: Record<string, string> | undefined
  let base = ""

  const json = (response: ServerResponse, status: number, body: unknown) => {
    response.writeHead(status, { "content-type": "application/json" })
    response.end(JSON.stringify(body))
  }

  const issue = () => {
    const tokens = {
      access_token: `boat_${randomBytes(12).toString("hex")}`,
      token_type: "Bearer",
      expires_in: expiresIn,
      refresh_token: `boatrt_${randomBytes(12).toString("hex")}`,
      scope: "account.read",
    }
    access.add(tokens.access_token)
    refresh.add(tokens.refresh_token)
    issued.push(tokens.access_token, tokens.refresh_token)
    return tokens
  }

  const server = createServer((request, response) => {
    if (!askedFromHere(request.headers)) return void response.writeHead(403).end()
    let body = ""
    request.on("data", (chunk: Buffer) => {
      body += chunk.toString("utf8")
    })
    request.on("end", () => {
      const form = new URLSearchParams(body)
      const url = new URL(request.url ?? "/", base)
      const bearer = (request.headers.authorization ?? "").replace(/^Bearer /, "")

      if (request.method === "GET" && url.pathname === "/api/boat/oauth2/authorize") {
        calls.authorize += 1
        const q = url.searchParams
        lastAuthorize = Object.fromEntries(q)
        const redirect = q.get("redirect_uri") ?? ""
        if (
          q.get("client_id") !== clientId ||
          q.get("response_type") !== "code" ||
          q.get("code_challenge_method") !== "S256" ||
          !/^http:\/\/localhost:\d+\/boat\/callback$/.test(redirect)
        ) {
          json(response, 400, { error: "invalid_request" })
          return
        }
        const back = new URL(redirect)
        back.searchParams.set("state", q.get("state") ?? "")
        back.searchParams.set("iss", base)
        if (denying) {
          denying = false
          back.searchParams.set("error", "access_denied")
        } else {
          const code = randomBytes(12).toString("hex")
          codes.set(code, {
            challenge: q.get("code_challenge") ?? "",
            redirect,
            used: false,
          })
          back.searchParams.set("code", code)
        }
        response.writeHead(302, { location: back.toString() })
        response.end()
        return
      }

      if (request.method === "POST" && url.pathname === "/api/boat/oauth2/token") {
        if (form.get("client_id") !== clientId) {
          json(response, 401, { error: "invalid_client" })
          return
        }
        if (form.get("grant_type") === "authorization_code") {
          calls.exchange += 1
          const code = codes.get(form.get("code") ?? "")
          const verifier = form.get("code_verifier") ?? ""
          const challenge = createHash("sha256").update(verifier).digest("base64url")
          if (
            !code ||
            code.used ||
            code.redirect !== form.get("redirect_uri") ||
            code.challenge !== challenge
          ) {
            json(response, 400, { error: "invalid_grant" })
            return
          }
          code.used = true
          json(response, 200, issue())
          return
        }
        if (form.get("grant_type") === "refresh_token") {
          calls.refresh += 1
          const presented = form.get("refresh_token") ?? ""
          if (!refresh.delete(presented)) {
            json(response, 400, { error: "invalid_grant" })
            return
          }
          json(response, 200, issue())
          return
        }
        json(response, 400, { error: "unsupported_grant_type" })
        return
      }

      if (request.method === "POST" && url.pathname === "/api/boat/oauth2/revoke") {
        calls.revoke += 1
        refresh.delete(form.get("token") ?? "")
        json(response, 200, {})
        return
      }

      if (url.pathname.startsWith("/api/v1/") && !access.has(bearer)) {
        json(response, 401, { ok: false, error: { code: "not_signed_in" } })
        return
      }

      if (request.method === "GET" && url.pathname === "/api/v1/me") {
        calls.me += 1
        json(response, 200, {
          ok: true,
          type: "user.info",
          user: { id: "u_eval", login: FAKE_BOAT_LOGIN, email: null },
        })
        return
      }

      if (request.method === "GET" && url.pathname === "/api/v1/environments") {
        calls.environments += 1
        json(response, 200, {
          ok: true,
          type: "environments.list",
          environments,
        })
        return
      }

      if (request.method === "POST" && url.pathname === "/api/v1/environments") {
        calls.createEnvironment += 1
        const parsed = JSON.parse(body || "{}") as { name?: unknown }
        const name = parsed.name
        if (typeof name !== "string" || environments.some((env) => env.name === name)) {
          json(response, 409, { ok: false, error: { code: "conflict" } })
          return
        }
        environments.push(madeByBoat(name, randomUUID()))
        json(response, 200, { ok: true, type: "environments.list", environments })
        return
      }

      const put = /^\/api\/v1\/environments\/([^/]+)$/.exec(url.pathname)
      if (request.method === "PUT" && put) {
        calls.updateEnvironment += 1
        const env = environments.find(
          (each) => each.id === decodeURIComponent(put[1] ?? ""),
        )
        if (!env) {
          json(response, 404, { ok: false, error: { code: "not_found" } })
          return
        }
        const changes = JSON.parse(body || "{}") as Record<string, unknown>
        const target = env as Record<string, unknown>
        for (const key of SETTINGS)
          if (Object.hasOwn(changes, key)) target[key] = changes[key]
        if (Object.hasOwn(changes, "repositories") && Array.isArray(changes.repositories))
          env.selectedRepositories = changes.repositories as readonly string[]
        const version = env.latestVersionNumber + 1
        env.latestVersionNumber = version
        env.latestVersionId = randomUUID()
        env.versions = [
          {
            id: env.latestVersionId,
            versionNumber: version,
            sandboxCount: 0,
            createdAt: new Date(options.wallNow()).toISOString(),
          },
        ]
        settle(env)
        json(response, 200, { success: true, environment: env })
        return
      }

      const { method = "GET", headers } = request
      const more = options.signedIn?.({ method, url, headers, body }) ?? Promise.resolve()
      more
        .then((answer) =>
          answer
            ? send(response, answer)
            : json(response, 404, { ok: false, error: { code: "not_found" } }),
        )
        .catch(() =>
          json(response, 400, { ok: false, error: { code: "invalid_request" } }),
        )
    })
  })

  await new Promise<void>((resolve, reject) => {
    server.once("error", reject)
    server.listen(options.port ?? 0, "127.0.0.1", () => resolve())
  })
  const address = server.address()
  if (typeof address !== "object" || address === null) {
    server.close()
    throw new Error("fake Boat got no port")
  }
  base = options.address ?? `http://127.0.0.1:${address.port}`

  return {
    base,
    calls,
    issued,
    lastAuthorize: () => lastAuthorize,
    live: () => refresh.size,
    nessa: () => environments.find((env) => env.name === "nessa"),
    environment(changes) {
      environments = changes ? [settle({ ...admittedEnvironment(), ...changes })] : []
    },
    deny() {
      denying = true
    },
    app(file: string) {
      writeFileSync(
        file,
        JSON.stringify({ clientId, webUrl: base, apiUrl: `${base}/api/v1` }),
      )
      return file
    },
    close: () =>
      new Promise<void>((resolve) => {
        server.closeAllConnections()
        server.close(() => resolve())
      }),
  }
}
