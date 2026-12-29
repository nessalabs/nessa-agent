import { cellForOrg, docWorkerFor } from "./shard-ring.ts"

export interface Env {
  readonly CELL_SHARD_COUNT: string
  readonly SHARED_CELLS: string
  readonly SHARD_ORIGIN_TEMPLATE: string
  readonly DEDICATED_CELLS_JSON?: string
}

function parseDedicated(raw?: string): Record<string, string> {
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

export function resolveShardOrigin(
  url: URL,
  headers: Headers,
  env: Env,
): { readonly targetUrl: URL; readonly cell: string; readonly shard: number } | Response {
  const shardCount = Number.parseInt(env.CELL_SHARD_COUNT, 10)
  const sharedCells = env.SHARED_CELLS.split(",")
    .map((entry) => entry.trim())
    .filter((entry) => entry.length > 0)
  if (!Number.isInteger(shardCount) || shardCount <= 0 || sharedCells.length === 0) {
    return new Response("invalid cell routing configuration", { status: 500 })
  }

  const orgId = headers.get("x-nessa-org-id") ?? url.searchParams.get("org_id") ?? "default"
  const docId = headers.get("x-nessa-doc-id") ?? url.searchParams.get("doc_id") ?? orgId

  const cell = cellForOrg(orgId, sharedCells, parseDedicated(env.DEDICATED_CELLS_JSON))
  const shard = docWorkerFor(docId, shardCount)
  if (cell === undefined || shard === undefined) {
    return new Response("unable to resolve target cell shard", { status: 502 })
  }

  const origin = env.SHARD_ORIGIN_TEMPLATE.replace("{cell}", cell).replace(
    "{shard}",
    String(shard),
  )
  const targetUrl = new URL(`${url.pathname}${url.search}`, origin)
  return { targetUrl, cell, shard }
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url)
    if (url.pathname === "/health") {
      return new Response("ok", { status: 200 })
    }
    const resolved = resolveShardOrigin(url, request.headers, env)
    if (resolved instanceof Response) {
      return resolved
    }
    const proxiedHeaders = new Headers(request.headers)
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
