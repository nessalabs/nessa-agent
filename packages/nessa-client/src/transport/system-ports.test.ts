import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { Clock } from "../ports/clock.js"
import type { Ids } from "../ports/ids.js"
import { countedIds } from "../ports/testing/counted-ids.js"
import { ManualClock } from "../ports/testing/manual-clock.js"
import { systemClock } from "./system-clock.js"
import { systemIds } from "./system-ids.js"

beforeEach(() => {
  vi.useFakeTimers()
})
afterEach(() => {
  vi.useRealTimers()
})

const clocks: [string, () => { clock: Clock; advance(ms: number): Promise<unknown> }][] =
  [
    [
      "the manual clock",
      () => {
        const clock = new ManualClock()
        return { clock, advance: (ms) => clock.advance(ms) }
      },
    ],
    [
      "the system clock",
      () => ({ clock: systemClock, advance: (ms) => vi.advanceTimersByTimeAsync(ms) }),
    ],
  ]

describe.each(clocks)("%s", (_name, make) => {
  it("tells each timer once, in order, and not before its time", async () => {
    const { clock, advance } = make()
    const told: string[] = []
    clock.after(20, () => told.push("later"))
    clock.after(10, () => {
      told.push("sooner")
      clock.after(5, () => told.push("nested"))
    })
    await advance(9)
    expect(told).toEqual([])
    await advance(1)
    expect(told).toEqual(["sooner"])
    await advance(100)
    expect(told).toEqual(["sooner", "nested", "later"])
  })

  it("never tells a stopped timer, and takes a second stop", async () => {
    const { clock, advance } = make()
    const told = vi.fn()
    const stop = clock.after(10, told)
    stop()
    stop()
    await advance(20)
    expect(told).not.toHaveBeenCalled()
    const after = clock.after(10, told)
    await advance(10)
    after()
    expect(told).toHaveBeenCalledOnce()
  })
})

const ids: [string, () => Ids][] = [
  ["the counted ids", countedIds],
  ["the system ids", () => systemIds],
]

it.each(ids)("%s never give the same id twice", (_name, make) => {
  const source = make()
  const made = Array.from({ length: 500 }, () => [source.requestId(), source.runId()])
  expect(new Set(made.flat()).size).toBe(1_000)
})
