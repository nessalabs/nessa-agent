import type { ClientSession } from "./client-session.js"
import { NessaConnectionClosedError } from "../ports/connection-closed-error.js"
import { NessaSessionUnavailableError, type ConnectionState } from "./managed-session.js"
import type { Connection, Link, Peer, SendNews, Sent } from "../ports/connection.js"
import type { RequestDeadline } from "../ports/session-port.js"
import { requestParams } from "../protocol/encode.js"
import { pageMessages } from "../protocol/page-messages.js"
import type { PageLink } from "./page-link.js"

const windowPeer: Peer = { gatewayId: "", organizationId: "", principalId: "" }

const closedByPage = () =>
  new NessaConnectionClosedError(1000, "client closed connection")

export class PageSession implements ClientSession, Connection {
  readonly ready = undefined
  readonly url = undefined
  private value: ConnectionState = { status: "connected" }
  private readonly owed = new Set<(news: SendNews) => void>()
  private readonly observers = new Set<(state: ConnectionState) => void>()
  private readonly closers = new Set<(error: Error) => void>()

  constructor(private readonly link: PageLink) {}

  get state(): ConnectionState {
    return this.value
  }

  request(method: string, params: unknown, deadline?: RequestDeadline): Promise<unknown> {
    if (this.value.status === "closed")
      return Promise.reject(new NessaSessionUnavailableError())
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
    return this.value.status === "closed"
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
    if (this.value.status === "closed") {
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
    return this.onState(() => handler())
  }

  onEvent(): () => void {
    return () => {}
  }

  onState(handler: (state: ConnectionState) => void): () => void {
    if (this.value.status !== "closed") this.observers.add(handler)
    return () => this.observers.delete(handler)
  }

  onClose(handler: (error: Error) => void): () => void {
    if (this.value.status === "closed") handler(this.value.error)
    else this.closers.add(handler)
    return () => this.closers.delete(handler)
  }

  close(): void {
    if (this.value.status === "closed") return
    const error = closedByPage()
    this.value = Object.freeze({ status: "closed", error })
    const told = [
      ...[...this.owed].map((hear) => () => hear({ type: "lost", error })),
      ...[...this.observers].map((observer) => () => observer(this.value)),
      ...[...this.closers].map((closer) => () => closer(error)),
    ]
    this.observers.clear()
    this.closers.clear()
    for (const tell of told) {
      try {
        tell()
      } catch {
        continue
      }
    }
  }
}
