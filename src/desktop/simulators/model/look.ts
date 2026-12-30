export type Appearance = "light" | "dark"

export const textSizes = [
  { size: "small", name: "Small" },
  { size: "large", name: "Standard" },
  { size: "extra_extra_large", name: "Large" },
  { size: "accessibility_medium", name: "Larger" },
  { size: "accessibility_extra_extra_extra_large", name: "Largest" },
] as const

const every = [
  "extra_small",
  "small",
  "medium",
  "large",
  "extra_large",
  "extra_extra_large",
  "extra_extra_extra_large",
  "accessibility_medium",
  "accessibility_large",
  "accessibility_extra_large",
  "accessibility_extra_extra_large",
  "accessibility_extra_extra_extra_large",
] as const

export type TextSize = (typeof every)[number]

export interface Look {
  readonly appearance?: Appearance
  readonly textSize?: TextSize
}

export function shownSize(told: TextSize | undefined): TextSize | undefined {
  if (told === undefined) return undefined
  const at = every.indexOf(told)
  return textSizes.filter(({ size }) => every.indexOf(size) <= at).at(-1)?.size ?? "small"
}
