import { expect, it } from "vitest"
import { clockOnClient, isOpen, leftOf, timeLeftText, type ViewClock } from "./view-timer"

const clock = (more: Partial<ViewClock>): ViewClock => ({
  state: "running",
  revision: 1,
  lengthMs: 1_200_000,
  ...more,
})

it("counts down on this device's clock, however wrong that is (CHATVIEW-015)", () => {
  const running = clockOnClient(clock({ endsAtMs: 60_000 }), (at) => at + 850_000)
  expect(leftOf(running, 900_000)).toBe(10_000)
  expect(leftOf(running, 909_000)).toBe(1_000)
  expect(leftOf(running, 999_000)).toBe(0)
  expect(leftOf(clock({ state: "paused", leftMs: 7_000 }), 999_000)).toBe(7_000)
  const cancelled = clock({ state: "cancelled", leftMs: 1, openUntilMs: 58_000 })
  const here = clockOnClient(cancelled, (at) => at + 850_000)
  expect([isOpen(here, 908_000), isOpen(here, 908_001)]).toEqual([true, false])
  expect(isOpen(clock({ state: "finished" }), 0)).toBe(false)
})

it("shows the time that is left the way a clock does (CHATVIEW-015)", () => {
  expect(
    [0, 1, 1_000, 59_001, 60_000, 1_182_000, 3_600_000, 4_925_000].map(timeLeftText),
  ).toEqual(["0:00", "0:01", "0:01", "1:00", "1:00", "19:42", "1:00:00", "1:22:05"])
})
