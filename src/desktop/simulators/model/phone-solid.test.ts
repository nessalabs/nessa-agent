import { expect, it } from "vitest"
import { leafOf, spineAt, thick } from "./fold-space"
import { band, face, spine, type Solid } from "./phone-solid"

const { high } = leafOf({ width: 1_398, height: 2_034 })

const pointsOf = ({ points, count }: Solid) =>
  Array.from({ length: count }, (_, at) => points.slice(at * 6, at * 6 + 6))

it("[SIMVIEW-014|test|own-shape] makes each half a solid as thick as the phone, with every side facing out", () => {
  for (const solid of [
    band(high),
    face(high, "inner"),
    face(high, "outer"),
    spine(high, 120),
    spine(high, 0),
  ]) {
    expect(solid.points).toHaveLength(solid.count * 6)
    expect(solid.count % 3).toBe(0)
    for (const [x = 9, y = 9, z = 9, ...out] of pointsOf(solid)) {
      expect(Number.isFinite(x + y + z)).toBe(true)
      expect(x).toBeLessThanOrEqual(1.0001)
      expect(Math.abs(y)).toBeLessThanOrEqual(high / 2 + 0.0001)
      expect(Math.hypot(...out)).toBeCloseTo(1, 4)
    }
  }
  const depths = pointsOf(band(high)).map(([, , z = 0]) => z)
  expect(Math.max(...depths)).toBeCloseTo(0, 5)
  expect(Math.min(...depths)).toBeCloseTo(-thick, 5)
})

it("[SIMVIEW-014|test|own-shape] closes the back between the two halves at every angle", () => {
  for (const raise of [0, 50, 120, 180]) {
    const turn = (raise * Math.PI) / 180
    const [first, last] = [spineAt(raise, 0), spineAt(raise, 1)]
    expect(first.x).toBeCloseTo(0, 6)
    expect(first.z).toBeCloseTo(-thick, 6)
    expect(last.x).toBeCloseTo(-thick * Math.sin(turn), 6)
    expect(last.z).toBeCloseTo(-thick * Math.cos(turn), 6)
  }
})
