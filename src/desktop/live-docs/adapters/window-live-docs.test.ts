import { describe, expect, it, vi } from "vitest"
import { decodeSyncFrame, encodeSyncFrame } from "./gateway/binary-sync-codec"
import type { BinarySocket } from "./gateway/binary-ws-client"
import { gatewayDocLink } from "./gateway/doc-link"
import type { DocClient } from "./gateway/gateway-docs"
import {
  BINARY_WS_STORAGE_KEY,
  binaryWsEndpointsOf,
  binaryWsUrlOf,
  docsConnectionFor,
  isBinaryWsEnabled,
  mintBinaryWsEndpoint,
  resolveBinaryWsToken,
} from "./window-live-docs"

function fakeSocket() {
  const sent: (string | Uint8Array)[] = []
  const listeners = new Map<string, ((event?: unknown) => void)[]>()
  const socket: BinarySocket & {
    emit(type: string, event?: unknown): void
    readonly sent: (string | Uint8Array)[]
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
      for (const listener of listeners.get(type) ?? []) listener(event)
    },
  }
  return socket
}

function fakeControl() {
  const joinDoc = vi.fn(async () => ({
    liveId: "rpc-live-1",
    writerId: 3,
    canWrite: true,
    head: 4,
    parts: 0,
  }))
  const saveDocVersion = vi.fn(async ({ liveId }: { liveId: string }) => ({
    liveId,
    version: 7,
  }))
  const control = {
    cloud: {
      joinDoc,
      saveDocVersion,
      keepDoc: vi.fn(),
      getDocPersonKey: vi.fn(),
      getDocPart: vi.fn(),
      changeDoc: vi.fn(),
      setDocPresence: vi.fn(),
      leaveDoc: vi.fn(),
    } as unknown as DocClient["cloud"],
    docs: {
      follow: vi.fn(() => () => {}),
    },
    connectionState: { status: "connected" as const },
    onConnectionStateChange: () => () => {},
  } satisfies DocClient
  return { control, joinDoc, saveDocVersion }
}

describe("binaryWs feature flag and endpoint resolution", () => {
  it("defaults to disabled when neither localStorage nor query flag is set", () => {
    expect(isBinaryWsEnabled(undefined)).toBe(false)
    expect(
      isBinaryWsEnabled({
        localStorage: { getItem: () => null } as unknown as Storage,
        location: { search: "" } as Location,
      }),
    ).toBe(false)
    expect(
      isBinaryWsEnabled({
        localStorage: { getItem: () => "0" } as unknown as Storage,
        location: { search: "?binaryWs=0" } as Location,
      }),
    ).toBe(false)
  })

  it("enables binaryWs when opted in via localStorage or query param", () => {
    expect(
      isBinaryWsEnabled({
        localStorage: {
          getItem: (key: string) => (key === BINARY_WS_STORAGE_KEY ? "1" : null),
        } as unknown as Storage,
      }),
    ).toBe(true)
    expect(
      isBinaryWsEnabled({
        localStorage: {
          getItem: () => {
            throw new Error("storage blocked")
          },
        } as unknown as Storage,
        location: { search: "?binaryWs=1" } as Location,
      }),
    ).toBe(true)
  })

  it("derives ws(s) /ws/live-docs URLs from http(s) and ws(s) gateway URLs", () => {
    expect(binaryWsUrlOf("http://127.0.0.1:7421")).toBe(
      "ws://127.0.0.1:7421/ws/live-docs",
    )
    expect(binaryWsUrlOf("https://gateway.example.com/team/session")).toBe(
      "wss://gateway.example.com/ws/live-docs",
    )
    expect(binaryWsUrlOf("ws://localhost:8080/session")).toBe(
      "ws://localhost:8080/ws/live-docs",
    )
    expect(binaryWsUrlOf("wss://docs.example.com:8443/session")).toBe(
      "wss://docs.example.com:8443/ws/live-docs",
    )
    expect(binaryWsUrlOf("local")).toBeUndefined()
    expect(binaryWsUrlOf("ftp://example.com")).toBeUndefined()
    expect(binaryWsUrlOf(undefined)).toBeUndefined()
  })
})

describe("docsConnectionFor transport selection", () => {
  it("selects JSON-RPC docsConnection by default when endpoint is undefined", async () => {
    const { control, joinDoc, saveDocVersion } = fakeControl()
    const createSocket = vi.fn()
    const conn = docsConnectionFor({
      control,
      endpoint: undefined,
      createSocket,
    })

    const joined = await conn.docs.join("art-1")
    expect(createSocket).not.toHaveBeenCalled()
    expect(joinDoc).toHaveBeenCalledWith({ artifactId: "art-1" })
    expect(joined.liveId).toBe("rpc-live-1")
    expect(await conn.docs.saveVersion("rpc-live-1")).toBe(7)
    expect(saveDocVersion).toHaveBeenCalledWith({ liveId: "rpc-live-1" })
  })

  it("selects binaryWsDocsConnection when opted in and delegates saveVersion through control.cloud", async () => {
    const { control, joinDoc, saveDocVersion } = fakeControl()
    const socket = fakeSocket()
    const createSocket = vi.fn(() => socket)
    const conn = docsConnectionFor({
      control,
      endpoint: { url: "wss://gateway.example.com/ws/live-docs", ticket: "t-123" },
      createSocket,
    })

    expect(createSocket).toHaveBeenCalledWith("wss://gateway.example.com/ws/live-docs")
    socket.emit("open")
    expect(socket.sent[0]).toBe("t-123")

    const joining = conn.docs.join("art-2")
    const frame = decodeSyncFrame(socket.sent[1] as Uint8Array)
    expect(frame).toEqual({
      ok: true,
      frame: {
        docId: "art-2",
        message: { kind: "sync_step_1", payload: new Uint8Array(0) },
      },
    })
    socket.emit("message", {
      data: encodeSyncFrame({
        docId: "art-2",
        message: {
          kind: "sync_step_2",
          writer: 11,
          canWrite: true,
          head: 9n,
          payload: new Uint8Array([1, 2, 3]),
        },
      }),
    })
    const joined = await joining
    expect(joinDoc).not.toHaveBeenCalled()
    expect(joined).toEqual({
      liveId: "art-2",
      writer: 11,
      canWrite: true,
      head: 9,
      parts: 1,
    })
    expect(await conn.docs.saveVersion("art-2")).toBe(7)
    expect(saveDocVersion).toHaveBeenCalledWith({ liveId: "art-2" })
  })
})

describe("mintBinaryWsEndpoint", () => {
  it("mints a fresh single-use ticket via POST /ws/live-docs/ticket on each call", async () => {
    let minted = 0
    const fetchFn = vi.fn(async () => {
      minted += 1
      return new Response(JSON.stringify({ ticket: `ticket-${minted}` }), {
        status: 200,
        headers: { "content-type": "application/json" },
      })
    }) as unknown as typeof fetch

    const first = await mintBinaryWsEndpoint({
      rawUrl: "https://gateway.example.com/team/session",
      bearerToken: "tok-1",
      fetchFn,
    })
    const second = await mintBinaryWsEndpoint({
      rawUrl: "ws://127.0.0.1:7421/session",
      fetchFn,
    })

    expect(first).toEqual({
      url: "wss://gateway.example.com/ws/live-docs",
      ticket: "ticket-1",
    })
    expect(second).toEqual({
      url: "ws://127.0.0.1:7421/ws/live-docs",
      ticket: "ticket-2",
    })
    expect(fetchFn).toHaveBeenNthCalledWith(
      1,
      "https://gateway.example.com/ws/live-docs/ticket",
      {
        method: "POST",
        credentials: "include",
        signal: expect.any(AbortSignal),
        headers: { Authorization: "Bearer tok-1" },
      },
    )
    expect(fetchFn).toHaveBeenNthCalledWith(
      2,
      "http://127.0.0.1:7421/ws/live-docs/ticket",
      {
        method: "POST",
        credentials: "include",
        signal: expect.any(AbortSignal),
      },
    )
  })

  it("preserves routing query parameters on both wsUrl and ticketUrl", async () => {
    expect(
      binaryWsEndpointsOf("https://edge.example.com/team/session?doc_id=doc-9&org=acme"),
    ).toEqual({
      wsUrl: "wss://edge.example.com/ws/live-docs?doc_id=doc-9&org=acme",
      ticketUrl: "https://edge.example.com/ws/live-docs/ticket?doc_id=doc-9&org=acme",
    })
    const fetchFn = vi.fn(
      async () =>
        new Response(JSON.stringify({ ticket: "edge-ticket" }), { status: 200 }),
    ) as unknown as typeof fetch
    const endpoint = await mintBinaryWsEndpoint({
      rawUrl: "https://edge.example.com/team/session?doc_id=doc-9&org=acme",
      fetchFn,
    })
    expect(endpoint).toEqual({
      url: "wss://edge.example.com/ws/live-docs?doc_id=doc-9&org=acme",
      ticket: "edge-ticket",
    })
    expect(fetchFn).toHaveBeenCalledWith(
      "https://edge.example.com/ws/live-docs/ticket?doc_id=doc-9&org=acme",
      {
        method: "POST",
        credentials: "include",
        signal: expect.any(AbortSignal),
      },
    )
  })

  it("aborts a stalled ticket request on deadline and returns undefined", async () => {
    let fireTimeout: (() => void) | undefined
    const cancel = vi.fn()
    const after = vi.fn((_ms: number, run: () => void) => {
      fireTimeout = run
      return cancel
    })
    const fetchFn = vi.fn(
      (_url: string, init?: RequestInit) =>
        new Promise<Response>((_resolve, reject) => {
          init?.signal?.addEventListener("abort", () => {
            reject(new DOMException("aborted", "AbortError"))
          })
        }),
    ) as unknown as typeof fetch

    const pending = mintBinaryWsEndpoint({
      rawUrl: "https://gateway.example.com",
      fetchFn,
      timeoutMs: 250,
      after,
    })
    expect(after).toHaveBeenCalledWith(250, expect.any(Function))
    fireTimeout?.()
    expect(await pending).toBeUndefined()
    expect(cancel).toHaveBeenCalledTimes(1)
  })

  it("returns undefined on non-2xx, invalid payload, or network error so caller falls back to JSON-RPC", async () => {
    const unauthorized = vi.fn(
      async () => new Response(null, { status: 401 }),
    ) as unknown as typeof fetch
    const emptyTicket = vi.fn(
      async () => new Response(JSON.stringify({ ticket: "" }), { status: 200 }),
    ) as unknown as typeof fetch
    const broken = vi.fn(async () => {
      throw new Error("network down")
    }) as unknown as typeof fetch

    expect(
      await mintBinaryWsEndpoint({
        rawUrl: "https://gateway.example.com",
        fetchFn: unauthorized,
      }),
    ).toBeUndefined()
    expect(
      await mintBinaryWsEndpoint({
        rawUrl: "https://gateway.example.com",
        fetchFn: emptyTicket,
      }),
    ).toBeUndefined()
    expect(
      await mintBinaryWsEndpoint({
        rawUrl: "https://gateway.example.com",
        fetchFn: broken,
      }),
    ).toBeUndefined()
    expect(
      await mintBinaryWsEndpoint({
        rawUrl: "local",
        fetchFn: unauthorized,
      }),
    ).toBeUndefined()
  })
})

describe("resolveBinaryWsToken", () => {
  it("loads local bridged surface credentials and remote gateway bearer tokens for ticket minting", async () => {
    const load = vi.fn(async () => "local-surface-token")
    const localToken = await resolveBinaryWsToken({
      isLocal: true,
      gatewayId: "local",
      sessionUrl: "ws://127.0.0.1:7421/session",
      wsUrl: "ws://127.0.0.1:7421/ws/live-docs",
      bridged: { credentialSource: { load }, stage: "dev" },
    })
    expect(localToken).toBe("local-surface-token")
    expect(load).toHaveBeenCalledWith({
      clientId: "nessa-panel",
      stage: "dev",
      url: "ws://127.0.0.1:7421/session",
    })

    const remoteToken = await resolveBinaryWsToken({
      isLocal: false,
      gatewayId: "gw-remote",
      registryToken: (id) => (id === "gw-remote" ? "remote-jwt-token" : undefined),
    })
    expect(remoteToken).toBe("remote-jwt-token")

    const fetchFn = vi.fn(
      async () =>
        new Response(JSON.stringify({ ticket: "minted-remote" }), { status: 200 }),
    ) as unknown as typeof fetch
    const endpoint = await mintBinaryWsEndpoint({
      rawUrl: "https://remote.example.com",
      bearerToken: remoteToken,
      fetchFn,
    })
    expect(endpoint).toEqual({
      url: "wss://remote.example.com/ws/live-docs",
      ticket: "minted-remote",
    })
    expect(fetchFn).toHaveBeenCalledWith(
      "https://remote.example.com/ws/live-docs/ticket",
      {
        method: "POST",
        credentials: "include",
        signal: expect.any(AbortSignal),
        headers: { Authorization: "Bearer remote-jwt-token" },
      },
    )
  })

  it("returns undefined cleanly when local credential loading fails", async () => {
    const failing = vi.fn(async () => {
      throw new Error("no credential")
    })
    expect(
      await resolveBinaryWsToken({
        isLocal: true,
        gatewayId: "local",
        sessionUrl: "ws://127.0.0.1:7421/session",
        bridged: { credentialSource: { load: failing }, stage: "prod" },
      }),
    ).toBeUndefined()
  })
})

describe("gatewayDocLink binary socket disposal", () => {
  it("closes owned binary sockets on unfollow and when connection resolves after stop", async () => {
    const { control } = fakeControl()
    const firstSocket = fakeSocket()
    const firstClose = vi.spyOn(firstSocket, "close")
    const link = gatewayDocLink({
      connected: async () =>
        docsConnectionFor({
          control,
          endpoint: { url: "wss://gateway.example.com/ws/live-docs", ticket: "t1" },
          createSocket: () => firstSocket,
        }),
      after: () => () => {},
      retryMs: 50,
    })
    const stopFirst = link.follow(() => {})
    await Promise.resolve()
    stopFirst()
    expect(firstClose).toHaveBeenCalledTimes(1)

    const lateSocket = fakeSocket()
    const lateClose = vi.spyOn(lateSocket, "close")
    let resolveLate: ((conn: ReturnType<typeof docsConnectionFor>) => void) | undefined
    const lateLink = gatewayDocLink({
      connected: () =>
        new Promise((resolve) => {
          resolveLate = resolve
        }),
      after: () => () => {},
      retryMs: 50,
    })
    const stopLate = lateLink.follow(() => {})
    stopLate()
    resolveLate?.(
      docsConnectionFor({
        control,
        endpoint: { url: "wss://gateway.example.com/ws/live-docs", ticket: "t2" },
        createSocket: () => lateSocket,
      }),
    )
    await Promise.resolve()
    expect(lateClose).toHaveBeenCalledTimes(1)
  })
})
