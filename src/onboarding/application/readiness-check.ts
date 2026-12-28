import type { AgentReadinessAnswer, AgentReadinessSource } from "./ports"

export interface ReadinessCheck {
  check(): Promise<void>
  abandon(): void
}

export function createReadinessCheck(
  source: AgentReadinessSource,
  receive: (answer: AgentReadinessAnswer) => void,
  busyChanged: (busy: boolean) => void = () => undefined,
): ReadinessCheck {
  let latest = 0
  let inFlight = 0
  let running: Promise<void> | undefined

  function release(generation: number): void {
    if (generation === 0 || inFlight !== generation) return
    inFlight = 0
    running = undefined
    busyChanged(false)
  }

  return {
    check() {
      if (inFlight !== 0) return running ?? Promise.resolve()
      const generation = (latest += 1)
      inFlight = generation
      busyChanged(true)
      running = (async () => {
        try {
          const answer = await source.read()
          if (generation === latest) receive(answer)
        } finally {
          release(generation)
        }
      })()
      return running
    },
    abandon() {
      latest += 1
      release(inFlight)
    },
  }
}
