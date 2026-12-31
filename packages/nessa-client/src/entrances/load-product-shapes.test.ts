import { afterEach, beforeEach, expect, it, vi } from "vitest"

const shapesFile = "../generated/product-shapes.js"

beforeEach(() => {
  vi.resetModules()
})
afterEach(() => {
  vi.doUnmock(shapesFile)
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
  await loadProductShapes()
  expect(() => fittingAnswer("projects.list", {})).toThrow("Invalid projects.list answer")
  expect(productListsCode("projects.list", "busy")).toBe(true)
  expect(productListsCode("artifacts.read", "no_such_code")).toBe(false)
})

it("asks the connection to try again when loading fails", async () => {
  vi.doMock(shapesFile, () => {
    throw new Error("offline")
  })
  const { loadProductShapes, RetryableConnectError } = await fresh()
  await expect(loadProductShapes()).rejects.toBeInstanceOf(RetryableConnectError)
})
