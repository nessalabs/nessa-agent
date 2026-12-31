import { describe, expect, it, vi } from "vitest"
import { decodeSyncFrame, encodeSyncFrame } from "./binary-sync-codec"
import type { BinarySocket } from "./binary-ws-client"
import { binaryWsDocsConnection } from "./binary-ws-docs"
import type { DocClient } from "./gateway-docs"

function fakeSocket() {
  const sent: (string | Uint8Array)[] = []
  const listeners = new Map<string, ((event?: unknown) => void)[]>()
  const socket: BinarySocket & {
    emit(type: string, event?: unknown): void
    sent: (string | Uint8Array)[]
    readyState: number
  } = {
    readyState: 1,
    binaryType: "",
    sent,
    send(data) {
      sent.push(data)
    },
    close() {
      socket.readyState = 3
      socket.emit("close")
    },
    addEventListener(type, listener) {
      const list = listeners.get(type) ?? []
      list.push(listener as (event?: unknown) => void)
      listeners.set(type, list)
    },
    emit(type, event) {
      for (const listener of listeners.get(type) ?? []) {
        listener(event)
      }
    },
  }
  return socket
}

function fakeControl(): Pick<
  DocClient,
  "cloud" | "connectionState" | "onConnectionStateChange"
> {
  return {
    cloud: {
      keepDoc: vi.fn(),
      getDocPersonKey: vi.fn(),
      getDocPart: vi.fn(),
    } as unknown as DocClient["cloud"],
    connectionState: { status: "connected" },
    onConnectionStateChange: () => () => {},
  }
}

describe("binaryWsDocsConnection", () => {
  it("joins with real writer/canWrite/head metadata and reads snapshot without getDocPart", async () => {
    const socket = fakeSocket()
    const control = fakeControl()
    const conn = binaryWsDocsConnection({
      control,
      url: "ws://localhost/ws/live-docs",
      createSocket: () => socket,
    })

    const joinPromise = conn.docs.join("doc-1", new Uint8Array([1, 2]))
    expect(socket.sent).toHaveLength(1)
    const sent = decodeSyncFrame(socket.sent[0] as Uint8Array)
    expect(sent).toEqual({
      ok: true,
      frame: {
        docId: "doc-1",
        message: { kind: "sync_step_1", payload: new Uint8Array([1, 2]) },
      },
    })

    const snapshot = new Uint8Array([9, 8, 7, 6])
    socket.emit("message", {
      data: encodeSyncFrame({
        docId: "doc-1",
        message: {
          kind: "sync_step_2",
          writer: 77,
          canWrite: false,
          head: 15n,
          payload: snapshot,
        },
      }),
    })

    const joined = await joinPromise
    expect(joined).toEqual({
      liveId: "doc-1",
      writer: 77,
      canWrite: false,
      head: 15,
      parts: 1,
    })

    const bytes = await conn.docs.state(joined)
    expect(bytes).toEqual(snapshot)
    expect(control.cloud.getDocPart).not.toHaveBeenCalled()

    await conn.docs.leave("doc-1")
    expect(decodeSyncFrame(socket.sent[1] as Uint8Array)).toEqual({
      ok: true,
      frame: { docId: "doc-1", message: { kind: "leave" } },
    })
  })

  it("sends binary updates, resolves acks, and dispatches seq/writer/ended/error events", async () => {
    const socket = fakeSocket()
    const conn = binaryWsDocsConnection({
      control: fakeControl(),
      url: "ws://localhost/ws/live-docs",
      createSocket: () => socket,
    })

    const changed = vi.fn()
    const presence = vi.fn()
    const ended = vi.fn()
    const unreadable = vi.fn()
    const stop = conn.docs.follow({ changed, presence, ended, unreadable })

    const ackPromise = conn.docs.change("doc-2", new Uint8Array([4, 5]))
    socket.emit("message", {
      data: encodeSyncFrame({
        docId: "doc-2",
        message: { kind: "ack", seq: 42n },
      }),
    })
    expect(await ackPromise).toBe(42)

    const refusedChange = conn.docs.change("doc-2", new Uint8Array([6]))
    socket.emit("message", {
      data: encodeSyncFrame({
        docId: "doc-2",
        message: { kind: "error", code: "read_only" },
      }),
    })
    await expect(refusedChange).rejects.toMatchObject({ code: "read_only" })

    socket.emit("message", {
      data: encodeSyncFrame({
        docId: "doc-2",
        message: { kind: "update", seq: 43n, payload: new Uint8Array([7, 8]) },
      }),
    })
    expect(changed).toHaveBeenCalledWith(
      expect.objectContaining({
        liveId: "doc-2",
        seq: 43,
        data: new Uint8Array([7, 8]),
        more: false,
      }),
    )

    socket.emit("message", {
      data: encodeSyncFrame({
        docId: "doc-2",
        message: { kind: "awareness", writer: 11, payload: new Uint8Array([1, 2]) },
      }),
    })
    expect(presence).toHaveBeenCalledWith(
      expect.objectContaining({
        liveId: "doc-2",
        writer: 11,
        here: true,
        at: new Uint8Array([1, 2]),
      }),
    )

    socket.emit("message", {
      data: encodeSyncFrame({
        docId: "doc-2",
        message: { kind: "presence_left", writer: 11 },
      }),
    })
    expect(presence).toHaveBeenCalledWith(
      expect.objectContaining({
        liveId: "doc-2",
        writer: 11,
        here: false,
      }),
    )

    socket.emit("message", {
      data: encodeSyncFrame({
        docId: "doc-2",
        message: { kind: "ended", reason: "access_ended" },
      }),
    })
    expect(ended).toHaveBeenCalledWith("doc-2", "access_ended")

    stop()
  })

  it("waits for open before reporting connected and rejects pending joins on close", async () => {
    const socket = fakeSocket()
    socket.readyState = 0
    const conn = binaryWsDocsConnection({
      control: fakeControl(),
      url: "ws://localhost/ws/live-docs",
      createSocket: () => socket,
    })

    expect(conn.connectionState.status).toBe("reconnecting")
    const states: string[] = []
    conn.onConnectionStateChange((next) => states.push(next.status))

    socket.readyState = 1
    socket.emit("open")
    expect(conn.connectionState.status).toBe("connected")

    const joinPromise = conn.docs.join("doc-3")
    socket.emit("close")

    await expect(joinPromise).rejects.toThrow("binary live-docs socket closed")
    expect(conn.connectionState.status).toBe("closed")
    expect(states).toEqual(["connected", "closed"])
  })

  it("routes error replies in FIFO order when change precedes join", async () => {
    const socket = fakeSocket()
    const conn = binaryWsDocsConnection({
      control: fakeControl(),
      url: "ws://localhost/ws/live-docs",
      createSocket: () => socket,
    })

    const changePromise = conn.docs.change("doc-a", new Uint8Array([1]))
    const joinPromise = conn.docs.join("doc-a")

    socket.emit("message", {
      data: encodeSyncFrame({
        docId: "doc-a",
        message: { kind: "error", code: "read_only" },
      }),
    })
    socket.emit("message", {
      data: encodeSyncFrame({
        docId: "doc-a",
        message: {
          kind: "sync_step_2",
          writer: 19,
          canWrite: false,
          head: 5n,
          payload: new Uint8Array([3, 4]),
        },
      }),
    })

    await expect(changePromise).rejects.toMatchObject({ code: "read_only" })
    const joined = await joinPromise
    expect(joined).toEqual({
      liveId: "doc-a",
      writer: 19,
      canWrite: false,
      head: 5,
      parts: 1,
    })
    expect(await conn.docs.state(joined)).toEqual(new Uint8Array([3, 4]))
  })

  it("retains tombstones across leave and rejoin so stale SyncStep2 does not resolve a newer join", async () => {
    const socket = fakeSocket()
    const conn = binaryWsDocsConnection({
      control: fakeControl(),
      url: "ws://localhost/ws/live-docs",
      createSocket: () => socket,
    })

    const firstJoin = conn.docs.join("doc-b")
    await conn.docs.leave("doc-b")
    await expect(firstJoin).rejects.toMatchObject({ code: "live_ended" })

    const secondJoin = conn.docs.join("doc-b")

    socket.emit("message", {
      data: encodeSyncFrame({
        docId: "doc-b",
        message: {
          kind: "sync_step_2",
          writer: 101,
          canWrite: true,
          head: 1n,
          payload: new Uint8Array([1]),
        },
      }),
    })
    socket.emit("message", {
      data: encodeSyncFrame({
        docId: "doc-b",
        message: {
          kind: "sync_step_2",
          writer: 202,
          canWrite: true,
          head: 2n,
          payload: new Uint8Array([2, 2]),
        },
      }),
    })

    const joined = await secondJoin
    expect(joined).toEqual({
      liveId: "doc-b",
      writer: 202,
      canWrite: true,
      head: 2,
      parts: 1,
    })
    expect(await conn.docs.state(joined)).toEqual(new Uint8Array([2, 2]))
  })

  it("does not enqueue an operation when frame encoding throws", async () => {
    const socket = fakeSocket()
    const conn = binaryWsDocsConnection({
      control: fakeControl(),
      url: "ws://localhost/ws/live-docs",
      createSocket: () => socket,
    })

    await expect(
      conn.docs.change("doc-c", new Uint8Array(16 * 1024 * 1024 + 1)),
    ).rejects.toThrow(RangeError)

    const joinPromise = conn.docs.join("doc-c")
    socket.emit("message", {
      data: encodeSyncFrame({
        docId: "doc-c",
        message: {
          kind: "sync_step_2",
          writer: 9,
          canWrite: true,
          head: 3n,
          payload: new Uint8Array([5]),
        },
      }),
    })

    const joined = await joinPromise
    expect(joined).toEqual({
      liveId: "doc-c",
      writer: 9,
      canWrite: true,
      head: 3,
      parts: 1,
    })
  })

  it("delegates saveVersion to an injected callback and propagates refusals", async () => {
    const socket = fakeSocket()
    const saveVersion = vi.fn(async () => 12)
    const conn = binaryWsDocsConnection({
      control: fakeControl(),
      url: "ws://localhost/ws/live-docs",
      createSocket: () => socket,
      saveVersion,
    })

    await expect(conn.docs.saveVersion("doc-custom")).resolves.toBe(12)
    expect(saveVersion).toHaveBeenCalledWith("doc-custom")

    const refusal = new Error("version_limit_reached")
    saveVersion.mockRejectedValueOnce(refusal)
    await expect(conn.docs.saveVersion("doc-custom")).rejects.toBe(refusal)
  })

  it("refuses saveVersion with not_supported when no callback is provided", async () => {
    const socket = fakeSocket()
    const conn = binaryWsDocsConnection({
      control: fakeControl(),
      url: "ws://localhost/ws/live-docs",
      createSocket: () => socket,
    })

    await expect(conn.docs.saveVersion("doc-save")).rejects.toMatchObject({
      code: "not_supported",
    })
  })
})
