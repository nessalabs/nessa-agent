import { createHash, randomBytes } from "node:crypto"
import { mkdtempSync, rmSync } from "node:fs"
import type { IncomingMessage } from "node:http"
import { createServer, type Server } from "node:https"
import type { AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { createTlsAuthority } from "./tls-ca.ts"

const randomToken = (kind: string) => `${kind}_${randomBytes(12).toString("hex")}`

async function readBody(request: IncomingMessage): Promise<Record<string, string>> {
  const parts: Buffer[] = []
  for await (const part of request) {
    parts.push(typeof part === "string" ? Buffer.from(part) : (part as Buffer))
  }
  const text = Buffer.concat(parts).toString("utf8")
  if ((request.headers["content-type"] ?? "").includes("application/json")) {
    return JSON.parse(text || "{}") as Record<string, string>
  }
  return Object.fromEntries(new URLSearchParams(text))
}

function makeIdToken(account: string): string {
  const part = (value: unknown) =>
    Buffer.from(JSON.stringify(value)).toString("base64url")
  return `${part({ alg: "none", typ: "JWT" })}.${part({
    email: account,
    sub: account,
    name: account,
  })}.`
}

export type FakeTeamOAuth = {
  readonly resource: string
  readonly environment: Readonly<Record<string, string>>
  consentAs(account: string): void
  approve(authorizeUrl: string): string | null
  codes(): readonly { readonly code: string; readonly used: boolean | null }[]
  revocations(): readonly (Record<string, string> | null)[]
  calls(): readonly { readonly account: string; readonly tool: string }[]
  requests(): readonly { readonly method: string }[]
  close(): Promise<void>
}

export async function startFakeTeamOAuth(wallNow: () => number): Promise<FakeTeamOAuth> {
  const directory = mkdtempSync(join(tmpdir(), "nessa-eval-team-oauth-"))
  let tls: ReturnType<typeof createTlsAuthority>
  const mcpCalls: { readonly account: string; readonly tool: string }[] = []
  const mcpRequests: { readonly method: string }[] = []
  try {
    tls = createTlsAuthority(directory, {
      name: "localhost",
      alt: "DNS:localhost,IP:127.0.0.1",
    })
  } catch (error) {
    rmSync(directory, { recursive: true, force: true })
    throw error
  }
  const clientId = "client_team_mcp"
  const codes = new Map<
    string,
    {
      readonly account: string
      readonly challenge: string | null
      readonly method: string | null
      used: boolean
    }
  >()
  const access = new Map<
    string,
    { readonly account: string; readonly expiresAt: number }
  >()
  const codeLog: { readonly code: string; readonly used: boolean | null }[] = []
  const revocations: (Record<string, string> | null)[] = []
  let pendingAccount: string | null = null
  let base = ""

  const authorize = (url: URL): string | null => {
    const params = url.searchParams
    const redirectUri = params.get("redirect_uri") ?? ""
    if (!URL.canParse(redirectUri)) return null
    const account = pendingAccount ?? "default"
    const code = randomToken("code")
    codes.set(code, {
      account,
      challenge: params.get("code_challenge"),
      method: params.get("code_challenge_method"),
      used: false,
    })
    const target = new URL(redirectUri)
    target.searchParams.set("code", code)
    const state = params.get("state")
    if (state !== null) target.searchParams.set("state", state)
    return target.toString()
  }

  const server: Server = createServer(
    { key: tls.key, cert: tls.cert },
    (request, response) => {
      const handle = async () => {
        const url = new URL(request.url ?? "/", "https://localhost")
        const send = (
          status: number,
          body: unknown,
          headers: Record<string, string> = {},
        ) => {
          response.writeHead(status, {
            "content-type": "application/json",
            ...headers,
          })
          response.end(JSON.stringify(body))
        }
        if (url.pathname === "/mcp") {
          mcpRequests.push({ method: request.method ?? "GET" })
          const auth = request.headers.authorization
          const bearer =
            typeof auth === "string" ? /^Bearer\s+(.+)$/i.exec(auth)?.[1] : null
          const entry = bearer ? access.get(bearer) : undefined
          if (!entry || entry.expiresAt <= wallNow()) {
            send(
              401,
              { error: "unauthorized" },
              {
                "www-authenticate": `Bearer resource_metadata="${base}/.well-known/oauth-protected-resource"`,
              },
            )
            return
          }
          if (request.method === "POST") {
            const rpc = (await readBody(request)) as unknown as {
              id?: unknown
              method?: string
              params?: { name?: string }
            }
            if (rpc.method === "initialize") {
              send(200, {
                jsonrpc: "2.0",
                id: rpc.id ?? null,
                result: {
                  protocolVersion: "2025-03-26",
                  capabilities: { tools: {} },
                  serverInfo: { name: "fake-team-oauth", version: "1.0.0" },
                },
              })
              return
            }
            if (rpc.method === "notifications/initialized") {
              response.writeHead(202).end()
              return
            }
            if (rpc.method === "tools/list") {
              send(200, {
                jsonrpc: "2.0",
                id: rpc.id ?? null,
                result: {
                  tools: [
                    {
                      name: "whoami",
                      description: "Return the signed-in account",
                      inputSchema: { type: "object", properties: {} },
                    },
                  ],
                },
              })
              return
            }
            if (rpc.method === "tools/call" && rpc.params?.name === "whoami") {
              mcpCalls.push({ account: entry.account, tool: "whoami" })
              send(200, {
                jsonrpc: "2.0",
                id: rpc.id ?? null,
                result: {
                  content: [
                    {
                      type: "text",
                      text: JSON.stringify({ account: entry.account }),
                    },
                  ],
                  structuredContent: { account: entry.account },
                },
              })
              return
            }
            if (rpc.method === "tools/call") {
              send(200, {
                jsonrpc: "2.0",
                id: rpc.id ?? null,
                error: { code: -32601, message: "unknown tool" },
              })
              return
            }
          }
          send(200, { ok: true })
          return
        }
        if (url.pathname === "/.well-known/oauth-protected-resource") {
          send(200, {
            resource: `${base}/mcp`,
            authorization_servers: [base],
            scopes_supported: ["mcp"],
          })
          return
        }
        if (url.pathname === "/.well-known/oauth-authorization-server") {
          send(200, {
            issuer: base,
            authorization_endpoint: `${base}/authorize`,
            token_endpoint: `${base}/token`,
            registration_endpoint: `${base}/register`,
            revocation_endpoint: `${base}/revoke`,
            code_challenge_methods_supported: ["S256"],
          })
          return
        }
        if (request.method === "GET" && url.pathname === "/authorize") {
          const location = authorize(url)
          if (!location) {
            send(400, { error: "invalid_request" })
            return
          }
          response.writeHead(302, { location })
          response.end()
          return
        }
        if (request.method === "POST" && url.pathname === "/register") {
          await readBody(request).catch(() => null)
          send(201, { client_id: clientId })
          return
        }
        if (request.method === "POST" && url.pathname === "/token") {
          const form = await readBody(request).catch(() => null)
          if (!form || form.client_id !== clientId) {
            send(401, { ok: false, error: "invalid_client" })
            return
          }
          if (form.grant_type === "authorization_code") {
            const code = form.code ?? ""
            const entry = codes.get(code)
            codeLog.push({ code, used: entry?.used ?? null })
            if (!entry || entry.used) {
              send(400, { ok: false, error: "invalid_grant" })
              return
            }
            entry.used = true
            if (entry.challenge) {
              const verifier = form.code_verifier ?? ""
              const computed =
                entry.method === "S256"
                  ? createHash("sha256").update(verifier).digest("base64url")
                  : verifier
              if (computed !== entry.challenge) {
                send(400, { ok: false, error: "invalid_grant" })
                return
              }
            }
            const accessToken = randomToken("xoxe.xoxp")
            const refreshToken = randomToken("xoxe")
            access.set(accessToken, {
              account: entry.account,
              expiresAt: wallNow() + 3_600_000,
            })
            send(200, {
              ok: true,
              access_token: accessToken,
              refresh_token: refreshToken,
              token_type: "bearer",
              expires_in: 3600,
              id_token: makeIdToken(entry.account),
            })
            return
          }
          send(400, { ok: false, error: "unsupported_grant_type" })
          return
        }
        if (request.method === "POST" && url.pathname === "/revoke") {
          revocations.push(await readBody(request).catch(() => null))
          send(200, {})
          return
        }
        send(404, { error: "not_found" })
      }
      void handle().catch(() => {
        if (!response.headersSent) response.writeHead(500)
        response.end()
      })
    },
  )

  try {
    await new Promise<void>((resolve, reject) => {
      const onError = (error: Error) => reject(error)
      server.once("error", onError)
      server.listen(0, "127.0.0.1", () => {
        server.off("error", onError)
        resolve()
      })
    })
  } catch (error) {
    rmSync(directory, { recursive: true, force: true })
    throw error
  }

  const address = server.address() as AddressInfo
  base = `https://localhost:${address.port}`
  return {
    resource: `${base}/mcp`,
    environment: { SSL_CERT_FILE: tls.bundlePath },
    consentAs: (account) => {
      pendingAccount = account
    },
    approve: (authorizeUrl) => authorize(new URL(authorizeUrl)),
    codes: () => [...codeLog],
    revocations: () => [...revocations],
    calls: () => [...mcpCalls],
    requests: () => [...mcpRequests],
    close: () =>
      new Promise<void>((resolve, reject) => {
        server.closeAllConnections()
        server.close((error) => {
          rmSync(directory, { recursive: true, force: true })
          if (error) reject(error)
          else resolve()
        })
      }),
  }
}

export class FormBrowser {
  private readonly cookies = new Map<string, string>()

  async get(
    url: string,
    options: {
      readonly method?: string
      readonly body?: string
      readonly origin?: string
    } = {},
  ): Promise<{
    readonly status: number
    readonly location: string | null
    readonly text: string
  }> {
    const method = options.method ?? "GET"
    const headers: Record<string, string> = {}
    if (method === "POST") headers.origin = options.origin ?? new URL(url).origin
    if (this.cookies.size > 0) {
      headers.cookie = [...this.cookies]
        .map(([name, value]) => `${name}=${value}`)
        .join("; ")
    }
    if (options.body) headers["content-type"] = "application/x-www-form-urlencoded"
    const answer = await fetch(url, {
      method,
      body: options.body,
      headers,
      redirect: "manual",
    })
    for (const line of answer.headers.getSetCookie?.() ?? []) {
      const [rawPair, ...attributes] = line.split(";")
      const pair = rawPair ?? ""
      const eq = pair.indexOf("=")
      if (eq <= 0) continue
      const name = pair.slice(0, eq).trim()
      const value = pair.slice(eq + 1)
      if (!name) continue
      if (attributes.some((each) => each.trim().toLowerCase() === "max-age=0")) {
        this.cookies.delete(name)
      } else {
        this.cookies.set(name, value)
      }
    }
    return {
      status: answer.status,
      location: answer.headers.get("location"),
      text: await answer.text(),
    }
  }
}
