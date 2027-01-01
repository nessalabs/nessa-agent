import { expect, it } from "vitest"

import { inkOf } from "./ink"
import type { Spot as Point, Stroke } from "./stroke"

const HOST_KEEPS = 6
const HEAD_KEEPS = 14

function curve(from: Point, through: readonly Point[]): Point[] {
  const at = (points: readonly Point[], t: number): Point => {
    const [first = from, ...rest] = points
    if (rest.length === 0) return first
    return at(
      rest.map((to, index) => {
        const { x, y } = points[index] ?? first
        return { x: x + (to.x - x) * t, y: y + (to.y - y) * t }
      }),
      t,
    )
  }
  return Array.from({ length: 21 }, (_, step) => at([from, ...through], step / 20))
}

function strokes(paths: readonly string[]): Point[][] {
  const all: Point[][] = []
  for (const [, letter, numbers = ""] of paths
    .join(" ")
    .matchAll(/([MLQC])([^MLQC]*)/g)) {
    const flat = numbers.trim().split(/\s+/).map(Number)
    const points = flat
      .filter((_, at) => at % 2 === 0)
      .map((x, at) => ({ x, y: flat[2 * at + 1] ?? NaN }))
    const last = all.at(-1)
    if (letter === "M") all.push(points)
    else last?.push(...curve(last.at(-1) ?? { x: 0, y: 0 }, points))
  }
  return all
}

const kinds: Stroke["kind"][] = ["circle", "box", "underline", "arrow", "bracket"]
const ends = [0, 3, 40, 400].flatMap((x) => [0, 3, 40, 400].map((y) => ({ x, y })))

it("[ONSCREEN-017|test|ink-in-its-place] a mark is drawn in the room the host keeps for it, whichever corner comes first", () => {
  for (const kind of kinds)
    for (const end of ends)
      for (const [from, to] of [
        [{ x: 0, y: 0 }, end],
        [end, { x: 0, y: 0 }],
        [
          { x: end.x, y: 0 },
          { x: 0, y: end.y },
        ],
      ] as const) {
        if (from.x === to.x && from.y === to.y) continue
        strokes(inkOf({ kind }, { from, to })).forEach((stroke, index) => {
          const room = kind === "arrow" && index > 0 ? HEAD_KEEPS : HOST_KEEPS
          const curl = kind === "bracket" ? 10 : 0
          for (const { x, y } of stroke) {
            const where = `${kind} ${JSON.stringify([from, to])}`
            expect(x, where).toBeGreaterThanOrEqual(-room - curl)
            expect(x, where).toBeLessThanOrEqual(end.x + room)
            expect(y, where).toBeGreaterThanOrEqual(-room)
            expect(y, where).toBeLessThanOrEqual(end.y + room)
          }
        })
      }
})

it("[ONSCREEN-017|test|line-under] an underline runs along the bottom, and a bracket along the right", () => {
  const corners = { from: { x: 0, y: 0 }, to: { x: 100, y: 60 } }
  const [under] = strokes(inkOf({ kind: "underline" }, corners))
  expect(Math.min(...(under ?? []).map(({ y }) => y))).toBeGreaterThanOrEqual(60)
  const [bracket] = strokes(inkOf({ kind: "bracket" }, corners))
  expect(Math.min(...(bracket ?? []).map(({ x }) => x))).toBeGreaterThanOrEqual(90)
})

it("[ONSCREEN-017|test|arrow-points] an arrow ends in its head at the spot it points to", () => {
  const [line, head] = strokes(
    inkOf({ kind: "arrow" }, { from: { x: 0, y: 90 }, to: { x: 80, y: 0 } }),
  )
  expect(line?.at(-1)).toEqual({ x: 80, y: 0 })
  expect(head).toContainEqual({ x: 80, y: 0 })
})

it("[ONSCREEN-038|test|ink-the-host-knows] what is drawn is what the host holds against the panel", async () => {
  const corners = [
    [
      { x: 100, y: 100 },
      { x: 700, y: 700 },
    ],
    [
      { x: 800, y: 300 },
      { x: 250, y: 420 },
    ],
    [
      { x: 300, y: 850 },
      { x: 340, y: 200 },
    ],
  ] as const
  const cases = kinds.flatMap((kind) =>
    corners.map(([from, to]) => {
      const points = strokes(inkOf({ kind }, { from, to })).flat()
      return JSON.stringify({
        kind,
        from,
        to,
        points: points.map(({ x, y }) => [Math.round(x), Math.round(y)]),
      })
    }),
  )
  await expect(`${cases.join("\n")}\n`).toMatchFileSnapshot(
    "../../../src-tauri/tests/card/ink.jsonl",
  )
})
