import { expect, it } from "vitest"
import {
  hourNow,
  LAST_HOUR_MS,
  smoothSlopes,
  weatherLine,
  type Sky,
  type Weather,
} from "./weather"
import { clockThere, dayThere, inWords, momentOf } from "./place-time"

const at = (hour: number) => `2026-12-30T${hour}:00:00-08:00`
const weather = (skies: Sky[], degrees = skies.map(() => 8)): Weather => ({
  place: "Vancouver",
  unit: "C",
  hours: skies.map((sky, index) => ({
    at: at(16 + index),
    temperature: degrees[index] ?? 0,
    sky,
  })),
})

it("stands on the hour that is now, and is over an hour after its last one (CHATVIEW-038)", () => {
  const day = weather(["cloudy", "drizzle", "rain"])
  const start = momentOf(at(16))
  const seen = [-60, 0, 59, 60, 119, 120, 179, 180, 600].map((minutes) =>
    hourNow(day, start + minutes * 60_000),
  )
  expect(seen).toEqual([0, 0, 0, 1, 1, 2, 2, undefined, undefined])
  expect(LAST_HOUR_MS).toBe(60 * 60_000)
})

it("draws how wet it gets, or how warm when it stays dry (CHATVIEW-038)", () => {
  const wet = weatherLine(
    weather(["clear", "drizzle", "rain", "heavy_rain"], [9, 8, 7, 6]),
  )
  expect(wet).toEqual([...wet].sort((a, b) => a - b))
  expect(wet[0]).toBe(0)
  const [low, high] = weatherLine(weather(["clear", "cloudy"], [-4, 6]))
  expect([low, high]).toEqual([0.1, 0.9])
  expect(weatherLine(weather(["clear", "clear"]))).toEqual([0.5, 0.5])
})

it("draws a steady change as a straight line and never past a turn (CHATVIEW-038)", () => {
  expect(smoothSlopes([0, 1, 2, 3])).toEqual([1, 1, 1, 1])
  expect(smoothSlopes([0, 2, 1, 1])).toEqual([2, 0, 0, 0])
})

it("tells the time on the clock of the place, wherever the person is (CHATVIEW-038)", () => {
  const shown = { hour: "numeric", minute: "2-digit" } as const
  expect(clockThere("2026-12-30T18:32:00-05:00", shown, "en-US")).toMatch(/^6:32\sPM$/)
  expect(clockThere("2026-12-31T00:05:00+09:00", shown, "en-GB")).toBe("0:05")
  const now = momentOf("2026-12-30T23:30:00-08:00")
  expect(dayThere("2026-12-30T17:00:00-08:00", now)).toBeUndefined()
  expect(dayThere("2026-12-31T16:00:00+09:00", now)).toBeUndefined()
  expect(dayThere("2026-12-31T00:00:00-08:00", now)).toMatch(/^Thu/)
  expect([1, 60_000, 60_001, 3_600_000, 5_400_000].map(inWords)).toEqual([
    "1 min",
    "1 min",
    "2 min",
    "1 h",
    "1 h 30 min",
  ])
})
