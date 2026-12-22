export const hostCall = "nessa/call"
export const appContext = "nessa/app-context"
export const hostListening = "nessa/ready"

export class HostRefusal extends Error {
  constructor(readonly code: string) {
    super(code)
  }
}

export interface HostPort {
  post(message: unknown): void
  listen(handler: (data: unknown) => void): void
}

export interface HostBridge {
  call(method: string, params: unknown): Promise<unknown>
  project(): string | undefined
  onProject(listener: (projectId: string) => void): () => void
}

const PROJECT = /^(default|ch_[a-z2-7]{10})$/

export function hostBridge(port: HostPort): HostBridge {
  let next = 0
  let projectId: string | undefined
  const listeners = new Set<(projectId: string) => void>()
  const waiting = new Map<
    number,
    { resolve: (value: unknown) => void; reject: (cause: unknown) => void }
  >()

  port.listen((data) => {
    if (!data || typeof data !== "object") return
    const message = data as Record<string, unknown>
    if (message.jsonrpc !== "2.0") return
    if (message.method === appContext) {
      const params = message.params as Record<string, unknown> | undefined
      const named = params?.projectId
      if (typeof named !== "string" || !PROJECT.test(named)) return
      projectId = named
      for (const listener of listeners) listener(named)
      return
    }
    if (typeof message.id !== "number") return
    const pending = waiting.get(message.id)
    if (!pending) return
    waiting.delete(message.id)
    if (Object.hasOwn(message, "result")) {
      pending.resolve(message.result)
      return
    }
    const error = message.error as Record<string, unknown> | undefined
    pending.reject(
      new HostRefusal(typeof error?.message === "string" ? error.message : "unavailable"),
    )
  })
  port.post({ jsonrpc: "2.0", method: hostListening })

  return {
    call: (method, params) =>
      new Promise((resolve, reject) => {
        next += 1
        waiting.set(next, { resolve, reject })
        port.post({
          jsonrpc: "2.0",
          id: next,
          method: hostCall,
          params: { method, params },
        })
      }),
    project: () => projectId,
    onProject: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  }
}

export function askForHelp(host: HostBridge, title: string): Promise<unknown> {
  const projectId = host.project()
  if (projectId === undefined) return Promise.reject(new HostRefusal("app_unavailable"))
  return host.call("issue.create", { projectId, title, startLead: {} })
}

export function saveStudySheet(
  host: HostBridge,
  sheet: { readonly name: string; readonly content: string },
  requestId: string,
): Promise<unknown> {
  const projectId = host.project()
  if (projectId === undefined) return Promise.reject(new HostRefusal("app_unavailable"))
  return host.call("artifact.save", {
    projectId,
    requestId,
    name: sheet.name,
    mediaType: "text/markdown",
    content: sheet.content,
  })
}
