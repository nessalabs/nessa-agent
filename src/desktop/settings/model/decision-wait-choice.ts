import { waitWords, type WaitUnit } from "./decision-wait"

const units = {
  minutes: { seconds: 60, most: 1440 },
  hours: { seconds: 3600, most: 24 },
} as const satisfies Record<WaitUnit, { seconds: number; most: number }>
export const unitOptions = [
  { id: "minutes", label: "minutes" },
  { id: "hours", label: "hours" },
] as const

export function parse(
  text: string,
  unit: WaitUnit,
): { seconds: number } | { problem: string } {
  const trimmed = text.trim()
  const amount = /^\d+$/.test(trimmed) ? Number(trimmed) : Number.NaN
  const most = units[unit].most
  if (!Number.isSafeInteger(amount) || amount < 1 || amount > most)
    return { problem: `1 to ${most.toLocaleString("en-US")} ${unit}.` }
  return { seconds: amount * units[unit].seconds }
}

const waitPresets = [60, 300, 900, 1800, 3600, 14_400, 86_400]

export function waitOptions(
  current: number,
): readonly { readonly id: string; readonly label: string }[] {
  return [...new Set([...waitPresets, current])]
    .sort((a, b) => a - b)
    .map((seconds) => ({ id: String(seconds), label: waitWords(seconds) }))
}
