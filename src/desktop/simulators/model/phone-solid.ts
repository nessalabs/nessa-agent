import { round, spineAt, spineOut, thick } from "./fold-space"

export interface Solid {
  readonly points: Float32Array
  readonly count: number
}

interface Edge {
  readonly x: number
  readonly y: number
  readonly outX: number
  readonly outY: number
}

const cornerSteps = 14
const bandSteps = 8
const spineAround = 20
const spineEnds = 6
const hingeRound = 0.06
const innerHinge = 0.35
const hingeMiddle = hingeRound - spineOut
const hingeTurn = Math.acos(hingeMiddle / hingeRound) / (Math.PI / 2)
const bevel = thick * 0.2

function outline(high: number, hinge: number): readonly Edge[] {
  const corner = (from: number, to: number, x: number, y: number, radius: number) =>
    Array.from({ length: cornerSteps + 1 }, (_, step) => {
      const angle = ((from + ((to - from) * step) / cornerSteps) * Math.PI) / 2
      const [outX, outY] = [Math.cos(angle), Math.sin(angle)]
      return { x: x + radius * outX, y: y + radius * outY, outX, outY }
    })
  const end = high / 2
  const [middle, tip] = [hingeMiddle * hinge, hingeRound * hinge]
  return [
    ...corner(2 + hingeTurn, 3, middle, tip - end, tip),
    ...corner(-1, 0, 1 - round, round - end, round),
    ...corner(0, 1, 1 - round, end - round, round),
    ...corner(1, 2 - hingeTurn, middle, end - tip, tip),
  ]
}

const solidOf = (values: readonly number[]): Solid => ({
  points: Float32Array.from(values),
  count: values.length / 6,
})

const sheet = (rows: readonly (readonly (readonly number[])[])[]): Solid =>
  solidOf(
    rows.slice(1).flatMap((row, before) =>
      row.slice(1).flatMap((point, beside) => {
        const [a, b] = [rows[before]?.[beside] ?? [], rows[before]?.[beside + 1] ?? []]
        const c = row[beside] ?? []
        return [...a, ...b, ...c, ...b, ...point, ...c]
      }),
    ),
  )

export function band(high: number): Solid {
  const round = Array.from({ length: bandSteps + 1 }, (_, step) => {
    const angle = (step / bandSteps) * Math.PI
    const isFront = step < bandSteps / 2
    return {
      inset: bevel * (1 - Math.sin(angle)),
      z: (isFront ? -bevel : bevel - thick) + bevel * Math.cos(angle),
      out: Math.sin(angle),
      front: Math.cos(angle),
    }
  })
  const middle = bandSteps / 2
  const flat = round[middle]
  const profile = flat
    ? [
        ...round.slice(0, middle),
        { ...flat, z: -bevel },
        { ...flat, z: bevel - thick },
        ...round.slice(middle + 1),
      ]
    : round
  return sheet(
    profile.map(({ inset, z, out, front }) =>
      outline(high, innerHinge + ((1 - innerHinge) * z) / -thick).map(
        ({ x, y, outX, outY }) => [
          x - Math.max(outX, 0) * inset,
          y - outY * inset,
          z,
          outX * out,
          outY * out,
          front,
        ],
      ),
    ),
  )
}

export function face(high: number, side: "inner" | "outer"): Solid {
  const edges = outline(high, side === "inner" ? innerHinge : 1).map(
    ({ x, y, outX, outY }) => [
      x - Math.max(outX, 0) * bevel,
      y - outY * bevel,
      0,
      0,
      0,
      1,
    ],
  )
  const middle = [0.5, 0, 0, 0, 0, 1]
  const last = edges.length - 1
  return solidOf(
    edges.flatMap((edge, at) => [
      ...middle,
      ...edge,
      ...(edges[at === last ? 0 : at + 1] ?? edge),
    ]),
  )
}

export function spine(high: number, raise: number): Solid {
  const ends = Array.from({ length: spineEnds + 1 }, (_, step) => {
    const angle = (hingeTurn * (1 - step / spineEnds) * Math.PI) / 2
    return {
      wide: (hingeRound * Math.cos(angle) - hingeMiddle) / spineOut,
      tip: Math.sin(angle),
    }
  })
  const rowAt = (end: 1 | -1) => (each: (typeof ends)[number]) => ({
    wide: each.wide,
    tip: each.tip * end,
    y: end * (high / 2 - hingeRound * (1 - each.tip)),
  })
  const down = [...ends.map(rowAt(-1)), ...[...ends].reverse().map(rowAt(1))]
  return sheet(
    down.map(({ wide, tip, y }) =>
      Array.from({ length: spineAround + 1 }, (_, step) => {
        const { x, z, outX, outZ } = spineAt(raise, step / spineAround, wide)
        const flat = Math.cos(Math.asin(tip))
        return [x, y, z, outX * flat, tip, outZ * flat]
      }),
    ),
  )
}
