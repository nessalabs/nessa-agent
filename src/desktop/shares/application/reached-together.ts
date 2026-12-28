import type { Reached } from "../model/reached"
import type { ReachedGateways, ReadCount } from "./reached-gateways"

export function reachedTogether<W>(
  parts: readonly ReachedGateways<W>[],
  count: ReadCount,
): ReachedGateways<W> {
  let from: readonly Reached[] = []
  let all: Reached = new Map()
  const everywhere = (hear: (part: ReachedGateways<W>) => () => void) => {
    const offs = parts.map(hear)
    return () => {
      for (const off of offs) off()
    }
  }
  return {
    read(pages) {
      for (const part of parts) part.read(pages)
    },
    reached() {
      const now = parts.map((part) => part.reached())
      if (now.length !== from.length || now.some((each, at) => each !== from[at])) {
        from = now
        all = new Map(now.flatMap((each) => [...each]))
      }
      return all
    },
    asked: count.asked,
    entries: () => parts.flatMap((part) => part.entries()),
    subscribe: (listener) => everywhere((part) => part.subscribe(listener)),
    onOrganizations: (listener) => everywhere((part) => part.onOrganizations(listener)),
    setCandidates(candidates) {
      for (const part of parts) part.setCandidates?.(candidates)
    },
    async stop() {
      await Promise.all(parts.map((part) => part.stop()))
    },
  }
}
