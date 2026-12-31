import { expect, it } from "vitest"
import { flightSaid, type Flight } from "./flight"
import { momentOf } from "./place-time"

const flight: Flight = {
  who: "Maya",
  number: "AC 121",
  from: { code: "YVR", city: "Vancouver" },
  to: { code: "YYZ", city: "Toronto" },
  departs: "2026-12-30T11:00:00-08:00",
  lands: "2026-12-30T18:00:00-05:00",
  gate: "B22",
  status: "on_time",
}
const leaves = momentOf(flight.departs)
const lands = momentOf(flight.lands)

it("says it landed only when it was told so, at any time (CHATVIEW-039)", () => {
  const moments = [
    leaves - 1,
    leaves,
    (leaves + lands) / 2,
    lands - 1,
    lands,
    lands + 1e9,
  ]
  for (const status of ["on_time", "delayed", "landed", "cancelled"] as const)
    for (const who of [undefined, "Maya"])
      for (const isOpen of [true, false])
        for (const now of moments) {
          const { who: _, ...alone } = flight
          const said = flightSaid(
            { ...alone, ...(who ? { who } : {}), status },
            isOpen,
            now,
          )
          expect(/ landed$/.test(said.words)).toBe(status === "landed")
          expect(/cancelled/.test(said.words)).toBe(status === "cancelled")
          const isOver =
            !isOpen || status === "landed" || status === "cancelled" || now >= lands
          expect(said.look).toBe(isOver ? "over" : "underway")
          if (said.look === "underway") {
            expect(said.along).toBeGreaterThanOrEqual(0)
            expect(said.along).toBeLessThan(1)
          }
        }
})

it("counts to when it leaves, then to when it lands (CHATVIEW-039)", () => {
  const minute = 60_000
  const words = (now: number) => flightSaid(flight, true, now).words
  expect(lands - leaves).toBe(4 * 60 * minute)
  expect(words(leaves - 130 * minute)).toBe("Leaves in 2 h 10 min")
  expect(words(leaves)).toBe("Lands in 4 h")
  expect(words(lands - minute)).toBe("Lands in 1 min")
  expect(words(lands)).toBe("Maya was due to land")
  expect(flightSaid(flight, true, leaves + 60 * minute)).toMatchObject({ along: 0.25 })
})
