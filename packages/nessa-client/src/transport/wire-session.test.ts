import { describe, expect, it, vi } from "vitest"

import { failedRun } from "../application/failed-run.js"
import { NessaRequestTooLargeError } from "../ports/request-too-large-error.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { NessaConnectionClosedError } from "../ports/connection-closed-error.js"
import { systemClock } from "./system-clock.js"
import { WebSocketWire } from "./web-socket-wire.js"
import { WireSession } from "./wire-session.js"
import { bounds, ProductMethod } from "../generated/product.js"

function counted(): () => string {
  let asked = 0
  return () => String(++asked)
}

describe("WireSession", () => {
  /**
   * A floor raises a shorter configured deadline; it must not lower a longer
   * one. `requestTimeoutMs` is a documented knob, and someone who raises it
   * because their agent starts slowly would otherwise be cut back to the
   * default on the very commands they raised it for.
   *
   * Controlled time, not a real wait: these assert where a deadline lands, and
   * a real one would make that a race with whatever else is running.
   */
  it("bounds the configured deadline instead of replacing it", async () => {
    vi.useFakeTimers()
    try {
      const socket = {
        readyState: 1,
        send: () => {},
        addEventListener: () => {},
        close: () => {},
      } as unknown as WebSocket

      // Raised by the floor: 25 ms configured, 10 s asked for.
      const raised = new WireSession(new WebSocketWire(socket, systemClock), {
        clock: systemClock,
        requestTimeoutMs: 25,
        newRunId: counted(),
      })
      const raisedSettled = vi.fn()
      void raised
        .request("sessions.create", {}, { atLeastMs: 10_000 })
        .catch(raisedSettled)
      await vi.advanceTimersByTimeAsync(9_000)
      expect(raisedSettled).not.toHaveBeenCalled()
      await vi.advanceTimersByTimeAsync(1_001)
      expect(raisedSettled).toHaveBeenCalledOnce()

      // Kept, not lowered: 10 s configured, only 25 ms asked for.
      const configured = new WireSession(new WebSocketWire(socket, systemClock), {
        clock: systemClock,
        requestTimeoutMs: 10_000,
        newRunId: counted(),
      })
      const configuredSettled = vi.fn()
      void configured
        .request("sessions.create", {}, { atLeastMs: 25 })
        .catch(configuredSettled)
      await vi.advanceTimersByTimeAsync(9_000)
      expect(configuredSettled).not.toHaveBeenCalled()
      await vi.advanceTimersByTimeAsync(1_001)
      expect(configuredSettled).toHaveBeenCalledOnce()

      const endless = new WireSession(new WebSocketWire(socket, systemClock), {
        clock: systemClock,
        requestTimeoutMs: 25,
        newRunId: counted(),
      })
      const endlessSettled = vi.fn()
      void endless
        .request("sessions.create", {}, { atLeastMs: 2 ** 40 })
        .catch(endlessSettled)
      await vi.advanceTimersByTimeAsync(10_000)
      expect(endlessSettled).not.toHaveBeenCalled()
    } finally {
      vi.useRealTimers()
    }
  })

  it("rejects requests that never receive a correlated response", async () => {
    const socket = {
      readyState: 1,
      send: () => {},
      addEventListener: () => {},
      close: () => {},
    } as unknown as WebSocket

    const session = new WireSession(new WebSocketWire(socket, systemClock), {
      clock: systemClock,
      requestTimeoutMs: 25,
      newRunId: counted(),
    })
    const unanswered = await session.request("gateway.getHealth", {}).catch(failedRun)
    expect(unanswered).toBe("1")
    await expect(session.request("gateway.getHealth", {})).rejects.toThrow(
      "request timeout: gateway.getHealth",
    )
  })

  it("ignores malformed response frames without resolving pending requests", async () => {
    const socket = {
      readyState: 1,
      send: () => {},
      addEventListener: () => {},
      close: () => {},
    } as unknown as WebSocket

    const session = new WireSession(new WebSocketWire(socket, systemClock), {
      clock: systemClock,
      requestTimeoutMs: 25,
      newRunId: counted(),
    })
    const pending = session.request("connect", {})
    session.dispatchFrame({
      type: "res",
      id: "",
      ok: true,
      payload: {},
    } as never)

    await expect(pending).rejects.toThrow("request timeout: connect")
  })

  it("cleans up pending state when send throws", async () => {
    const socket = {
      readyState: 1,
      send: () => {
        throw new Error("send failed")
      },
      addEventListener: () => {},
      close: () => {},
    } as unknown as WebSocket

    const session = new WireSession(new WebSocketWire(socket, systemClock), {
      clock: systemClock,
      requestTimeoutMs: 500,
      newRunId: counted(),
    })
    await expect(session.request("connect", {})).rejects.toThrow("send failed")
    await expect(session.request("connect", {})).rejects.toThrow("send failed")
  })

  it("refuses, before sending, a request whose frame is past the gateway's message limit", async () => {
    const sent: string[] = []
    const socket = {
      readyState: 1,
      send: (text: string) => void sent.push(text),
      addEventListener: () => {},
      close: () => {},
    } as unknown as WebSocket
    const session = new WireSession(new WebSocketWire(socket, systemClock), {
      clock: systemClock,
      requestTimeoutMs: 500,
      newRunId: counted(),
    })
    // Each quote is escaped once more in the frame: 2 bytes become 4.
    const quotes = '"'.repeat(bounds.maxRequestFrameBytes / 2)
    const refused = session.request("sessions.send", { text: quotes })
    await expect(refused).rejects.toBeInstanceOf(NessaRequestTooLargeError)
    await expect(refused).rejects.toMatchObject({ method: "sessions.send" })
    expect(sent).toEqual([])
    // At the limit exactly, it is sent.
    const envelope = JSON.stringify({
      type: "req",
      id: "2",
      method: "m",
      params: { t: "" },
    })
    void session
      .request("m", { t: "x".repeat(bounds.maxRequestFrameBytes - envelope.length) })
      .catch(() => {})
    expect(sent).toHaveLength(1)
    expect(new TextEncoder().encode(sent[0]).byteLength).toBe(bounds.maxRequestFrameBytes)
  })

  it("rejects RPC failures as NessaRpcError with wire code", async () => {
    const socket = {
      readyState: 1,
      send: () => {},
      addEventListener: () => {},
      close: () => {},
    } as unknown as WebSocket

    const session = new WireSession(new WebSocketWire(socket, systemClock), {
      clock: systemClock,
      requestTimeoutMs: 500,
      newRunId: counted(),
    })
    const pending = session.request("connect", {})
    session.dispatchFrame({
      type: "res",
      id: "1",
      ok: false,
      error: {
        code: "not_signed_in",
        message: "invalid auth token",
        applied: "no",
      },
    })

    await expect(pending).rejects.toBeInstanceOf(NessaRpcError)
    await expect(pending).rejects.toMatchObject({
      code: "not_signed_in",
      message: "invalid auth token",
      runId: "1",
    })
  })

  it("rejects every pending request with the typed close code and reason", async () => {
    const socket = {
      readyState: 1,
      send: () => {},
      addEventListener: () => {},
      close: () => {},
    } as unknown as WebSocket
    const session = new WireSession(new WebSocketWire(socket, systemClock), {
      clock: systemClock,
      newRunId: counted(),
    })
    const first = session.request("gateway.getHealth", {})
    const second = session.request("credentials.list", {})

    session.dispatchClose(4001, "not_signed_in")

    for (const pending of [first, second]) {
      await expect(pending).rejects.toBeInstanceOf(NessaConnectionClosedError)
      await expect(pending).rejects.toMatchObject({ code: 4001, reason: "not_signed_in" })
    }
  })

  it("accepts a larger response only for a pending record read", async () => {
    const listeners = new Map<string, (event: { data: string }) => void>()
    const close = vi.fn()
    const socket = {
      readyState: 1,
      send: () => {},
      addEventListener: (kind: string, handler: (event: { data: string }) => void) => {
        listeners.set(kind, handler)
      },
      close,
    } as unknown as WebSocket
    const session = new WireSession(new WebSocketWire(socket, systemClock), {
      clock: systemClock,
      newRunId: counted(),
    })
    const payload = { content: "x".repeat(bounds.maxOrdinaryResponseBytes) }
    const wire = (id: string) => JSON.stringify({ type: "res", id, ok: true, payload })
    expect(new TextEncoder().encode(wire("1")).length).toBeLessThan(
      bounds.maxRecordResponseBytes,
    )

    const record = session.request(ProductMethod.SessionsListRecords, {})
    listeners.get("message")?.({ data: wire("1") })
    await expect(record).resolves.toEqual(payload)

    const ordinary = session.request(ProductMethod.GatewayGetHealth, {})
    listeners.get("message")?.({ data: wire("2") })
    await expect(ordinary).rejects.toMatchObject({ code: 1009 })
    expect(close).toHaveBeenCalledOnce()
  })

  it("closes above the record ceiling before parsing JSON", async () => {
    const listeners = new Map<string, (event: { data: string }) => void>()
    const close = vi.fn()
    const socket = {
      readyState: 1,
      send: () => {},
      addEventListener: (kind: string, handler: (event: { data: string }) => void) => {
        listeners.set(kind, handler)
      },
      close,
    } as unknown as WebSocket
    const session = new WireSession(new WebSocketWire(socket, systemClock), {
      clock: systemClock,
      newRunId: counted(),
    })
    const pending = session.request(ProductMethod.SessionsListRecords, {})
    listeners.get("message")?.({
      data: "😀".repeat(Math.floor(bounds.maxRecordResponseBytes / 4) + 1),
    })
    await expect(pending).rejects.toMatchObject({ code: 1009 })
    expect(close).toHaveBeenCalledOnce()
  })
})

it.each([
  [undefined, "unknown"],
  ["no", "no"],
  ["unknown", "unknown"],
  ["perhaps", "unknown"],
  [null, "unknown"],
])(
  "reads whether a refused request happened (%s) and ignores what it doesn't know",
  async (said, told) => {
    vi.stubGlobal("WebSocket", { OPEN: 1 })
    try {
      let deliver = (_event: { data: string }) => {}
      let id = ""
      const socket = {
        readyState: 1,
        close() {},
        send: (text: string) => {
          id = (JSON.parse(text) as { id: string }).id
        },
        addEventListener: (type: string, listener: typeof deliver) => {
          if (type === "message") deliver = listener
        },
      } as unknown as WebSocket
      const session = new WireSession(new WebSocketWire(socket, systemClock), {
        clock: systemClock,
        newRunId: counted(),
      })
      const refused = session
        .request("groups.rename", {})
        .catch((error: unknown) => error)
      const error = { code: "name_taken", message: "taken", applied: said, hint: "later" }
      deliver({ data: JSON.stringify({ type: "res", id, ok: false, error }) })
      const thrown = await refused
      expect(thrown).toBeInstanceOf(NessaRpcError)
      expect(thrown).toMatchObject({ code: "name_taken", applied: told })
    } finally {
      vi.unstubAllGlobals()
    }
  },
)
