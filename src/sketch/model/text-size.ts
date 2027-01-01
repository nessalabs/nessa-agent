const LEAST_POINTS = 13
const MOST_POINTS = 28

export const TEXT_SIZES = [
  { size: LEAST_POINTS, name: "Small" },
  { size: 14, name: "Standard" },
  { size: 16, name: "Large" },
  { size: 19, name: "Larger" },
  { size: 23, name: "Very large" },
  { size: MOST_POINTS, name: "Largest" },
] as const

export type TextSize = (typeof TEXT_SIZES)[number]
export type TextChange = "larger" | "smaller" | number

const LAST = TEXT_SIZES.length - 1

export function textStepOf(points: number): number {
  const away = TEXT_SIZES.map(({ size }) => Math.abs(size - points))
  return away.indexOf(Math.min(...away))
}

export function textSizeAt(step: number): TextSize {
  return TEXT_SIZES[Math.min(LAST, Math.max(0, step))] ?? TEXT_SIZES[0]
}

export function nextTextSize(points: number): TextSize {
  const step = textStepOf(points)
  return textSizeAt(step === LAST ? 0 : step + 1)
}

export function changedTextSize(points: number, change: TextChange): TextSize {
  if (typeof change === "number") return textSizeAt(textStepOf(change))
  return textSizeAt(textStepOf(points) + (change === "larger" ? 1 : -1))
}

export function textChangeIn(word: string): TextChange | null {
  if (word === "larger" || word === "smaller") return word
  const points = /^\d{2}$/.test(word) ? Number(word) : 0
  return points >= LEAST_POINTS && points <= MOST_POINTS ? points : null
}
