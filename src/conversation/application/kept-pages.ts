export type PageToKeep = {
  readonly artifactId: string
  readonly version: number
  readonly title: string
}

export type KeptPage = PageToKeep & {
  readonly digest: string
  readonly size: number
}

export type KeepAnswer = "done" | "full" | "gone" | "failed"

export type KeepRefusal = {
  readonly ask: "keep" | "drop"
  readonly why: Exclude<KeepAnswer, "done">
}

export type KeptPagesSource = {
  readonly follow: (show: (pages: readonly KeptPage[]) => void) => () => void
  readonly add: (page: PageToKeep) => Promise<KeepAnswer>
  readonly remove: (artifactId: string) => Promise<KeepAnswer>
}

export type KeptPagesState = {
  readonly pages: readonly KeptPage[]
  readonly asking: ReadonlySet<string>
  readonly refused: ReadonlyMap<string, KeepRefusal>
}

export type KeptPages = {
  readonly subscribe: (listener: () => void) => () => void
  readonly now: () => KeptPagesState
  readonly keep: (page: PageToKeep) => void
  readonly drop: (artifactId: string) => void
}

export const keepsNone: KeptPagesState = {
  pages: [],
  asking: new Set(),
  refused: new Map(),
}

export function createKeptPages(source: KeptPagesSource): KeptPages {
  const listeners = new Set<() => void>()
  let state = keepsNone
  let stop: (() => void) | undefined

  const become = (next: Partial<KeptPagesState>) => {
    state = { ...state, ...next }
    listeners.forEach((listener) => listener())
  }
  const send = (
    ask: KeepRefusal["ask"],
    artifactId: string,
    answer: () => Promise<KeepAnswer>,
  ) => {
    if (state.asking.has(artifactId)) return
    const refused = new Map(state.refused)
    refused.delete(artifactId)
    become({ asking: new Set(state.asking).add(artifactId), refused })
    void answer()
      .catch((): KeepAnswer => "failed")
      .then((said) => {
        const asking = new Set(state.asking)
        asking.delete(artifactId)
        if (said === "done") return become({ asking })
        become({
          asking,
          refused: new Map(state.refused).set(artifactId, { ask, why: said }),
        })
      })
  }

  return {
    subscribe: (listener) => {
      listeners.add(listener)
      stop ??= source.follow((pages) => become({ pages, refused: new Map() }))
      return () => {
        listeners.delete(listener)
        if (listeners.size > 0) return
        stop?.()
        stop = undefined
      }
    },
    now: () => state,
    keep: (page) => send("keep", page.artifactId, () => source.add(page)),
    drop: (artifactId) => send("drop", artifactId, () => source.remove(artifactId)),
  }
}
