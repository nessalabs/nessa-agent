export interface DropFeel {
  readonly pull: number
  readonly full: number
  readonly open: number
  readonly middle: number
}

export interface DropShape {
  readonly depth: number
  readonly half: number
  readonly skin: string
  readonly arrow: {
    readonly x: number
    readonly width: number
    readonly height: number
    readonly line: string
    readonly shown: number
  }
}

export const dropLean = 0.16

const within = (value: number, least: number, most: number) =>
  Math.min(most, Math.max(least, value))

export function dropShape({ pull, full, open, middle }: DropFeel): DropShape {
  const lean = within(open / dropLean, 0, 1)
  const sunk = 1 - within((open - dropLean - 0.12) / 0.45, 0, 1)
  const depth = Math.max(0, (60 * Math.min(pull, 1) + 5 * full + 12 * lean) * sunk)
  const half = 70 + 8 * full + 10 * lean
  const size = within((depth - 16) / 26, 0, 1)
  const x = depth / 2
  const width = 2.6 * size
  const height = 5.2 * size
  return {
    depth,
    half,
    skin:
      `M-2 ${middle - half}` +
      `C0 ${middle - half * 0.42} ${depth} ${middle - half * 0.5} ${depth} ${middle}` +
      `S0 ${middle + half * 0.42} -2 ${middle + half}Z`,
    arrow: {
      x,
      width,
      height,
      line:
        `M${x + width} ${middle - height}` +
        `L${x - width} ${middle}L${x + width} ${middle + height}`,
      shown: size * (1 - within((open - dropLean) / 0.12, 0, 1)),
    },
  }
}
