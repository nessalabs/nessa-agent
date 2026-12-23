import { appliedOf } from "../domain/model/call.js"
import type { SendNews } from "../ports/connection.js"
import type { PagePort } from "../ports/page-port.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { pageMessages, pageSessionClosed } from "../protocol/page-messages.js"

function record(value: unknown): Record<string, unknown> | undefined {
  return typeof value === "object" && value !== null
    ? (value as Record<string, unknown>)
    : undefined
}

function refusal(error: unknown): NessaRpcError {
  const data = record(record(error)?.data)
  const code = typeof data?.code === "string" ? data.code : "unavailable"
  const message = typeof data?.message === "string" ? data.message : code
  return new NessaRpcError(
    code,
    message,
    data?.details,
    undefined,
    appliedOf(data?.applied),
  )
}

function unanswered(error: NessaRpcError): SendNews {
  if (error.code !== pageSessionClosed) return { type: "refused", error }
  return error.applied === "no"
    ? { type: "not_sent", reason: "not_connected", error }
    : { type: "lost", error }
}

export class PageLink {
  private readonly waiting = new Map<string, (news: SendNews) => void>()
  private readonly heard = new Map<string, (params: unknown) => void>()
  private asked = 0

  constructor(private readonly port: PagePort) {
    port.listen((data) => this.receive(data))
  }

  newId(): string {
    return `nessa-client-${++this.asked}`
  }

  send(
    id: string,
    method: string,
    params: unknown,
    hear: (news: SendNews) => void,
  ): void {
    this.port.post({ jsonrpc: "2.0", id, method, params })
    this.waiting.set(id, hear)
  }

  forget(id: string): void {
    if (this.waiting.delete(id)) this.tell(pageMessages.forget, { id })
  }

  ask(method: string, params: unknown): Promise<unknown> {
    return new Promise((resolve, reject) => {
      this.send(this.newId(), method, params, (news) =>
        news.type === "answered" ? resolve(news.payload) : reject(news.error),
      )
    })
  }

  tell(method: string, params?: unknown): void {
    this.port.post({
      jsonrpc: "2.0",
      method,
      ...(params === undefined ? {} : { params }),
    })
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
    const hear = this.waiting.get(message.id)
    if (!hear) return
    this.waiting.delete(message.id)
    hear(
      Object.hasOwn(message, "error")
        ? unanswered(refusal(message.error))
        : { type: "answered", payload: message.result },
    )
  }
}
