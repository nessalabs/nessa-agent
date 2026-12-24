import { existsSync, readFileSync, statSync } from "node:fs"
import { AS_RELEASED, type MachineSettings } from "./machines.ts"
import type { PriceChange } from "./prices.ts"

export type OutsideSettings = {
  readonly machines: MachineSettings
  readonly prices: readonly PriceChange[]
}

const UNTOUCHED: OutsideSettings = { machines: AS_RELEASED, prices: [] }

export function settingsIn(file: string): () => OutsideSettings {
  let readAtMs = 0
  let settings = UNTOUCHED
  return () => {
    if (!existsSync(file)) return settings
    const { mtimeMs } = statSync(file)
    if (mtimeMs !== readAtMs) {
      const read = JSON.parse(readFileSync(file, "utf8")) as Partial<OutsideSettings>
      settings = { ...UNTOUCHED, ...read }
      readAtMs = mtimeMs
    }
    return settings
  }
}
