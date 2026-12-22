import type { EasyChoices } from "../../workspace/model/decision-insights"

export type WaitUnit = "minutes" | "hours"

/** A wait in the largest unit it is a whole number of: 7200 → 2 hours. */
export function split(seconds: number): { amount: number; unit: WaitUnit } {
  return seconds % 3600 === 0
    ? { amount: seconds / 3600, unit: "hours" }
    : { amount: Math.round(seconds / 60), unit: "minutes" }
}

export function waitWords(seconds: number): string {
  const wait = split(seconds)
  return `${wait.amount} ${wait.amount === 1 ? wait.unit.slice(0, -1) : wait.unit}`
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
