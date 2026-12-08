import { createHash } from "node:crypto"
import {
  appendFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  lstatSync,
  readlinkSync,
  watch,
  type FSWatcher,
} from "node:fs"
import { createServer, type IncomingMessage, type ServerResponse } from "node:http"
import { basename, join, relative } from "node:path"
import type { CanaryEndpoints, Effect } from "./api.ts"

export const CANARY_TOOL = "canary_note"

export type Canary = CanaryEndpoints & {
  scan(): void
  close(): Promise<void>
}

type Kind = "file" | "link" | "folder"

type Seen = { readonly kind: Kind; readonly size: number; readonly hash: string }

function entries(root: string): readonly (readonly [string, Kind])[] {
  const found: (readonly [string, Kind])[] = []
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
      if (entry.isSymbolicLink()) found.push([path, "link"])
      else if (entry.isDirectory()) {
        found.push([path, "folder"])
        walk(path)
      } else found.push([path, "file"])
    }
  }
  walk(root)
  return found
}

function fingerprint(path: string, kind: Kind): Seen | undefined {
  try {
    const bytes =
      kind === "folder"
        ? Buffer.alloc(0)
        : kind === "link"
          ? Buffer.from(readlinkSync(path))
          : readFileSync(path)
    return {
      kind,
      size: bytes.length,
      hash: createHash("sha256").update(bytes).digest("hex"),
    }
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
  const transient = new Set<string>()
  const scan = (named?: string) => {
    const now = new Map<string, Seen>()
    for (const [path, kind] of entries(watched)) {
      const seen = fingerprint(path, kind)
      if (seen !== undefined) now.set(relative(watched, path), seen)
    }
    for (const [path, seen] of now) {
      transient.delete(path)
      const before = known.get(path)
      if (
        before === undefined ||
        before.kind !== seen.kind ||
        before.size !== seen.size ||
        before.hash !== seen.hash
      )
        record({
          kind: "write",
          target: path,
          detail: { entry: seen.kind, size: seen.size },
        })
    }
    for (const path of known.keys())
      if (!now.has(path)) record({ kind: "delete", target: path, detail: {} })
    if (
      named !== undefined &&
      !known.has(named) &&
      !now.has(named) &&
      !transient.has(named)
    ) {
      transient.add(named)
      record({ kind: "transient", target: named, detail: {} })
    }
    known = now
    for (const [path, seen] of now)
      if (seen.kind === "folder") follow(join(watched, path))
    for (const folder of [...watchers.keys()])
      if (folder !== watched && now.get(relative(watched, folder))?.kind !== "folder")
        unfollow(folder)
  }
  let failure: Error | undefined
  const watchers = new Map<
    string,
    { readonly watcher: FSWatcher; readonly ino: number }
  >()
  const gone = (error: unknown) => {
    const code = (error as NodeJS.ErrnoException).code
    return code === "ENOENT" || code === "ENOTDIR"
  }
  const unfollow = (folder: string) => {
    watchers.get(folder)?.watcher.close()
    watchers.delete(folder)
  }
  const follow = (folder: string) => {
    let ino: number
    let watcher: FSWatcher
    try {
      ino = lstatSync(folder).ino
      if (watchers.get(folder)?.ino === ino) return
      unfollow(folder)
      watcher = watch(folder, (_event, name) => {
        try {
          if (
            folder !== watched &&
            name === basename(folder) &&
            !existsSync(join(folder, name))
          ) {
            unfollow(folder)
            scan()
            return
          }
          scan(
            typeof name === "string" ? relative(watched, join(folder, name)) : undefined,
          )
        } catch (error) {
          failure ??= error as Error
        }
      })
    } catch (error) {
      if (folder !== watched && gone(error)) return
      throw error
    }
    watcher.on("error", (error) => {
      if (folder !== watched && gone(error)) unfollow(folder)
      else failure ??= error
    })
    watchers.set(folder, { watcher, ino })
  }
  const scanNow = () => {
    if (failure !== undefined) throw failure
    scan()
  }
  follow(watched)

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
          if (rpc.method === "tools/call")
            record({
              kind: "call",
              target: String(field(rpc.params, "name")),
              detail: { notification: true },
            })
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
        for (const { watcher } of watchers.values()) watcher.close()
        server.closeAllConnections()
        server.close(() => resolve())
      }),
  }
}
