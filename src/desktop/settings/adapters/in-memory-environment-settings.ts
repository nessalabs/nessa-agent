import type { EnvironmentSettings } from "../application/environment-settings"
import type { Values } from "../model/environment-values"

export type EnvironmentFault = "slow" | "refused" | "malformed"

export interface InMemoryEnvironmentSettings<
  V extends Values,
> extends EnvironmentSettings<V> {
  kept(id: string): V | undefined
  fault(id: string, fault: EnvironmentFault | undefined): void
  release(): void
}

export function inMemoryEnvironmentSettings<V extends Values>(
  start: Readonly<Record<string, V>>,
): InMemoryEnvironmentSettings<V> {
  const values = new Map(Object.entries(start))
  const faults = new Map<string, EnvironmentFault>()
  let held: (() => void)[] = []
  const answer = async (id: string, patch?: Partial<V>): Promise<V> => {
    const fault = faults.get(id)
    if (fault === "slow") await new Promise<void>((resolve) => held.push(resolve))
    const value = values.get(id)
    if (!value) throw new Error(`No environment ${id}`)
    if (fault === "refused") throw new Error("Refused")
    if (fault === "malformed") throw new Error("Unreadable answer")
    if (!patch) return value
    const next = { ...value, ...patch }
    values.set(id, next)
    return next
  }
  return {
    read: (id) => answer(id),
    change: (id, patch) => answer(id, patch),
    kept: (id) => values.get(id),
    fault(id, fault) {
      if (fault) faults.set(id, fault)
      else faults.delete(id)
    },
    release() {
      const waiting = held
      held = []
      for (const go of waiting) go()
    },
  }
}
