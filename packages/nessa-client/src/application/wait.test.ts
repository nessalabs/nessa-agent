import { expect, it } from "vitest"
import { ManualClock } from "../ports/testing/manual-clock.js"
import { wait } from "./wait.js"

it("ends when its time has passed and leaves no listener behind", async () => {
  const clock = new ManualClock()
  const stop = new AbortController()
  const waiting = wait(clock, 50, stop.signal)
  await clock.advance(50)
  await waiting
  stop.abort()
  expect(clock.waiting).toBe(0)
})

it("ends with the caller's reason and leaves no timer behind", async () => {
  const clock = new ManualClock()
  const stop = new AbortController()
  const reason = new Error("stopped")
  const waiting = wait(clock, 50, stop.signal)
  expect(clock.waiting).toBe(1)
  stop.abort(reason)
  await expect(waiting).rejects.toBe(reason)
  expect(clock.waiting).toBe(0)
  await expect(wait(clock, 50, stop.signal)).rejects.toBe(reason)
  expect(clock.waiting).toBe(0)
})
