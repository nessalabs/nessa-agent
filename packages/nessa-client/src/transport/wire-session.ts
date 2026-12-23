import { RetryableConnectError } from "../ports/retryable-connect-error.js"
import {
  encodeWireMessage,
  isEventFrame,
  isResponseFrame,
  parseWireMessage,
  type Frame,
} from "../protocol/index.js"
import { buildRequestFrame } from "../protocol/encode.js"
import { newRunId } from "../protocol/run-id.js"
import { NessaRequestTooLargeError } from "../ports/request-too-large-error.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { NessaConnectionClosedError } from "../ports/connection-closed-error.js"
import type { Applied } from "../domain/model/call.js"
import type { RequestDeadline } from "../ports/session-port.js"
import { longestTimerMs } from "../domain/longest-timer.js"
import { bounds, ProductEvent, ProductMethod } from "../generated/product.js"

const DEFAULT_REQUEST_TIMEOUT_MS = 30_000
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
  ProductEvent.PermissionReviewWaiting,
  ProductEvent.PairingWaiting,
  "browser.agent",
])

function appliedOf(said: unknown): Applied | undefined {
  if (said === undefined) return undefined
  return said === "no" ? "no" : "unknown"
}

type PendingRequest = {
  method: string
  resolve: (payload: unknown) => void
  reject: (error: Error) => void
  timer: ReturnType<typeof setTimeout>
}

/**
 * WebSocket transport: correlates req/res pairs and dispatches events.
 * Repository layer — knows wire I/O, not connect policy or public API shape.
 */
export class WireSession {
  private readonly pending = new Map<string, PendingRequest>()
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

  constructor(
    private readonly socket: WebSocket,
    options?: { requestTimeoutMs?: number; newRunId?: () => string },
  ) {
    this.requestTimeoutMs = options?.requestTimeoutMs ?? DEFAULT_REQUEST_TIMEOUT_MS
    this.newRunId = options?.newRunId ?? newRunId
    // Node's ws adapter emits an error when a CONNECTING socket is closed.
    // Keep an error listener through teardown, after the open waiter is removed.
    // Close events or bounded request timers settle outstanding work.
    socket.addEventListener("error", () => {})
    socket.addEventListener("message", (event) => {
      this.handleWireMessage(String(event.data))
    })
    socket.addEventListener("close", (event) => {
      this.handleClose(event.code, event.reason)
    })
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
    const timeoutMs = boundedTimeout(this.requestTimeoutMs, deadline)
    if (this.closedError) return Promise.reject(this.closedError)
    if (this.socket.readyState !== WebSocket.OPEN) {
      return Promise.reject(new RetryableConnectError("WebSocket is not open"))
    }

    const id = this.newRunId()
    const text = encodeWireMessage(buildRequestFrame(id, method, params))
    // The gateway closes the socket on a message past its limit rather than
    // answering it: such a request is refused here, before anything is sent.
    const bytes = utf8.encode(text).byteLength
    if (bytes > bounds.maxRequestFrameBytes)
      return Promise.reject(new NessaRequestTooLargeError(method, bytes))

    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        if (!this.pending.delete(id)) return
        reject(new RetryableConnectError(`request timeout: ${method}`, id))
      }, timeoutMs)

      this.pending.set(id, {
        method,
        resolve: (payload) => {
          clearTimeout(timer)
          resolve(payload)
        },
        reject: (error) => {
          clearTimeout(timer)
          reject(error)
        },
        timer,
      })

      try {
        this.socket.send(text)
      } catch {
        clearTimeout(timer)
        this.pending.delete(id)
        reject(new RetryableConnectError("WebSocket send failed"))
      }
    })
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

    const pending = this.pending.get(frame.id)
    if (!pending) return

    this.pending.delete(frame.id)
    clearTimeout(pending.timer)
    if (frame.ok) {
      pending.resolve(frame.payload)
      return
    }

    const error = frame.error as
      | { code?: string; message?: string; details?: unknown; applied?: unknown }
      | undefined
    pending.reject(
      new NessaRpcError(
        error?.code ?? "request_failed",
        error?.message ?? "request failed",
        error?.details,
        frame.id,
        appliedOf(error?.applied),
      ),
    )
  }

  close(): void {
    this.handleClose(1000, "client closed connection")
    this.socket.close()
  }

  private handleWireMessage(raw: string): void {
    const wireBytes = boundedUtf8Length(raw, bounds.maxRecordResponseBytes)
    if (wireBytes > bounds.maxRecordResponseBytes) {
      this.handleClose(1009, "response exceeds product byte bound")
      this.socket.close()
      return
    }
    const frame = parseWireMessage(raw)
    if (!frame) return
    if (wireBytes > bounds.maxOrdinaryResponseBytes) {
      const pending = isResponseFrame(frame) ? this.pending.get(frame.id) : undefined
      if (
        !pending ||
        (pending.method !== ProductMethod.ConversationRecordsHead &&
          pending.method !== ProductMethod.ConversationRecordsPage &&
          pending.method !== ProductMethod.ConversationCatalogueHead &&
          pending.method !== ProductMethod.ConversationCatalogueManifest &&
          pending.method !== ProductMethod.ConversationCatalogueResolve)
      ) {
        this.handleClose(1009, "unrelated response exceeds product byte bound")
        this.socket.close()
        return
      }
    }
    this.dispatchFrame(frame)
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
    const observers = [...this.closeListeners]
    this.eventListeners.clear()
    this.closeListeners.clear()
    for (const [id, pending] of this.pending) {
      clearTimeout(pending.timer)
      pending.reject(new NessaConnectionClosedError(code, reason))
      this.pending.delete(id)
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
