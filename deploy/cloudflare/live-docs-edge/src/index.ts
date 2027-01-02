import { cellForOrg, docWorkerFor } from "./shard-ring.ts"

export interface Env {
  readonly CELL_SHARD_COUNT: string
  readonly SHARED_CELLS: string
  readonly SHARD_ORIGIN_TEMPLATE: string
  readonly DEDICATED_CELLS_JSON?: string
  readonly CELL_SHARDS_JSON?: string
  readonly CELL_ROUTING_SECRET?: string
}

export interface CellRoutingClaims {
  readonly orgId: string
  readonly exp: number
}

const ALLOWED_PATHS = new Set(["/ws/live-docs", "/ws/live-docs/ticket"])
const TOKEN_DOMAIN = "nessa-cell-routing-v1:"
const TOKEN_VERSION = 1
const MAX_CELL_TOKEN_BYTES = 1024
const MAX_ORG_ID_BYTES = 128

const encoder = new TextEncoder()
const decoder = new TextDecoder()

function toBase64Url(bytes: Uint8Array): string {
  let binary = ""
  for (let i = 0; i < bytes.length; i += 1) {
    binary += String.fromCharCode(bytes[i] ?? 0)
  }
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "")
}

function fromBase64Url(input: string): Uint8Array | undefined {
  if (!/^[A-Za-z0-9_-]+$/.test(input)) return undefined
  const padded = input.replace(/-/g, "+").replace(/_/g, "/")
  const padLen = (4 - (padded.length % 4)) % 4
  try {
    const binary = atob(`${padded}${"=".repeat(padLen)}`)
    const bytes = new Uint8Array(binary.length)
    for (let i = 0; i < binary.length; i += 1) {
      bytes[i] = binary.charCodeAt(i)
    }
    return bytes
  } catch {
    return undefined
  }
}

async function importHmacKey(
  secret: string,
  usage: "sign" | "verify",
): Promise<CryptoKey> {
  return crypto.subtle.importKey(
    "raw",
    encoder.encode(secret),
    { name: "HMAC", hash: "SHA-256" },
    false,
    [usage],
  )
}

function isValidOrgId(value: unknown): value is string {
  if (typeof value !== "string") return false
  if (value.length === 0 || value.length > MAX_ORG_ID_BYTES) return false
  return !/[\s\x00-\x1f\x7f]/.test(value)
}

export async function signCellToken(
  claims: CellRoutingClaims,
  secret: string,
): Promise<string> {
  if (!isValidOrgId(claims.orgId)) throw new Error("invalid orgId")
  if (!Number.isSafeInteger(claims.exp) || claims.exp <= 0) throw new Error("invalid exp")
  if (secret.length === 0) throw new Error("CELL_ROUTING_SECRET is empty")
  const payload = JSON.stringify({
    v: TOKEN_VERSION,
    orgId: claims.orgId,
    exp: claims.exp,
  })
  const payloadB64 = toBase64Url(encoder.encode(payload))
  const key = await importHmacKey(secret, "sign")
  const sig = new Uint8Array(
    await crypto.subtle.sign("HMAC", key, encoder.encode(`${TOKEN_DOMAIN}${payloadB64}`)),
  )
  return `${payloadB64}.${toBase64Url(sig)}`
}

export async function verifyCellToken(
  token: string,
  secret: string,
  nowMs: number = Date.now(),
): Promise<CellRoutingClaims | undefined> {
  if (secret.length === 0 || token.length === 0 || token.length > MAX_CELL_TOKEN_BYTES) {
    return undefined
  }
  const dot = token.indexOf(".")
  if (dot <= 0 || dot !== token.lastIndexOf(".")) return undefined
  const payloadB64 = token.slice(0, dot)
  const sigB64 = token.slice(dot + 1)
  const sigBytes = fromBase64Url(sigB64)
  if (!sigBytes || sigBytes.length !== 32) return undefined
  const key = await importHmacKey(secret, "verify")
  const ok = await crypto.subtle.verify(
    "HMAC",
    key,
    sigBytes,
    encoder.encode(`${TOKEN_DOMAIN}${payloadB64}`),
  )
  if (!ok) return undefined
  const payloadBytes = fromBase64Url(payloadB64)
  if (!payloadBytes) return undefined
  let parsed: unknown
  try {
    parsed = JSON.parse(decoder.decode(payloadBytes))
  } catch {
    return undefined
  }
  if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
    return undefined
  }
  const record = parsed as { v?: unknown; orgId?: unknown; exp?: unknown }
  if (record.v !== TOKEN_VERSION) return undefined
  if (!isValidOrgId(record.orgId)) return undefined
  if (typeof record.exp !== "number" || !Number.isSafeInteger(record.exp))
    return undefined
  if (record.exp <= nowMs) return undefined
  return { orgId: record.orgId, exp: record.exp }
}

function parseStringMap(raw?: string): Record<string, string> {
  if (!raw) return {}
  try {
    const parsed = JSON.parse(raw) as unknown
    if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
      return {}
    }
    const result: Record<string, string> = {}
    for (const [key, value] of Object.entries(parsed)) {
      if (typeof value === "string" && value.length > 0) {
        result[key] = value
      }
    }
    return result
  } catch {
    return {}
  }
}

function parseShardCounts(raw?: string): Record<string, number> {
  if (!raw) return {}
  try {
    const parsed = JSON.parse(raw) as unknown
    if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
      return {}
    }
    const result: Record<string, number> = {}
    for (const [key, value] of Object.entries(parsed)) {
      if (typeof value === "number" && Number.isInteger(value) && value > 0) {
        result[key] = value
      }
    }
    return result
  } catch {
    return {}
  }
}

export async function resolveShardOrigin(
  url: URL,
  headers: Headers,
  env: Env,
  nowMs: number = Date.now(),
): Promise<
  | {
      readonly targetUrl: URL
      readonly cell: string
      readonly shard: number
      readonly orgId: string
    }
  | Response
> {
  if (!ALLOWED_PATHS.has(url.pathname)) {
    return new Response("not found", { status: 404 })
  }

  const defaultShardCount = Number.parseInt(env.CELL_SHARD_COUNT, 10)
  const sharedCells = env.SHARED_CELLS.split(",")
    .map((entry) => entry.trim())
    .filter((entry) => entry.length > 0)
  if (
    !Number.isInteger(defaultShardCount) ||
    defaultShardCount <= 0 ||
    sharedCells.length === 0
  ) {
    return new Response("invalid cell routing configuration", { status: 500 })
  }

  const dedicatedCells = parseStringMap(env.DEDICATED_CELLS_JSON)
  const hasDedicatedCells = Object.keys(dedicatedCells).length > 0
  const secret = env.CELL_ROUTING_SECRET?.trim() ?? ""
  if (hasDedicatedCells && secret.length === 0) {
    return new Response(
      "CELL_ROUTING_SECRET is required when DEDICATED_CELLS_JSON is configured",
      { status: 500 },
    )
  }

  const docId = headers.get("x-nessa-doc-id") ?? url.searchParams.get("doc_id")
  if (!docId || docId.trim().length === 0) {
    return new Response("doc_id query parameter or x-nessa-doc-id header is required", {
      status: 400,
    })
  }

  const cellToken =
    headers.get("x-nessa-cell-token") ?? url.searchParams.get("cell_token")
  const isUnsignedNonDefaultOrg = (value: string | null): boolean =>
    value !== null && value.trim().length > 0 && value.trim() !== "default"
  let orgId = "default"
  let authenticated = false

  if (cellToken !== null) {
    if (secret.length === 0) {
      return new Response("cell routing token verification is not configured", {
        status: 401,
      })
    }
    const verified = await verifyCellToken(cellToken, secret, nowMs)
    if (!verified) {
      return new Response("invalid or expired cell routing token", { status: 401 })
    }
    orgId = verified.orgId
    authenticated = true
  } else if (
    isUnsignedNonDefaultOrg(headers.get("x-nessa-org-id")) ||
    isUnsignedNonDefaultOrg(url.searchParams.get("org_id"))
  ) {
    return new Response(
      "signed cell routing token is required for organization routing",
      {
        status: 401,
      },
    )
  }

  const cell = cellForOrg(orgId, sharedCells, authenticated ? dedicatedCells : {})
  if (cell === undefined) {
    return new Response("unable to resolve target cell", { status: 502 })
  }

  const perCellShards = parseShardCounts(env.CELL_SHARDS_JSON)
  const shardCount = Object.hasOwn(perCellShards, cell)
    ? perCellShards[cell]!
    : defaultShardCount
  const shard = docWorkerFor(docId, shardCount)
  if (shard === undefined) {
    return new Response("unable to resolve target shard", { status: 502 })
  }

  const origin = env.SHARD_ORIGIN_TEMPLATE.replace("{cell}", cell).replace(
    "{shard}",
    String(shard),
  )
  const targetUrl = new URL(origin)
  targetUrl.pathname = url.pathname
  const forwardedParams = new URLSearchParams(url.search)
  forwardedParams.delete("cell_token")
  forwardedParams.delete("org_id")
  const query = forwardedParams.toString()
  targetUrl.search = query.length > 0 ? `?${query}` : ""
  return { targetUrl, cell, shard, orgId }
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url)
    if (url.pathname === "/health") {
      return new Response("ok", { status: 200 })
    }
    const resolved = await resolveShardOrigin(url, request.headers, env)
    if (resolved instanceof Response) {
      return resolved
    }
    const proxiedHeaders = new Headers(request.headers)
    proxiedHeaders.delete("x-nessa-cell-token")
    proxiedHeaders.delete("x-nessa-org-id")
    proxiedHeaders.set("x-nessa-org-id", resolved.orgId)
    proxiedHeaders.set("x-nessa-cell", resolved.cell)
    proxiedHeaders.set("x-nessa-shard", String(resolved.shard))
    const proxied = new Request(resolved.targetUrl.toString(), {
      method: request.method,
      headers: proxiedHeaders,
      body: request.method === "GET" || request.method === "HEAD" ? null : request.body,
      redirect: "manual",
    })
    return fetch(proxied)
  },
}
