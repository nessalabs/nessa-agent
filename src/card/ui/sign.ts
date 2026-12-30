import { inkContrast, type Ink } from "../../contrast"

export const LEAST_FOR_LETTERS = 2
const LEAST_FOR_LINE = 3

const INKS = { white: "light", black: "dark" } as const

export function signOf(
  color: string,
  letters: "white" | "black" = "white",
): { ink: Ink; hasRing: boolean } {
  const given = INKS[letters]
  const other = given === "light" ? "dark" : "light"
  return {
    ink: (inkContrast(color, given) ?? 0) >= LEAST_FOR_LETTERS ? given : other,
    hasRing: (inkContrast(color, "dark") ?? 0) < LEAST_FOR_LINE,
  }
}
