import { describe, expect, it } from "vitest"
import { LONGEST_PART, noSound, takeSound, withSound } from "./sound"

describe("the sound waiting to be heard", () => {
  it("leaves in order, no longer than one part at a time, with nothing lost", () => {
    const first = new Int16Array(LONGEST_PART - 1).fill(1)
    const waiting = withSound(withSound(noSound, first), Int16Array.of(2, 3, 4))
    const taken = takeSound(waiting)
    expect(taken.part).toHaveLength(LONGEST_PART)
    expect(taken.part.at(-1)).toBe(2)
    const last = takeSound(taken.rest)
    expect([...last.part]).toEqual([3, 4])
    expect(last.rest).toEqual(noSound)
  })
})
