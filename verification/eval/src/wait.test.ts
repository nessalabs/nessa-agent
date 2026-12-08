import assert from "node:assert/strict"
import { test } from "node:test"
import { realTimer } from "./time.ts"
import { waitFor } from "./wait.ts"

test("waiting stops at the abort and says what it last read", async () => {
  const abort = new AbortController()
  let reads = 0
  const waited = waitFor(
    () => {
      reads += 1
      if (reads === 3) abort.abort()
      return reads
    },
    () => false,
    abort.signal,
    "never",
    realTimer(),
  )
  await assert.rejects(waited, /stopped waiting for never; last read 2/)
  assert.equal(
    await waitFor(
      () => 5,
      (value) => value === 5,
      new AbortController().signal,
      "five",
    ),
    5,
  )
})

test("a read that never answers stops at the abort", async () => {
  const abort = new AbortController()
  const waited = waitFor(
    () => new Promise<number>(() => {}),
    () => true,
    abort.signal,
    "hung",
  )
  abort.abort()
  await assert.rejects(waited, /stopped waiting for hung; last read nothing/)
})

test("a long last read is shortened in the message", async () => {
  const abort = new AbortController()
  let reads = 0
  await assert.rejects(
    waitFor(
      () => {
        reads += 1
        if (reads === 2) abort.abort()
        return "x".repeat(5_000)
      },
      () => false,
      abort.signal,
      "long",
    ),
    (error: Error) => error.message.includes("x…") && error.message.length < 500,
  )
})
