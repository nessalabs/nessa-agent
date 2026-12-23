import { describe, expect, it, vi } from "vitest"

import { connectAppSession, connectDevSession, SessionHealthError } from "./dev-session"
import { createSessionHandle } from "./handle"

describe("connectDevSession", () => {
  it("closes the client when health fails after connect", async () => {
    const close = vi.fn()
    const connect = vi.fn().mockResolvedValue({
      productSession: { version: 1 },
      server: {
        health: vi.fn().mockRejectedValue(new Error("health boom")),
      },
      close,
    })

    await expect(connectDevSession({ connect })).rejects.toBeInstanceOf(
      SessionHealthError,
    )
    expect(close).toHaveBeenCalledTimes(1)
  })

  it("returns the client when product authentication and health succeed", async () => {
    const close = vi.fn()
    const hello = {
      version: 1,
      gatewayId: "gateway",
      buildVersion: "0.2.1",
      principalId: "panel",
      organizationId: "org",
      membershipId: "panel-member",
      credentialId: "panel-token",
      audienceId: "gateway",
      expiresAt: null,
      grants: [],
      complete: true,
      methods: ["server.health"],
    }
    const health = { ok: true, runtimeStatus: "ready", uptimeMs: 1 }
    const ping = vi.fn().mockImplementation(async (nonce: string) => ({
      ok: true as const,
      nonce,
    }))
    const client = {
      productSession: hello,
      server: { health: vi.fn().mockResolvedValue(health), ping },
      close,
    }
    const connect = vi.fn().mockResolvedValue(client)

    const established = await connectDevSession({ connect })
    expect(established.client).toBe(client)
    expect(established.hello).toEqual(hello)
    expect(established.health).toEqual(health)
    expect(ping).not.toHaveBeenCalled()
    expect(connect).toHaveBeenCalledWith(
      expect.objectContaining({
        profile: "product",
        client: expect.objectContaining({ id: "nessa-panel" }),
        surface: expect.objectContaining({ kind: "panel" }),
      }),
    )
    expect(close).not.toHaveBeenCalled()
  })

  it("passes the configured credential source without supplying a dev token", async () => {
    const source = { load: vi.fn(async () => "private") }
    const endpointSource = { load: vi.fn(async () => "ws://127.0.0.1:9137") }
    const connect = vi.fn().mockResolvedValue({
      productSession: {},
      server: { health: vi.fn(async () => ({})) },
      close: vi.fn(),
    })
    await connectDevSession({
      connect,
      credentialSource: source,
      endpointSource,
      stage: "ci",
    })
    expect(connect).toHaveBeenCalledWith(
      expect.objectContaining({
        profile: "product",
        stage: "ci",
        credentialSource: source,
        endpointSource,
      }),
    )
    expect(connect.mock.calls[0][0].auth).toBeUndefined()
  })

  it("uses an explicit gateway origin without consulting endpoint discovery", async () => {
    const endpointSource = { load: vi.fn(async () => "ws://127.0.0.1:9137") }
    const connect = vi.fn().mockResolvedValue({
      productSession: {},
      server: { health: vi.fn(async () => ({})) },
      close: vi.fn(),
    })

    await connectDevSession({
      connect,
      gatewayBaseUrl: "https://127.0.0.1:42177",
      endpointSource,
    })

    expect(connect).toHaveBeenCalledWith(
      expect.objectContaining({ url: "wss://127.0.0.1:42177" }),
    )
    expect(connect.mock.calls[0][0].endpointSource).toBeUndefined()
  })

  it("keeps browser-cookie sessions on their supplied browser URL", async () => {
    const connect = vi.fn().mockResolvedValue({
      productSession: {},
      server: { health: vi.fn(async () => ({})) },
      close: vi.fn(),
    })

    await connectDevSession({
      connect,
      browserUrl: "ws://127.0.0.1:1420/browser/session",
      gatewayBaseUrl: "http://127.0.0.1:42177",
    })

    expect(connect).toHaveBeenCalledWith(
      expect.objectContaining({
        url: "ws://127.0.0.1:1420/browser/session",
        auth: { browserCookie: true },
      }),
    )
  })
})

describe("session client handle", () => {
  it("stores and clears the live client outside Redux", () => {
    const fake = { close: vi.fn() } as never
    const handle = createSessionHandle()
    handle.set(fake)
    expect(handle.get()).toBe(fake)
    handle.set(null)
    expect(handle.get()).toBeNull()
  })
})

describe("connectAppSession", () => {
  it("[PAGECLIENT-008|test|window-waits-as-usual] keeps the client's own time limit, which a page counts on", async () => {
    const connect = vi.fn().mockResolvedValue({})
    await connectAppSession("secret", { connect })
    expect(connect).toHaveBeenCalledOnce()
    expect(connect.mock.calls[0]?.[0]).not.toHaveProperty("config")
  })
})
