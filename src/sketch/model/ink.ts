import { boxOf, type Spot, type Stroke } from "./stroke"

const LOOSE = 4
const ROUND = 6
const BEND = 0.22
const MOST_OUTSIDE = 12
const HEAD = 16
const HEAD_ANGLE = 0.5
const CURL = 8

const CIRCLE = [
  [0.68, 0.14],
  [0.3, -0.03, -0.02, 0.2, 0, 0.54],
  [0.02, 0.98, 0.94, 1.08, 1, 0.58],
  [1.05, 0.2, 0.7, -0.05, 0.27, 0.09],
] as const

export const GRID = { height: 900, across: 1600 }

export function inkOf(
  { kind, path = [] }: Pick<Stroke, "kind" | "path">,
  { from, to }: Pick<Stroke, "from" | "to">,
): readonly string[] {
  const { x, y, right, bottom } = boxOf([from, to])
  switch (kind) {
    case "line":
      return [`M ${path.map((spot) => `${spot.x} ${spot.y}`).join(" L ")}`]
    case "circle": {
      const [left, top] = [x - LOOSE, y - LOOSE]
      const [width, height] = [right - x + 2 * LOOSE, bottom - y + 2 * LOOSE]
      const loops = CIRCLE.map((points, at) => {
        const placed = points.map((part, each) =>
          each % 2 ? top + part * height : left + part * width,
        )
        return `${at ? "C" : "M"} ${placed.join(" ")}`
      })
      return [loops.join(" ")]
    }
    case "box": {
      const [l, t, r, b] = [x - LOOSE, y - LOOSE, right + LOOSE, bottom + LOOSE]
      const round = Math.min(ROUND, (r - l) / 2, (b - t) / 2)
      return [
        [
          `M ${l + 1} ${t + 1} L ${r - round} ${t - 1} Q ${r} ${t - 1} ${r} ${t + round}`,
          `L ${r + 1} ${b - round} Q ${r + 1} ${b} ${r - round} ${b}`,
          `L ${l + round} ${b + 1} Q ${l} ${b + 1} ${l} ${b - round} L ${l + 1} ${t - 2}`,
        ].join(" "),
      ]
    }
    case "underline":
      return [
        `M ${x} ${bottom + 1} Q ${(x + right) / 2} ${bottom + 6} ${right} ${bottom + 2}`,
      ]
    case "bracket": {
      const [stem, tip, middle] = [right - 2, right + 6, (y + bottom) / 2]
      const curl = Math.min(CURL, (bottom - y) / 4)
      return [
        [
          `M ${stem - curl} ${y} Q ${stem} ${y} ${stem} ${y + curl}`,
          `L ${stem} ${middle - curl} Q ${stem} ${middle} ${tip} ${middle}`,
          `Q ${stem} ${middle} ${stem} ${middle + curl}`,
          `L ${stem} ${bottom - curl} Q ${stem} ${bottom} ${stem - curl} ${bottom}`,
        ].join(" "),
      ]
    }
    case "arrow": {
      const side = to.x < from.x ? -1 : 1
      const within = (at: number, low: number, high: number) =>
        Math.min(Math.max(at, low - MOST_OUTSIDE), high + MOST_OUTSIDE)
      const bend: Spot = {
        x: within((from.x + to.x) / 2 + BEND * side * (to.y - from.y), x, right),
        y: within((from.y + to.y) / 2 - BEND * side * (to.x - from.x), y, bottom),
      }
      return [
        `M ${from.x} ${from.y} Q ${bend.x} ${bend.y} ${to.x} ${to.y}`,
        headOf(bend, to, HEAD),
      ]
    }
  }
}

export function headOf(from: Spot, to: Spot, length: number): string {
  const angle = Math.atan2(to.y - from.y, to.x - from.x)
  const leg = (turn: number) =>
    `${to.x - length * Math.cos(angle + turn)} ${to.y - length * Math.sin(angle + turn)}`
  return `M ${leg(HEAD_ANGLE)} L ${to.x} ${to.y} L ${leg(-HEAD_ANGLE)}`
}
