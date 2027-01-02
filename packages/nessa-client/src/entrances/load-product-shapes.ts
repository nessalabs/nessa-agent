import { wait } from "../application/wait.js"
import type { Clock } from "../ports/clock.js"
import { RetryableConnectError } from "../ports/retryable-connect-error.js"
import type { checkedAnswer } from "../protocol/answer-rules.js"

const LONGEST_LOAD_MS = 10_000
const said = "What answers look like could not be loaded"

export type ReadAnswer = typeof checkedAnswer

async function load(): Promise<ReadAnswer> {
  try {
    return (await import("./answers.js")).checkedAnswer
  } catch (cause) {
    throw new RetryableConnectError(said, undefined, { cause })
  }
}

export async function loadProductShapes(
  clock: Clock,
  ended?: AbortSignal,
): Promise<ReadAnswer> {
  const settled = new AbortController()
  const end = () => settled.abort(ended?.reason)
  if (ended?.aborted) end()
  ended?.addEventListener("abort", end, { once: true })
  const late = wait(clock, LONGEST_LOAD_MS, settled.signal).then((): never => {
    throw new RetryableConnectError(`${said} in time`)
  })
  try {
    return await Promise.race([load(), late])
  } finally {
    ended?.removeEventListener("abort", end)
    settled.abort()
  }
}
