import type { ClientSession } from "../application/client-session.js"
import { NessaConnectionClosedError } from "../application/connection-closed-error.js"
import {
  NessaSessionUnavailableError,
  type ConnectionState,
} from "../application/managed-session.js"
import type { RequestDeadline } from "../application/session-port.js"
import { requestParams } from "../protocol/encode.js"
import { pageMessages } from "../protocol/page-messages.js"
import type { PageLink } from "./page-link.js"

export class PageSession implements ClientSession {
  readonly ready = undefined
  readonly url = undefined
  private value: ConnectionState = { status: "connected" }
  private readonly owed = new Set<(error: Error) => void>()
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
      const call = {
        method,
        params: JSON.parse(JSON.stringify(requestParams(params))) as unknown,
        ...(deadline?.atLeastMs === undefined ? {} : { atLeastMs: deadline.atLeastMs }),
      }
      this.owed.add(reject)
      this.link
        .ask(pageMessages.call, call)
        .then(resolve, reject)
        .finally(() => this.owed.delete(reject))
    })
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
    const error = new NessaConnectionClosedError(1000, "client closed connection")
    this.value = Object.freeze({ status: "closed", error })
    const told = [
      ...[...this.owed].map((reject) => () => reject(error)),
      ...[...this.observers].map((observer) => () => observer(this.value)),
      ...[...this.closers].map((closer) => () => closer(error)),
    ]
    this.owed.clear()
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
