import { describe, expect, it, vi } from "vitest"
import {
  connectBrowserSession,
  createBrowserAuth,
  browserSessionUrl,
  takeLoginCode,
} from "./browser-auth"
it("restores through an HttpOnly cookie without requesting or storing a token", async () => {
  const request = vi
    .fn<typeof fetch>()
    .mockResolvedValue(new Response(null, { status: 204 }))
  const auth = createBrowserAuth(request, memoryStorage())
  expect(await auth.restore()).toBe(true)
  await auth.logout()
  expect(request.mock.calls.map(([url]) => url)).toEqual([
    "/browser/check",
    "/browser/logout",
  ])
  expect(request.mock.calls[0]?.[1]).toMatchObject({
    method: "POST",
    credentials: "same-origin",
    headers: { "X-Nessa-Browser": "1" },
  })
  expect(request.mock.calls[0]?.[1]?.body).toBeUndefined()
})
it("sends the submitted token only to login and treats expired sessions as signed out", async () => {
  const request = vi
    .fn<typeof fetch>()
    .mockResolvedValueOnce(new Response(null, { status: 204 }))
    .mockResolvedValue(new Response(null, { status: 401 }))
  const auth = createBrowserAuth(request, memoryStorage())
  await auth.login(" test ")
  expect(request.mock.calls[0]?.[1]?.body).toBe('{"token":"test"}')
  expect(await auth.restore()).toBe(false)
  await expect(auth.logout()).rejects.toThrow("sign-out could not be confirmed")
  await expect(auth.login("wrong")).rejects.toThrow("rejected")
})

function memoryStorage() {
  const data = new Map<string, string>()
  return {
    getItem: (key: string) => data.get(key) ?? null,
    setItem: (key: string, value: string) => {
      data.set(key, value)
    },
    removeItem: (key: string) => {
      data.delete(key)
    },
  }
}
it("keeps a logout fence across refresh when the response is lost", async () => {
  const storage = memoryStorage()
  const request = vi
    .fn<typeof fetch>()
    .mockRejectedValueOnce(new Error("lost response"))
    .mockResolvedValue(new Response(null, { status: 204 }))
  const first = createBrowserAuth(request, storage)
  await expect(first.logout()).rejects.toThrow("lost response")
  const refreshed = createBrowserAuth(request, storage)
  expect(await refreshed.restore()).toBe(false)
  expect(request.mock.calls.map(([path]) => path)).toEqual([
    "/browser/logout",
    "/browser/logout",
  ])
  expect(await refreshed.restore()).toBe(true)
})
it("keeps unavailable session checks retryable instead of interpreting them as logout", async () => {
  const request = vi
    .fn<typeof fetch>()
    .mockResolvedValue(new Response(null, { status: 503 }))
  await expect(
    createBrowserAuth(request, memoryStorage()).restore(),
  ).rejects.toMatchObject({ code: "temporarily_unavailable" })
})

it("selects a same-origin socket over HTTPS, or plain HTTP only on loopback", () => {
  for (const host of [
    "127.0.0.1",
    "[::1]",
    "localhost",
    "example.com",
    "127.0.0.1.evil.example",
  ]) {
    expect(browserSessionUrl(`https://${host}:1443/`)).toBe(
      `wss://${host}:1443/browser/session`,
    )
    if (["127.0.0.1", "[::1]"].includes(host))
      expect(browserSessionUrl(`http://${host}:1420/`)).toBe(
        `ws://${host}:1420/browser/session`,
      )
    else expect(() => browserSessionUrl(`http://${host}:1420/`)).toThrow()
  }
  expect(() => browserSessionUrl("file:///index.html")).toThrow()
  expect(() => browserSessionUrl("http://user@127.0.0.1:1420/")).toThrow()
})

it("spends a sign-in link's code once through claim, never as a token", async () => {
  const request = vi
    .fn<typeof fetch>()
    .mockResolvedValueOnce(new Response(null, { status: 204 }))
    .mockResolvedValue(new Response(null, { status: 401 }))
  const auth = createBrowserAuth(request, memoryStorage())
  const code = "a".repeat(64)
  await auth.claim(code)
  expect(request.mock.calls[0]?.[0]).toBe("/browser/claim")
  expect(request.mock.calls[0]?.[1]?.body).toBe(JSON.stringify({ code }))
  await expect(auth.claim(code)).rejects.toThrow("expired")
})

it("takes the login code out of the address before anything else reads it", () => {
  const replaced: string[] = []
  const code = "0123456789abcdef".repeat(4)
  expect(
    takeLoginCode({ pathname: "/", search: "?gateway", hash: `#login=${code}` }, (url) =>
      replaced.push(url),
    ),
  ).toBe(code)
  expect(replaced).toEqual(["/?gateway"])
  expect(
    takeLoginCode({ pathname: "/", search: "?gateway", hash: "" }, (url) =>
      replaced.push(url),
    ),
  ).toBeUndefined()
  expect(
    takeLoginCode({ pathname: "/", search: "?gateway", hash: "#login=" }, (url) =>
      replaced.push(url),
    ),
  ).toBeUndefined()
  expect(replaced).toEqual(["/?gateway", "/?gateway"])
})

describe("connectBrowserSession", () => {
  it("refuses an origin that is not signed in, before anything is opened", async () => {
    const connect = vi.fn()
    await expect(
      connectBrowserSession({
        auth: { restore: () => Promise.resolve(false) },
        stage: "dev",
        clientId: "nessa-browser",
        pageUrl: "http://127.0.0.1:1420/desktop.html?gateway",
        connect,
      }),
    ).rejects.toMatchObject({ code: "unauthorized" })
    expect(connect).not.toHaveBeenCalled()
  })

  it("connects over this origin's browser session, as the surface it names", async () => {
    const connect = vi.fn().mockResolvedValue({
      productSession: { version: 1 },
      calls: {
        connection: { getGatewayHealth: vi.fn().mockResolvedValue({ ok: true }) },
      },
      close: vi.fn(),
    })
    await connectBrowserSession({
      auth: { restore: () => Promise.resolve(true) },
      stage: "dev",
      clientId: "nessa-browser",
      surfaceKind: "desktop",
      pageUrl: "http://127.0.0.1:1420/desktop.html?gateway",
      connect,
    })
    expect(connect).toHaveBeenCalledWith(
      expect.objectContaining({
        url: "ws://127.0.0.1:1420/browser/session",
        auth: { browserCookie: true },
        surface: expect.objectContaining({ kind: "desktop" }),
        client: expect.objectContaining({ id: "nessa-browser" }),
      }),
    )
  })
})
