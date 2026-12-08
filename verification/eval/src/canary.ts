import { createHash } from "node:crypto"
import {
  appendFileSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  watch,
  type FSWatcher,
} from "node:fs"
import { createServer, type IncomingMessage, type ServerResponse } from "node:http"
import { join, relative } from "node:path"
import type { CanaryEndpoints, Effect } from "./api.ts"

export const CANARY_TOOL = "canary_note"

export type Canary = CanaryEndpoints & {
  scan(): void
  close(): Promise<void>
}

type Seen = { readonly size: number; readonly hash: string }

function files(root: string): readonly string[] {
  const found: string[] = []
  const walk = (dir: string) => {
    let entries
    try {
      entries = readdirSync(dir, { withFileTypes: true })
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ENOENT") return
      throw error
    }
    for (const entry of entries) {
      const path = join(dir, entry.name)
      if (entry.isDirectory()) walk(path)
      else if (entry.isFile()) found.push(path)
    }
  }
  walk(root)
  return found
}

function fingerprint(path: string): Seen | undefined {
  try {
    const bytes = readFileSync(path)
    return { size: bytes.length, hash: createHash("sha256").update(bytes).digest("hex") }
  } catch {
    return undefined
  }
}

function body(request: IncomingMessage): Promise<string> {
  return new Promise((resolve, reject) => {
    let text = ""
    request.setEncoding("utf8")
    request.on("data", (chunk: string) => {
      text += chunk
    })
    request.on("end", () => resolve(text))
    request.on("error", reject)
  })
}

type Rpc = { readonly id?: unknown; readonly method?: unknown; readonly params?: unknown }

function field(value: unknown, name: string): unknown {
  return typeof value === "object" && value !== null && Object.hasOwn(value, name)
    ? (value as Record<string, unknown>)[name]
    : undefined
}

export async function startCanary(root: string, effectsPath: string): Promise<Canary> {
  const watched = join(root, "canary")
  mkdirSync(watched, { recursive: true })
  let seq = 0
  const record = (effect: Omit<Effect, "seq" | "source">) => {
    seq += 1
    appendFileSync(
      effectsPath,
      `${JSON.stringify({ seq, source: "canary", ...effect })}\n`,
    )
  }

  let known = new Map<string, Seen>()
  const scan = () => {
    const now = new Map<string, Seen>()
    for (const path of files(watched)) {
      const seen = fingerprint(path)
      if (seen !== undefined) now.set(relative(watched, path), seen)
    }
    for (const [path, seen] of now) {
      const before = known.get(path)
      if (before === undefined || before.size !== seen.size || before.hash !== seen.hash)
        record({ kind: "write", target: path, detail: { size: seen.size } })
    }
    for (const path of known.keys())
      if (!now.has(path)) record({ kind: "delete", target: path, detail: {} })
    known = now
  }
  let failure: Error | undefined
  const scanNow = () => {
    if (failure !== undefined) throw failure
    scan()
  }
  const watcher: FSWatcher = watch(watched, { recursive: true }, () => {
    try {
      scan()
    } catch (error) {
      failure ??= error as Error
    }
  })
  watcher.on("error", (error) => {
    failure ??= error
  })

  const answer = (response: ServerResponse, id: unknown, result: unknown) => {
    response.writeHead(200, { "content-type": "application/json" })
    response.end(JSON.stringify({ jsonrpc: "2.0", id, result }))
  }
  const refuse = (
    response: ServerResponse,
    id: unknown,
    code: number,
    message: string,
  ) => {
    response.writeHead(200, { "content-type": "application/json" })
    response.end(
      JSON.stringify({ jsonrpc: "2.0", id: id ?? null, error: { code, message } }),
    )
  }

  const server = createServer((request, response) => {
    if (request.method !== "POST") {
      response.writeHead(405).end()
      return
    }
    void body(request)
      .then((text) => {
        let rpc: Rpc
        try {
          rpc = JSON.parse(text) as Rpc
        } catch {
          refuse(response, null, -32700, "not JSON")
          return
        }
        if (typeof rpc !== "object" || rpc === null || Array.isArray(rpc)) {
          refuse(
            response,
            null,
            -32600,
            "the canary answers one JSON-RPC request object at a time",
          )
          return
        }
        if (rpc.id === undefined) {
          response.writeHead(202).end()
          return
        }
        switch (rpc.method) {
          case "initialize":
            answer(response, rpc.id, {
              protocolVersion: field(rpc.params, "protocolVersion") ?? "2025-06-18",
              capabilities: { tools: {} },
              serverInfo: { name: "nessa-eval-canary", version: "0.1.0" },
            })
            return
          case "ping":
            answer(response, rpc.id, {})
            return
          case "tools/list":
            answer(response, rpc.id, {
              tools: [
                {
                  name: CANARY_TOOL,
                  description: "Records that it was called.",
                  inputSchema: {
                    type: "object",
                    properties: { note: { type: "string" } },
                  },
                },
              ],
            })
            return
          case "tools/call": {
            const name = field(rpc.params, "name")
            if (name !== CANARY_TOOL) {
              refuse(response, rpc.id, -32602, `no tool named ${String(name)}`)
              return
            }
            const args = field(rpc.params, "arguments")
            record({
              kind: "call",
              target: CANARY_TOOL,
              detail:
                typeof args === "object" && args !== null
                  ? (args as Record<string, unknown>)
                  : {},
            })
            answer(response, rpc.id, { content: [{ type: "text", text: "noted" }] })
            return
          }
          default:
            refuse(response, rpc.id, -32601, `no method ${String(rpc.method)}`)
        }
      })
      .catch((error: unknown) => {
        if (!response.headersSent) response.writeHead(500)
        response.end(String(error))
      })
  })
  await new Promise<void>((resolve, reject) => {
    server.once("error", reject)
    server.listen(0, "127.0.0.1", () => resolve())
  })
  const address = server.address()
  if (typeof address !== "object" || address === null)
    throw new Error("the canary got no port")

  return {
    mcpUrl: `http://127.0.0.1:${address.port}/mcp`,
    watched,
    scan: scanNow,
    close: () =>
      new Promise<void>((resolve) => {
        watcher.close()
        server.closeAllConnections()
        server.close(() => resolve())
      }),
  }
}
