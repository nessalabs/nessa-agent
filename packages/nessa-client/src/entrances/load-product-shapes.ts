import { wait } from "../application/wait.js"
import type { Clock } from "../ports/clock.js"
import { RetryableConnectError } from "../ports/retryable-connect-error.js"
import { holdProductShapes } from "../protocol/product-shape.js"

const LONGEST_LOAD_MS = 10_000
const said = "What answers look like could not be loaded"

async function load(): Promise<void> {
  try {
    holdProductShapes(await import("../generated/product-shapes.js"))
  } catch (cause) {
    throw new RetryableConnectError(said, undefined, { cause })
  }
}

export function loadProductShapes(clock: Clock, opening: AbortSignal): Promise<void> {
  const late = wait(clock, LONGEST_LOAD_MS, opening).then(() => {
    throw new RetryableConnectError(`${said} in time`)
  })
  return Promise.race([load(), late])
}
