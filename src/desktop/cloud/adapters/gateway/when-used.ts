import { CloudRefused } from "../../model/refusal"

interface Followed {
  follow(changed: () => void): () => void
}

export interface WhenUsed<Part> extends Followed {
  readonly part: () => Promise<Part>
}

export function whenUsed<Part extends Followed>(
  load: () => Promise<Part>,
): WhenUsed<Part> {
  let loaded: Part | undefined
  let loading: Promise<Part> | undefined
  const waiting = new Set<(part: Part) => void>()
  return {
    part: () => {
      loading ??= load().then(
        (made) => {
          loaded = made
          for (const start of waiting) start(made)
          waiting.clear()
          return made
        },
        () => {
          loading = undefined
          throw new CloudRefused({ kind: "offline" })
        },
      )
      return loading
    },
    follow: (changed) => {
      if (loaded) return loaded.follow(changed)
      let stop: (() => void) | undefined
      const start = (made: Part) => {
        stop = made.follow(changed)
      }
      waiting.add(start)
      return () => {
        waiting.delete(start)
        stop?.()
      }
    },
  }
}
