import { existsSync, readFileSync, statSync } from "node:fs"
import { AS_RELEASED, type MachineSettings } from "./machines.ts"
import type { PriceChange } from "./prices.ts"

export type OutsideSettings = {
  readonly machines: MachineSettings
  readonly prices: readonly PriceChange[]
  readonly boat: { readonly delayMs: number; readonly away: boolean }
}

const UNTOUCHED: OutsideSettings = {
  machines: AS_RELEASED,
  prices: [],
  boat: { delayMs: 0, away: false },
}

type Written = Partial<OutsideSettings> & {
  readonly dials?: { readonly boat?: Partial<OutsideSettings["boat"]> }
}

export function settingsIn(file: string): () => OutsideSettings {
  let readAtMs = 0
  let settings = UNTOUCHED
  return () => {
    if (!existsSync(file)) return settings
    const { mtimeMs } = statSync(file)
    if (mtimeMs !== readAtMs) {
      const read = JSON.parse(readFileSync(file, "utf8")) as Written
      settings = {
        machines: read.machines ?? UNTOUCHED.machines,
        prices: read.prices ?? UNTOUCHED.prices,
        boat: { ...UNTOUCHED.boat, ...read.dials?.boat },
      }
      readAtMs = mtimeMs
    }
    return settings
  }
}
