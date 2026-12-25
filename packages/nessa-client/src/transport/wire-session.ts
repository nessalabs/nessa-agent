import { RetryableConnectError } from "../ports/retryable-connect-error.js"
import {
  encodeWireMessage,
  isEventFrame,
  isResponseFrame,
  parseWireMessage,
  type Frame,
} from "../protocol/index.js"
import { buildRequestFrame } from "../protocol/encode.js"
import type { Clock } from "../ports/clock.js"
import type { SendNews, Sent } from "../ports/connection.js"
import type { Wire } from "../ports/wire.js"
import { NessaRequestTooLargeError } from "../ports/request-too-large-error.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { NessaConnectionClosedError } from "../ports/connection-closed-error.js"
import { appliedOf } from "../domain/model/call.js"
import type { RequestDeadline, SessionTransport } from "../ports/session-port.js"
import { longestTimerMs } from "../domain/longest-timer.js"
import { ordinaryWaitMs } from "../domain/method-waits.js"
import {
  bounds,
  ProductEvent,
  ProductMethod,
  sessionClosePolicy,
} from "../generated/product.js"
import { SilenceWatch } from "./silence-watch.js"

const utf8 = new TextEncoder()

function boundedUtf8Length(text: string, maximum: number): number {
  let bytes = 0
  for (const character of text) {
    const point = character.charCodeAt(0)
    bytes += character.length === 2 ? 4 : point <= 0x7f ? 1 : point <= 0x7ff ? 2 : 3
    if (bytes > maximum) break
  }
  return bytes
}

/** The configured deadline, raised for one request. */
function boundedTimeout(configuredMs: number, deadline?: RequestDeadline): number {
  return deadline?.atLeastMs === undefined
    ? configuredMs
    : Math.min(Math.max(configuredMs, deadline.atLeastMs), longestTimerMs)
}

/**
 * Pushes that each carry the whole current state and replace the one before:
 * the gateway sends the first as soon as the socket is authenticated, before
 * any caller can have subscribed. The latest is kept and handed to each new
 * subscriber, so subscribing late cannot miss the state.
 */
const REPLACING_EVENTS: ReadonlySet<string> = new Set([
  ProductEvent.ReviewsWaitingChanged,
  ProductEvent.PairingsWaitingChanged,
  ProductEvent.WindowAgentTabsChanged,
])

const LARGE_ANSWERS: ReadonlySet<string> = new Set([
  ProductMethod.SessionsGetRecordsHead,
  ProductMethod.SessionsListRecords,
  ProductMethod.SessionsGetCatalogHead,
  ProductMethod.SessionsListCatalog,
  ProductMethod.SessionsGetCatalogEntry,
])
const MAX_FORGOTTEN_READS = 256

type PendingRequest = {
  method: string
  throughBytes: number
  hear: (news: SendNews) => void
}

/**
 * WebSocket transport: correlates req/res pairs and dispatches events.
 * Repository layer — knows wire I/O, not connect policy or public API shape.
 */
export class WireSession implements SessionTransport {
  private readonly pending = new Map<string, PendingRequest>()
  private readonly forgottenReads = new Set<string>()
  private readonly eventListeners = new Map<
    string,
    Map<(payload: unknown) => void, symbol>
  >()
  private readonly closeListeners = new Set<(error: NessaConnectionClosedError) => void>()
  /** The latest payload of each `REPLACING_EVENTS` push on this socket. */
  private readonly latest = new Map<string, unknown>()
  private closedError: NessaConnectionClosedError | undefined
  private readonly requestTimeoutMs: number
  private readonly newRunId: () => string
  private readonly clock: Clock
  private readonly silence: SilenceWatch

  constructor(
    private readonly wire: Wire,
    options: { clock: Clock; newRunId: () => string; requestTimeoutMs?: number },
  ) {
    this.requestTimeoutMs = options.requestTimeoutMs ?? ordinaryWaitMs
    this.newRunId = options.newRunId
    this.clock = options.clock
    this.silence = new SilenceWatch(options.clock, {
      ask: () => this.send(ProductMethod.ConnectionGet, {}, () => {}),
      gone: () => this.endAsInterrupted(),
    })
    wire.listen({
      text: (raw) => this.handleWireMessage(raw),
      closed: (code, reason) => this.handleClose(code, reason),
    })
  }

  get isOpen(): boolean {
    return !this.closedError && this.wire.isOpen
  }

  get termination(): NessaConnectionClosedError | undefined {
    return this.closedError
  }

  /**
   * Send an RPC and await the matching response frame.
   *
   * `deadline` bounds the configured timeout rather than replacing it, so a
   * caller who raised `requestTimeoutMs` keeps the time they asked for on the
   * very operations they raised it for.
   */
  request(method: string, params: unknown, deadline?: RequestDeadline): Promise<unknown> {
    return new Promise((resolve, reject) => {
      let stopTimer = () => {}
      let settled = false
      const sent = this.send(method, params, (news) => {
        settled = true
        stopTimer()
        if (news.type === "answered") resolve(news.payload)
        else reject(news.error)
      })
      if (settled) return
      stopTimer = this.clock.after(
        boundedTimeout(this.requestTimeoutMs, deadline),
        () => {
          sent.forget()
          reject(new RetryableConnectError(`request timeout: ${method}`, sent.runId))
        },
      )
    })
  }

  send(method: string, params: unknown, hear: (news: SendNews) => void): Sent {
    const runId = this.newRunId()
    const sent = { runId, forget: () => this.forget(runId) }
    const notConnected = (error: NessaConnectionClosedError | RetryableConnectError) =>
      hear({ type: "not_sent", reason: "not_connected", error })
    if (this.closedError) {
      notConnected(this.closedError)
      return sent
    }
    if (!this.isOpen) {
      notConnected(new RetryableConnectError("WebSocket is not open"))
      return sent
    }
    const text = encodeWireMessage(buildRequestFrame(runId, method, params))
    const bytes = utf8.encode(text).byteLength
    if (bytes > bounds.maxRequestFrameBytes) {
      const error = new NessaRequestTooLargeError(method, bytes)
      hear({ type: "not_sent", reason: "too_large", error })
      return sent
    }
    this.pending.set(runId, { method, throughBytes: this.silence.sent(bytes), hear })
    try {
      this.wire.send(text)
    } catch {
      if (this.pending.delete(runId))
        notConnected(new RetryableConnectError("WebSocket send failed"))
    }
    return sent
  }

  private forget(runId: string): void {
    const pending = this.pending.get(runId)
    if (!pending) return
    this.pending.delete(runId)
    if (!LARGE_ANSWERS.has(pending.method)) return
    this.forgottenReads.add(runId)
    if (this.forgottenReads.size <= MAX_FORGOTTEN_READS) return
    const [oldest] = this.forgottenReads
    this.forgottenReads.delete(oldest)
  }

  private tell(pending: PendingRequest, news: SendNews): void {
    try {
      pending.hear(news)
    } catch {
      return
    }
  }

  /**
   * Subscribe to a server push event by name. For a push that replaces the
   * one before (`REPLACING_EVENTS`), a new subscriber is handed the latest
   * one already received, after this returns.
   */
  onEvent(event: string, handler: (payload: unknown) => void): () => void {
    const registrations =
      this.eventListeners.get(event) ?? new Map<(payload: unknown) => void, symbol>()
    const known = registrations.get(handler)
    const registration = known ?? Symbol()
    registrations.set(handler, registration)
    this.eventListeners.set(event, registrations)
    if (!known && this.latest.has(event)) {
      const payload = this.latest.get(event)
      queueMicrotask(() => {
        // Not if it was removed, or a newer push already reached it.
        if (this.closedError || registrations.get(handler) !== registration) return
        if (this.latest.get(event) !== payload) return
        try {
          handler(payload)
        } catch {
          // Consumer failures are isolated, as they are for live pushes.
        }
      })
    }
    return () => {
      if (registrations.get(handler) === registration) registrations.delete(handler)
    }
  }

  onClose(handler: (error: NessaConnectionClosedError) => void): () => void {
    this.closeListeners.add(handler)
    return () => this.closeListeners.delete(handler)
  }

  /** @internal Test seam — inject a parsed frame without a socket. */
  dispatchFrame(frame: Frame): void {
    if (isEventFrame(frame)) {
      this.dispatchEvent(frame.event, frame.payload)
      return
    }

    if (!isResponseFrame(frame)) return

    this.forgottenReads.delete(frame.id)
    const pending = this.pending.get(frame.id)
    if (!pending) return

    this.pending.delete(frame.id)
    this.silence.delivered(pending.throughBytes)
    if (frame.ok) {
      this.tell(pending, { type: "answered", payload: frame.payload })
      return
    }

    const error = frame.error as
      | { code?: string; message?: string; details?: unknown; applied?: unknown }
      | undefined
    this.tell(pending, {
      type: "refused",
      error: new NessaRpcError(
        error?.code ?? "request_failed",
        error?.message ?? "request failed",
        error?.details,
        frame.id,
        appliedOf(error?.applied),
      ),
    })
  }

  endWhenSilent(): void {
    if (!this.closedError) this.silence.start()
  }

  private endAsInterrupted(): void {
    const { webSocketCode } = sessionClosePolicy.transport_interrupted
    this.handleClose(webSocketCode, "the gateway stopped answering")
    this.wire.close()
  }

  close(): void {
    this.handleClose(1000, "client closed connection")
    this.wire.close()
  }

  private handleWireMessage(raw: string): void {
    this.silence.heard()
    const wireBytes = boundedUtf8Length(raw, bounds.maxRecordResponseBytes)
    if (wireBytes > bounds.maxRecordResponseBytes) {
      this.handleClose(1009, "response exceeds product byte bound")
      this.wire.close()
      return
    }
    const frame = parseWireMessage(raw)
    if (!frame) return
    if (wireBytes > bounds.maxOrdinaryResponseBytes) {
      if (!isResponseFrame(frame) || !this.mayBeLarge(frame.id)) {
        this.handleClose(1009, "unrelated response exceeds product byte bound")
        this.wire.close()
        return
      }
    }
    this.dispatchFrame(frame)
  }

  private mayBeLarge(runId: string): boolean {
    const pending = this.pending.get(runId)
    return pending ? LARGE_ANSWERS.has(pending.method) : this.forgottenReads.has(runId)
  }

  private dispatchEvent(event: string, payload: unknown): void {
    if (REPLACING_EVENTS.has(event)) this.latest.set(event, payload)
    const registrations = this.eventListeners.get(event)
    if (!registrations) return
    for (const [handler, registration] of [...registrations]) {
      if (this.closedError) break
      if (registrations.get(handler) !== registration) continue
      try {
        handler(payload)
      } catch {
        // Consumer failures are isolated, as they are for close observers.
      }
    }
  }

  /** @internal Test seam for close behavior and pending-request cleanup. */
  dispatchClose(code = 1006, reason = ""): void {
    this.handleClose(code, reason)
  }

  private handleClose(code: number, reason: string): void {
    if (this.closedError) return
    this.closedError = new NessaConnectionClosedError(code, reason)
    this.silence.stop()
    const observers = [...this.closeListeners]
    this.eventListeners.clear()
    this.closeListeners.clear()
    this.forgottenReads.clear()
    for (const [id, pending] of this.pending) {
      this.pending.delete(id)
      this.tell(pending, {
        type: "lost",
        error: new NessaConnectionClosedError(code, reason),
      })
    }
    // Finish internal cleanup first. Consumer callbacks cannot keep other
    // requests or close observers alive, even if they throw or close again.
    for (const handler of observers) {
      try {
        handler(this.closedError)
      } catch {
        // Observer failures must not interrupt transport teardown.
      }
    }
  }
}
