import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ManualClock } from "../ports/testing/manual-clock.js"

const shapesFile = "../generated/product-shapes.js"

beforeEach(() => {
  vi.resetModules()
})
afterEach(() => {
  vi.doUnmock(shapesFile)
  vi.unstubAllGlobals()
})

const fresh = async () => ({
  ...(await import("./load-product-shapes.js")),
  ...(await import("../protocol/product-shape.js")),
  ...(await import("../ports/retryable-connect-error.js")),
})

it("reads no answer before what answers look like is loaded", async () => {
  const { loadProductShapes, fittingAnswer, productListsCode } = await fresh()
  expect(() => fittingAnswer("projects.list", {})).toThrow("before the client loaded")
  expect(() => productListsCode("projects.list", "busy")).toThrow(
    "before the client loaded",
  )
  const readAnswer = await loadProductShapes(
    new ManualClock(),
    new AbortController().signal,
  )
  expect(() => readAnswer("projects.list", {}, {})).toThrow(
    "Invalid projects.list answer",
  )
  expect(() => fittingAnswer("projects.list", {})).toThrow("Invalid projects.list answer")
  expect(productListsCode("projects.list", "busy")).toBe(true)
  expect(productListsCode("artifacts.read", "no_such_code")).toBe(false)
})

it("asks the connection to try again when loading fails", async () => {
  vi.doMock(shapesFile, () => {
    throw new Error("offline")
  })
  const { loadProductShapes, RetryableConnectError } = await fresh()
  await expect(
    loadProductShapes(new ManualClock(), new AbortController().signal),
  ).rejects.toBeInstanceOf(RetryableConnectError)
})

it("gives up on a load that takes too long, or whose connection ended", async () => {
  vi.doMock(shapesFile, () => new Promise(() => {}))
  const { loadProductShapes, RetryableConnectError } = await fresh()
  const clock = new ManualClock()
  const slow = loadProductShapes(clock, new AbortController().signal)
  await clock.advance(10_000)
  await expect(slow).rejects.toBeInstanceOf(RetryableConnectError)

  const opening = new AbortController()
  const cut = loadProductShapes(clock, opening.signal)
  const closed = new Error("the wire closed")
  opening.abort(closed)
  await expect(cut).rejects.toBe(closed)
  expect(clock.waiting).toBe(0)
})

it("opens no socket for an attempt that cannot load what answers look like", async () => {
  vi.doMock(shapesFile, () => {
    throw new Error("the page is being left")
  })
  const opened = vi.fn()
  vi.stubGlobal("WebSocket", opened)
  const { establishManagedSession } = await import("./session.js")
  const { NessaClientConfig } = await import("../application/client-config.js")
  const { RetryableConnectError } = await import("../ports/retryable-connect-error.js")
  await expect(
    establishManagedSession({
      client: { id: "test", version: "1", platform: "node" },
      url: "ws://127.0.0.1:1",
      auth: { credential: "credential" },
      config: new NessaClientConfig({ retry: { maxAttempts: 1 } }),
    } as unknown as Parameters<typeof establishManagedSession>[0]),
  ).rejects.toBeInstanceOf(RetryableConnectError)
  expect(opened).not.toHaveBeenCalled()
})
