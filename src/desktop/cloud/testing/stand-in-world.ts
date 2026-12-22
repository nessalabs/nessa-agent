import type { StandInPorts, Weather } from "../adapters/in-memory/stand-in"
import type { TestWeather } from "./part-contract"

export const testNow = 1_766_400_000_000

export interface StandInWorld {
  readonly ports: StandInPorts
  readonly setWeather: (weather: TestWeather) => void
  readonly passTime: () => void
}

export function standInWorld(): StandInWorld {
  let weather: Weather = { kind: "fine" }
  const waiting = new Set<() => void>()
  return {
    ports: {
      now: () => testNow,
      after: (_ms, run) => {
        waiting.add(run)
        return () => waiting.delete(run)
      },
      weather: () => weather,
    },
    setWeather: (next) => {
      weather = next.kind === "slow" ? { kind: "slow", ms: 1 } : next
    },
    passTime: () => {
      const due = [...waiting]
      waiting.clear()
      for (const run of due) run()
    },
  }
}
