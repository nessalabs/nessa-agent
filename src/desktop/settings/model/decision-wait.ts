import type { EasyChoices } from "../../workspace/model/decision-insights"

/** The wait is a whole number of one of these; the gateway takes 60 s to a day. */
export const units = {
  minutes: { seconds: 60, most: 1440 },
  hours: { seconds: 3600, most: 24 },
} as const
export type Unit = keyof typeof units
export const unitOptions = [
  { id: "minutes", label: "minutes" },
  { id: "hours", label: "hours" },
] as const

/** A wait in the largest unit it is a whole number of: 7200 → 2 hours. */
export function split(seconds: number): { amount: number; unit: Unit } {
  return seconds % 3600 === 0
    ? { amount: seconds / 3600, unit: "hours" }
    : { amount: Math.round(seconds / 60), unit: "minutes" }
}

/** The typed amount in seconds, or why it cannot be saved. */
export function parse(
  text: string,
  unit: Unit,
): { seconds: number } | { problem: string } {
  const trimmed = text.trim()
  const amount = /^\d+$/.test(trimmed) ? Number(trimmed) : Number.NaN
  const most = units[unit].most
  if (!Number.isSafeInteger(amount) || amount < 1 || amount > most)
    return { problem: `1 to ${most.toLocaleString("en-US")} ${unit}.` }
  return { seconds: amount * units[unit].seconds }
}

export function waitWords(seconds: number): string {
  const wait = split(seconds)
  return `${wait.amount} ${wait.amount === 1 ? wait.unit.slice(0, -1) : wait.unit}`
}

const waitPresets = [60, 300, 900, 1800, 3600, 14_400, 86_400]

export function waitOptions(
  current: number,
): readonly { readonly id: string; readonly label: string }[] {
  return [...new Set([...waitPresets, current])]
    .sort((a, b) => a - b)
    .map((seconds) => ({ id: String(seconds), label: waitWords(seconds) }))
}

export function autoPickWords(settings: {
  readonly easyChoices: EasyChoices
  readonly easyAfterSeconds: number
  readonly screen: boolean
}): string {
  switch (settings.easyChoices) {
    case "you":
      return "Auto-pick off"
    case "helper":
      if (settings.screen) return "Helper answers easy choices"
      return `Auto-pick after ${waitWords(settings.easyAfterSeconds)}`
    case "wait":
      return `Auto-pick after ${waitWords(settings.easyAfterSeconds)}`
  }
}
