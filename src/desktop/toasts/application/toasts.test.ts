import { expect, it } from "vitest"
import { SHOWN_MS } from "../model/toasts"
import { createToasts } from "./toasts"

function fakeTimers() {
  let now = 0
  let timers: { at: number; run: () => void }[] = []
  return {
    now: () => now,
    after: (ms: number, run: () => void) => {
      const timer = { at: now + ms, run }
      timers.push(timer)
      return () => {
        timers = timers.filter((each) => each !== timer)
      }
    },
    advance(ms: number) {
      now += ms
      for (;;) {
        const due = timers
          .filter((timer) => timer.at <= now)
          .sort((a, b) => a.at - b.at)[0]
        if (!due) return
        timers = timers.filter((timer) => timer !== due)
        due.run()
      }
    },
    pending: () => timers.length,
  }
}

it("[TOAST-002|test|one-timer] closes a toast after its time and keeps one timer for the soonest", () => {
  const clock = fakeTimers()
  const toasts = createToasts(clock)
  toasts.raise({ key: "a", title: "A" })
  clock.advance(1_000)
  toasts.raise({ key: "b", title: "B" })
  expect(clock.pending()).toBe(1)
  clock.advance(SHOWN_MS - 1_000)
  expect(toasts.state().toasts.map((toast) => toast.key)).toEqual(["b"])
  clock.advance(1_000)
  expect(toasts.state().toasts).toEqual([])
  expect(clock.pending()).toBe(0)
})

it("waits while held and finishes the time left once released", () => {
  const clock = fakeTimers()
  const toasts = createToasts(clock)
  toasts.raise({ key: "a", title: "A" })
  clock.advance(2_000)
  toasts.hold("pointer")
  expect(clock.pending()).toBe(0)
  clock.advance(60_000)
  toasts.release("pointer")
  clock.advance(SHOWN_MS - 2_001)
  expect(toasts.state().toasts).toHaveLength(1)
  clock.advance(1)
  expect(toasts.state().toasts).toHaveLength(0)
})

it("a repeat restarts the time and the old timer does not close it", () => {
  const clock = fakeTimers()
  const toasts = createToasts(clock)
  toasts.raise({ key: "a", title: "A" })
  clock.advance(SHOWN_MS - 100)
  toasts.raise({ key: "a", title: "A" })
  clock.advance(200)
  expect(toasts.state().toasts).toMatchObject([{ key: "a", repeats: 1 }])
  clock.advance(SHOWN_MS)
  expect(toasts.state().toasts).toEqual([])
})

it("tells listeners only when the toasts change", () => {
  const clock = fakeTimers()
  const toasts = createToasts(clock)
  const seen: number[] = []
  const stop = toasts.subscribe((state) => seen.push(state.toasts.length))
  toasts.raise({ key: "a", title: "A" })
  toasts.close("nope")
  toasts.close(toasts.state().toasts[0].id)
  stop()
  toasts.raise({ key: "b", title: "B" })
  expect(seen).toEqual([1, 0])
})

it("[TOAST-002|test|stays-until-closed] keeps a toast that has to be seen until it is closed, and says so once", () => {
  const clock = fakeTimers()
  const toasts = createToasts(clock)
  let seen = 0
  toasts.raise({ key: "a", title: "A", seen: () => (seen += 1) })
  toasts.raise({ key: "b", title: "B" })
  toasts.hold("pointer")
  toasts.release("pointer")
  clock.advance(SHOWN_MS * 100)
  const { toasts: left } = toasts.state()
  expect(left.map(({ key }) => key)).toEqual(["a"])
  expect(seen).toBe(0)
  toasts.close(left[0].id)
  toasts.close(left[0].id)
  expect(toasts.state().toasts).toEqual([])
  expect(seen).toBe(1)
})
