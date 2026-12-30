import { describe, expect, it } from "vitest"

import { inkContrast } from "../../contrast"
import { LEAST_FOR_LETTERS, signOf } from "./sign"

const steps = Array.from({ length: 16 }, (_, at) =>
  (at * 17).toString(16).padStart(2, "0"),
)
const colors = steps.flatMap((red) =>
  steps.flatMap((green) => steps.map((blue) => `#${red}${green}${blue}`)),
)

describe("a line on a station sign", () => {
  it("[ONSCREEN-025|test|letters-can-be-read] its name shows on every color", () => {
    for (const color of colors)
      for (const letters of [undefined, "white", "black"] as const) {
        const { ink } = signOf(color, letters)
        expect(inkContrast(color, ink)).toBeGreaterThanOrEqual(LEAST_FOR_LETTERS)
      }
  })

  it("[ONSCREEN-025|test|a-ring] a line as dark as the sign has a ring", () => {
    for (const color of ["#000000", "#0039a6", "#333333"])
      expect(signOf(color).hasRing).toBe(true)
    for (const color of ["#ee352e", "#fccc0a", "#00933c", "#ffffff"])
      expect(signOf(color).hasRing).toBe(false)
  })

  it("[ONSCREEN-025|test|the-citys-own-letters] keeps the letters New York and London publish", () => {
    for (const [color, letters, ink] of [
      ["#ee352e", "white", "light"],
      ["#ff6319", "white", "light"],
      ["#6cbe45", "white", "light"],
      ["#fccc0a", "black", "dark"],
      ["#0039a6", "white", "light"],
      ["#ffd300", "black", "dark"],
      ["#ffd300", "white", "dark"],
      ["#ff6319", undefined, "light"],
      ["#ee352e", undefined, "light"],
      ["#fccc0a", undefined, "dark"],
      ["#000000", "black", "light"],
    ] as const)
      expect(signOf(color, letters).ink).toBe(ink)
  })
})
