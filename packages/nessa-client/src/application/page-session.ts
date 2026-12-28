import { NessaConnectionClosedError } from "../ports/connection-closed-error.js"
import { NessaSessionUnavailableError } from "./managed-session.js"
import type { Connection, Link, Peer, SendNews, Sent } from "../ports/connection.js"
import type { RequestDeadline, RpcRequester } from "../ports/session-port.js"
import { requestParams } from "../protocol/encode.js"
import { ProductEvent } from "../generated/product.js"
import { pageMessages, type PageFollowTold } from "../protocol/page-messages.js"
import type { PageLink } from "./page-link.js"

const windowPeer: Peer = { gatewayId: "", organizationId: "", principalId: "" }

const closedByPage = () =>
  new NessaConnectionClosedError(1000, "client closed connection")

export class PageSession implements RpcRequester, Connection {
  private closed = false
  private readonly owed = new Set<(news: SendNews) => void>()
  private readonly observers = new Set<() => void>()

  private readonly listeners = new Set<{
    readonly event: string
    readonly handler: (payload: unknown) => void
  }>()

  constructor(private readonly link: PageLink) {
    link.hear(pageMessages.follow, (params) => this.told(params))
  }

  request(method: string, params: unknown, deadline?: RequestDeadline): Promise<unknown> {
    if (this.closed) return Promise.reject(new NessaSessionUnavailableError())
    return new Promise((resolve, reject) => {
      this.send(
        method,
        params,
        (news) => (news.type === "answered" ? resolve(news.payload) : reject(news.error)),
        deadline?.atLeastMs,
      )
    })
  }

  look(): Link {
    return this.closed
      ? { status: "closed" }
      : { status: "connected", peer: windowPeer, sender: this }
  }

  send(
    method: string,
    params: unknown,
    hear: (news: SendNews) => void,
    atLeastMs?: number,
  ): Sent {
    const call = {
      method,
      params: JSON.parse(JSON.stringify(requestParams(params))) as unknown,
      ...(atLeastMs === undefined ? {} : { atLeastMs }),
    }
    const runId = this.link.newId()
    if (this.closed) {
      hear({ type: "not_sent", reason: "not_connected", error: closedByPage() })
      return { runId, forget: () => {} }
    }
    const once = (news: SendNews) => {
      if (this.owed.delete(once)) hear(news)
    }
    const forget = () => {
      this.link.forget(runId)
      this.owed.delete(once)
    }
    this.link.send(runId, pageMessages.call, call, once)
    this.owed.add(once)
    return { runId, forget }
  }

  onChange(handler: () => void): () => void {
    const seat = () => handler()
    if (!this.closed) this.observers.add(seat)
    return () => this.observers.delete(seat)
  }

  onEvent(event: string, handler: (payload: unknown) => void): () => void {
    const seat = { event, handler }
    this.listeners.add(seat)
    return () => this.listeners.delete(seat)
  }

  private told(params: unknown): void {
    this.link.tell(pageMessages.followHeard)
    const { ended, payload } = (params ?? {}) as Partial<PageFollowTold>
    const event = ended ? ProductEvent.FollowsEnded : ProductEvent.FollowsChanged
    for (const seat of [...this.listeners])
      if (seat.event === event) seat.handler(payload)
  }

  close(): void {
    if (this.closed) return
    this.closed = true
    const error = closedByPage()
    const told = [
      ...[...this.owed].map((hear) => () => hear({ type: "lost", error })),
      ...this.observers,
    ]
    this.observers.clear()
    for (const tell of told) {
      try {
        tell()
      } catch {
        continue
      }
    }
  }
}
