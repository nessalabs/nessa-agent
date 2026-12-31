import { RetryableConnectError } from "../ports/retryable-connect-error.js"
import { holdProductShapes } from "../protocol/product-shape.js"

export async function loadProductShapes(): Promise<void> {
  try {
    holdProductShapes(await import("../generated/product-shapes.js"))
  } catch {
    throw new RetryableConnectError("What answers look like could not be loaded")
  }
}
