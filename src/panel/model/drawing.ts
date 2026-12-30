export interface Spot {
  readonly x: number
  readonly y: number
}

export interface Mark {
  readonly kind: "circle" | "box" | "underline" | "arrow" | "bracket"
  readonly from: Spot
  readonly to: Spot
  readonly label?: string
}

export interface DrawnPart {
  readonly name: string
  readonly kind: "line" | "arrow" | "box" | "circle" | "shape" | "word"
  readonly color: "ink" | "gray" | "white" | "blue" | "green" | "yellow" | "red" | "brown"
  readonly points: readonly Spot[]
  readonly word?: string
  readonly filled?: boolean
}

export interface DrawingStep {
  readonly text?: string
  readonly hidden?: readonly string[]
  readonly moved?: readonly {
    readonly names: readonly string[]
    readonly x: number
    readonly y: number
  }[]
  readonly heights?: readonly { readonly name: string; readonly height: number }[]
}

export interface DrawnGuess {
  readonly way: "height" | "across"
  readonly answer: number
  readonly within: number
  readonly right: string
  readonly low: string
  readonly high: string
}

export interface Drawing {
  readonly parts: readonly DrawnPart[]
  readonly steps: readonly DrawingStep[]
  readonly guess?: DrawnGuess
}

export function toldAbout(at: number, guess: DrawnGuess): string {
  const { way, answer, within, right, low, high } = guess
  if (Math.abs(at - answer) <= within) return right
  const isLow = way === "height" ? at > answer : at < answer
  return isLow ? low : high
}
