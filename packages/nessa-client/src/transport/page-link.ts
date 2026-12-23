import { NessaRpcError } from "../application/rpc-error.js"

export interface PagePort {
  post(message: unknown): void
  listen(handler: (message: unknown) => void): void
}

type Waiting = {
  resolve: (result: unknown) => void
  reject: (error: Error) => void
}

function record(value: unknown): Record<string, unknown> | undefined {
  return typeof value === "object" && value !== null
    ? (value as Record<string, unknown>)
    : undefined
}

function refusal(error: unknown): NessaRpcError {
  const data = record(record(error)?.data)
  const code = typeof data?.code === "string" ? data.code : "unavailable"
  const message = typeof data?.message === "string" ? data.message : code
  return new NessaRpcError(code, message, data?.details)
}

export class PageLink {
  private readonly waiting = new Map<string, Waiting>()
  private readonly heard = new Map<string, (params: unknown) => void>()
  private asked = 0

  constructor(private readonly port: PagePort) {
    port.listen((data) => this.receive(data))
  }

  ask(method: string, params: unknown): Promise<unknown> {
    const id = `nessa-client-${++this.asked}`
    return new Promise((resolve, reject) => {
      this.port.post({ jsonrpc: "2.0", id, method, params })
      this.waiting.set(id, { resolve, reject })
    })
  }

  tell(method: string): void {
    this.port.post({ jsonrpc: "2.0", method })
  }

  hear(method: string, handler: (params: unknown) => void): void {
    this.heard.set(method, handler)
  }

  private receive(data: unknown): void {
    const message = record(data)
    if (message?.jsonrpc !== "2.0") return
    if (typeof message.method === "string") {
      this.heard.get(message.method)?.(message.params)
      return
    }
    if (typeof message.id !== "string") return
    const waiting = this.waiting.get(message.id)
    if (!waiting) return
    this.waiting.delete(message.id)
    if (Object.hasOwn(message, "error")) waiting.reject(refusal(message.error))
    else waiting.resolve(message.result)
  }
}
