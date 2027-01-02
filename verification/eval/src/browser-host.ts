import { createHash, randomBytes } from "node:crypto"
import { chmodSync, mkdirSync, rmSync, writeFileSync } from "node:fs"
import { createServer, type Server, type Socket } from "node:net"
import { userInfo } from "node:os"
import { dirname, join } from "node:path"

export type FakeTab = {
  readonly id: number
  title: string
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
  readonly calls: readonly string[]
  close(): Promise<void>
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
  if (call.op === "policy") {
    return JSON.stringify({
      id,
      op: "policy",
      access: state.access,
      revision: state.revision,
      allowed: state.allowedHosts.includes(String(call.host)),
    })
  }
  if (call.op === "view") {
    const tab = state.tabs.find((each) => `web:${each.id}` === call.tab)
    return JSON.stringify({
      id,
      op: "view",
      revision: state.revision,
      residency: tab === undefined ? "closed" : "live",
      document: tab === undefined ? null : `doc:${tab.document}`,
      site: tab === undefined ? null : new URL(tab.site).origin,
    })
  }
  if (call.op === "navigate" || call.op === "act") {
    const tab = state.tabs.find((each) => `web:${each.id}` === call.tab)
    if (tab === undefined || call.document !== `doc:${tab.document}`)
      return JSON.stringify({
        id,
        op: call.op,
        request: call.request,
        outcome: "refused",
        reason: tab === undefined ? "unknown_tab" : "document_mismatch",
      })
    if (call.op === "act") {
      const steps = Array.isArray(call.steps) ? call.steps.length : 0
      return JSON.stringify({
        id,
        op: "act",
        request: call.request,
        outcome: "ok",
        steps,
      })
    }
    tab.site = String(call.url)
    tab.document += 1
    return JSON.stringify({
      id,
      op: "navigate",
      request: call.request,
      outcome: "ok",
      tab: `web:${tab.id}`,
      document: `doc:${tab.document}`,
      site: new URL(tab.site).origin,
    })
  }
  return JSON.stringify({
    id,
    op: String(call.op),
    outcome: "refused",
    reason: "unsupported",
  })
}

function serve(
  socket: Socket,
  token: string,
  host: { state: BrowserHostState; calls: string[] },
) {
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

export async function startBrowserHost(
  namespace: string,
  state: BrowserHostState,
): Promise<BrowserHost> {
  const tokenPath = join(namespace, "browser", "bridge.token")
  const name = createHash("sha256").update(namespace).digest("hex").slice(0, 16)
  const socketPath = `/tmp/nessa-browser-${userInfo().uid}/${name}.sock`
  for (const directory of [dirname(tokenPath), dirname(socketPath)]) {
    mkdirSync(directory, { recursive: true, mode: 0o700 })
    chmodSync(directory, 0o700)
  }
  const token = randomBytes(32).toString("hex")
  writeFileSync(tokenPath, `${token}\n`, { mode: 0o600 })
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
      rmSync(socketPath, { force: true })
      rmSync(dirname(tokenPath), { recursive: true, force: true })
    },
  }
}
