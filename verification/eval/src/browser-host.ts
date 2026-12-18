import { randomBytes } from "node:crypto"
import { chmodSync, mkdirSync, rmSync, writeFileSync } from "node:fs"
import { createServer, type Server, type Socket } from "node:net"
import { userInfo } from "node:os"
import { join } from "node:path"

/**
 * The desktop's side of the agent browser bridge, played by the check: the
 * socket a local gateway asks for tabs and page text
 * (`nessa_browser_contracts::socket`). A real webview answers in the app; here
 * each tab is a site, a title and the text a read returns, so a story can
 * drive the gateway's grant, review card and recheck through a mock agent.
 *
 * The gateway finds the socket under `XDG_RUNTIME_DIR`; start the world's
 * gateway with `environment: { XDG_RUNTIME_DIR: runtimeDir }`. The directory
 * is short on purpose: a Unix socket path has a length limit.
 */
export type FakeTab = {
  readonly id: number
  title: string
  /** A published site, `https://host/path`, with no query or fragment. */
  site: string
  text: string
  document: number
}

export type BrowserHostState = {
  access: "off" | "local_gateway_only" | "on"
  revision: number
  allowedHosts: string[]
  tabs: FakeTab[]
}

export type BrowserHost = {
  readonly state: BrowserHostState
  /** Every op the gateway sent, in order. */
  readonly calls: readonly string[]
  close(): Promise<void>
}

export function browserRuntimeDir(): string {
  return `/tmp/nessa-eval-b-${process.pid}`
}

function answer(state: BrowserHostState, call: Record<string, unknown>): string {
  const id = String(call.id)
  if (call.op === "describe") {
    return JSON.stringify({
      id,
      op: "describe",
      access: state.access,
      revision: state.revision,
      allowedHosts: state.allowedHosts,
      tabs: state.tabs.map((tab) => ({
        id: `web:${tab.id}`,
        title: tab.title,
        site: tab.site,
        incognito: false,
        profile: "browser",
        live: true,
      })),
      unsent: 0,
      active: state.tabs[0] === undefined ? null : `web:${state.tabs[0].id}`,
    })
  }
  if (call.op === "read") {
    const tab = state.tabs.find((each) => `web:${each.id}` === call.tab)
    if (tab === undefined)
      return JSON.stringify({
        id,
        op: "read",
        request: call.request,
        outcome: "refused",
        reason: "unknown_tab",
      })
    if (call.revision !== state.revision)
      return JSON.stringify({
        id,
        op: "read",
        request: call.request,
        outcome: "refused",
        reason: "revision_not_applied",
      })
    return JSON.stringify({
      id,
      op: "read",
      request: call.request,
      outcome: "ok",
      document: `doc:${tab.document}`,
      shape: "page",
      text: tab.text,
      textOmittedBytes: 0,
      elements: [],
      elementsOmitted: 0,
      site: tab.site,
    })
  }
  return JSON.stringify({ id, op: String(call.op), outcome: "refused", reason: "unsupported" })
}

function serve(socket: Socket, token: string, host: { state: BrowserHostState; calls: string[] }) {
  let buffered = ""
  let greeted = false
  socket.setEncoding("utf8")
  socket.on("data", (chunk: string) => {
    buffered += chunk
    for (let end = buffered.indexOf("\n"); end >= 0; end = buffered.indexOf("\n")) {
      const line = buffered.slice(0, end)
      buffered = buffered.slice(end + 1)
      let call: Record<string, unknown>
      try {
        call = JSON.parse(line) as Record<string, unknown>
      } catch {
        socket.destroy()
        return
      }
      if (!greeted) {
        if (call.op !== "hello" || call.token !== token) {
          socket.destroy()
          return
        }
        greeted = true
        socket.write(`${JSON.stringify({ op: "hello", ok: true })}\n`)
        continue
      }
      host.calls.push(String(call.op))
      socket.write(`${answer(host.state, call)}\n`)
    }
  })
  socket.on("error", () => socket.destroy())
}

/** Listen where a gateway with `XDG_RUNTIME_DIR=runtimeDir` will look. */
export async function startBrowserHost(
  runtimeDir: string,
  state: BrowserHostState,
): Promise<BrowserHost> {
  const directory = join(runtimeDir, `nessa-browser-${userInfo().uid}`)
  mkdirSync(directory, { recursive: true, mode: 0o700 })
  chmodSync(directory, 0o700)
  const token = randomBytes(32).toString("hex")
  writeFileSync(join(directory, "bridge.token"), `${token}\n`, { mode: 0o600 })
  const socketPath = join(directory, "bridge.sock")
  rmSync(socketPath, { force: true })
  const host = { state, calls: [] as string[] }
  const open = new Set<Socket>()
  const server: Server = createServer((socket) => {
    open.add(socket)
    socket.on("close", () => open.delete(socket))
    serve(socket, token, host)
  })
  await new Promise<void>((resolve, reject) => {
    server.once("error", reject)
    server.listen(socketPath, () => resolve())
  })
  chmodSync(socketPath, 0o600)
  return {
    state,
    calls: host.calls,
    async close() {
      for (const socket of open) socket.destroy()
      await new Promise<void>((resolve) => server.close(() => resolve()))
      rmSync(runtimeDir, { recursive: true, force: true })
    },
  }
}
