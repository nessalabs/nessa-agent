import { describe, expect, it } from "vitest"
import { decodeSyncFrame, encodeSyncFrame, type SyncFrame } from "./binary-sync-codec"
import { createBinaryWsDocClient, type BinarySocket } from "./binary-ws-client"

class FakeBinarySocket implements BinarySocket {
  readyState = 0
  binaryType = "blob"
  readonly sent: Array<string | Uint8Array> = []
  closed = false
  private readonly openListeners: Array<() => void> = []
  private readonly closeListeners: Array<() => void> = []
  private readonly errorListeners: Array<() => void> = []
  private readonly messageListeners: Array<(event: { data: unknown }) => void> = []

  send(data: string | Uint8Array): void {
    this.sent.push(data)
  }

  close(): void {
    this.closed = true
    this.readyState = 3
  }

  addEventListener(type: "open" | "close" | "error", listener: () => void): void
  addEventListener(type: "message", listener: (event: { data: unknown }) => void): void
  addEventListener(
    type: "open" | "close" | "error" | "message",
    listener: (() => void) | ((event: { data: unknown }) => void),
  ): void {
    if (type === "message") {
      this.messageListeners.push(listener as (event: { data: unknown }) => void)
    } else if (type === "open") {
      this.openListeners.push(listener as () => void)
    } else if (type === "close") {
      this.closeListeners.push(listener as () => void)
    } else {
      this.errorListeners.push(listener as () => void)
    }
  }

  emitOpen(): void {
    this.readyState = 1
    for (const fn of this.openListeners) fn()
  }

  emitBinary(bytes: Uint8Array): void {
    for (const fn of this.messageListeners) {
      fn({
        data: bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength),
      })
    }
  }
}

describe("binary-ws-client", () => {
  it("authenticates with ticket, queues frames until open, and decodes inbound frames", () => {
    const socket = new FakeBinarySocket()
    const received: SyncFrame[] = []
    const errors: string[] = []

    const client = createBinaryWsDocClient({
      url: "ws://127.0.0.1:7421/ws/live-docs",
      ticket: "ticket-uuid-1",
      createSocket: () => socket,
      onFrame: (frame) => received.push(frame),
      onError: (reason) => errors.push(reason),
    })

    client.join("doc-1")
    client.sendUpdate("doc-1", new Uint8Array([1, 2, 3]))
    expect(socket.sent).toHaveLength(0)

    socket.emitOpen()
    expect(socket.sent).toHaveLength(3)
    expect(socket.sent[0]).toBe("ticket-uuid-1")
    expect(decodeSyncFrame(socket.sent[1] as Uint8Array)).toEqual({
      ok: true,
      frame: {
        docId: "doc-1",
        message: { kind: "sync_step_1", payload: new Uint8Array(0) },
      },
    })
    expect(decodeSyncFrame(socket.sent[2] as Uint8Array)).toEqual({
      ok: true,
      frame: {
        docId: "doc-1",
        message: { kind: "update", seq: 0n, payload: new Uint8Array([1, 2, 3]) },
      },
    })

    client.leave("doc-1")
    expect(decodeSyncFrame(socket.sent[3] as Uint8Array)).toEqual({
      ok: true,
      frame: {
        docId: "doc-1",
        message: { kind: "leave" },
      },
    })

    const ackFrame: SyncFrame = { docId: "doc-1", message: { kind: "ack", seq: 42n } }
    socket.emitBinary(encodeSyncFrame(ackFrame))
    expect(received).toEqual([ackFrame])
    expect(errors).toEqual([])

    client.close()
    expect(socket.closed).toBe(true)
  })
})
