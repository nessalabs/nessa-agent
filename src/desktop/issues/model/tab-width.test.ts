import { describe, expect, it } from "vitest"
import { fitWidth, heldAfterClose, shownWidth, tabWidth } from "./tab-width"

const end = (count: number, each: number) => count * each + (count - 1) * tabWidth.gap

describe("project tab widths", () => {
  it("shares the room equally between the widest and the narrowest", () => {
    for (let count = 1; count <= 40; count += 1)
      for (const room of [0, 120, 600, 1200, 3000]) {
        const each = fitWidth(room, count)
        expect(each).toBeGreaterThanOrEqual(tabWidth.narrowest)
        expect(each).toBeLessThanOrEqual(tabWidth.widest)
        if (each > tabWidth.narrowest && each < tabWidth.widest)
          expect(end(count, each)).toBeLessThanOrEqual(room)
      }
  })

  it("keeps the next tab's close button under the pointer for every run of closes", () => {
    for (let count = 4; count <= 30; count += 1)
      for (const room of [500, 900, 1600])
        for (const last of [true, false]) {
          let held: number | null = null
          let drawn = shownWidth(fitWidth(room, count), held)
          for (let now = count; now >= 3; now -= 1) {
            held = heldAfterClose({ drawn, count: now, last })
            const next = shownWidth(fitWidth(room, now - 1), held)
            if (now - 1 <= 2) expect(next).toBe(fitWidth(room, now - 1))
            else if (last) {
              expect(end(now - 1, next)).toBeLessThanOrEqual(end(now, drawn))
              if (next < fitWidth(room, now - 1))
                expect(end(now, drawn) - end(now - 1, next)).toBeLessThan(now)
            } else expect(next).toBe(Math.min(drawn, fitWidth(room, now - 1)))
            drawn = next
          }
        }
  })

  it("still shrinks held tabs when more open", () => {
    expect(shownWidth(fitWidth(600, 12), 180)).toBe(fitWidth(600, 12))
    expect(shownWidth(fitWidth(1600, 3), 140)).toBe(140)
  })
})
