export type Matrix = readonly number[]

const sixteen = Array.from({ length: 16 }, (_, at) => at)

export function times(left: Matrix, right: Matrix): Matrix {
  return sixteen.map((at) => {
    const row = at % 4
    const column = at - row
    let sum = 0
    for (let each = 0; each < 4; each += 1)
      sum += (left[each * 4 + row] ?? 0) * (right[column + each] ?? 0)
    return sum
  })
}

export const inOrder = (...all: readonly Matrix[]): Matrix => all.reduce(times)

export const moved = (x: number, y: number, z = 0): Matrix => [
  1,
  0,
  0,
  0,
  0,
  1,
  0,
  0,
  0,
  0,
  1,
  0,
  x,
  y,
  z,
  1,
]

export const sized = (x: number, y = x, z = 1): Matrix => [
  x,
  0,
  0,
  0,
  0,
  y,
  0,
  0,
  0,
  0,
  z,
  0,
  0,
  0,
  0,
  1,
]

const radians = (degrees: number) => (degrees * Math.PI) / 180

export function swung(degrees: number): Matrix {
  const [c, s] = [Math.cos(radians(degrees)), Math.sin(radians(degrees))]
  return [c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1]
}

export function rolled(degrees: number): Matrix {
  const [c, s] = [Math.cos(radians(degrees)), Math.sin(radians(degrees))]
  return [c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
}

export const seenFrom = (away: number): Matrix => [
  1,
  0,
  0,
  0,
  0,
  1,
  0,
  0,
  0,
  0,
  1,
  -1 / away,
  0,
  0,
  0,
  1,
]

export interface Spot {
  readonly x: number
  readonly y: number
}

export function spotOf(matrix: Matrix, x: number, y: number, z = 0): Spot {
  const [a, b, w] = [0, 1, 3].map(
    (row) =>
      (matrix[row] ?? 0) * x +
      (matrix[row + 4] ?? 0) * y +
      (matrix[row + 8] ?? 0) * z +
      (matrix[row + 12] ?? 0),
  ) as [number, number, number]
  return { x: a / w, y: b / w }
}

export function spotUnder(matrix: Matrix, { x, y }: Spot): Spot | undefined {
  const of = (row: number, column: number) => matrix[column * 4 + row] ?? 0
  const [a, b, c] = [0, 1, 3].map((each) => of(0, each) - x * of(3, each)) as [
    number,
    number,
    number,
  ]
  const [d, e, f] = [0, 1, 3].map((each) => of(1, each) - y * of(3, each)) as [
    number,
    number,
    number,
  ]
  const area = a * e - b * d
  if (Math.abs(area) < 1e-9) return undefined
  const found = { x: (b * f - c * e) / area, y: (c * d - a * f) / area }
  const away = of(3, 0) * found.x + of(3, 1) * found.y + of(3, 3)
  return away > 0 ? found : undefined
}
