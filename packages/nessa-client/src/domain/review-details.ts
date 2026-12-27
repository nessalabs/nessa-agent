import type {
  SessionPermission,
  SessionQuestion,
  SessionQuestionEntry,
  SessionReviewEntry,
} from "../generated/product.js"

export type InteractionDetail<Entry, Shown> =
  | { readonly state: "loading"; readonly entry: Entry }
  | {
      readonly state: "failed"
      readonly entry: Entry
      readonly error: unknown
    }
  | {
      readonly state: "loaded"
      readonly entry: Entry
      readonly shown: Shown
    }
export type ReviewDetail = InteractionDetail<SessionReviewEntry, SessionPermission>
export type QuestionDetail = InteractionDetail<SessionQuestionEntry, SessionQuestion>

export type ReviewDetailsTimer = {
  set(run: () => void, ms: number): unknown
  clear(handle: unknown): void
}

export const REVIEW_RETRY_FIRST_MS = 1000
export const REVIEW_RETRY_MOST_MS = 30_000

const systemTimer: ReviewDetailsTimer = {
  set: (run, ms) => setTimeout(run, ms),
  clear: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>),
}

export function interactionDetails<Entry, Shown>({
  keyOf,
  read,
  changed,
  timer = systemTimer,
}: {
  keyOf: (entry: Entry) => string
  read: (key: string, signal: AbortSignal) => Promise<Shown>
  changed: () => void
  timer?: ReviewDetailsTimer
}) {
  type Detail = InteractionDetail<Entry, Shown>
  type Held = {
    detail: Detail
    abort?: AbortController
    wait?: unknown
    delayMs: number
    waiters: ((detail: Detail | undefined) => void)[]
  }
  const held = new Map<string, Held>()
  let listed: readonly Entry[] = []
  let disposed = false

  const tell = (one: Held, detail: Detail | undefined) => {
    for (const resolve of one.waiters.splice(0)) resolve(detail)
  }
  const settle = (held: Held) => {
    held.abort?.abort()
    held.abort = undefined
    if (held.wait !== undefined) timer.clear(held.wait)
    held.wait = undefined
  }
  const attempt = (key: string) => {
    const one = held.get(key)
    if (!one || disposed) return
    settle(one)
    const abort = (one.abort = new AbortController())
    read(key, abort.signal).then(
      (shown) => {
        if (one.abort !== abort || held.get(key) !== one) return
        one.abort = undefined
        one.delayMs = REVIEW_RETRY_FIRST_MS
        one.detail = { state: "loaded", entry: one.detail.entry, shown }
        tell(one, one.detail)
        changed()
      },
      (error: unknown) => {
        if (one.abort !== abort || held.get(key) !== one) return
        one.abort = undefined
        const wasFailed = one.detail.state === "failed"
        one.detail = { state: "failed", entry: one.detail.entry, error }
        tell(one, one.detail)
        const delay = one.delayMs
        one.delayMs = Math.min(delay * 2, REVIEW_RETRY_MOST_MS)
        one.wait = timer.set(() => {
          one.wait = undefined
          attempt(key)
        }, delay)
        if (!wasFailed) changed()
      },
    )
  }

  return {
    follow(entries: readonly Entry[]) {
      if (disposed) return
      listed = entries
      const keys = new Set(entries.map(keyOf))
      for (const [key, one] of held)
        if (!keys.has(key)) {
          settle(one)
          held.delete(key)
          tell(one, undefined)
        }
      for (const entry of entries) {
        const key = keyOf(entry)
        if (held.has(key)) continue
        held.set(key, {
          detail: { state: "loading", entry },
          delayMs: REVIEW_RETRY_FIRST_MS,
          waiters: [],
        })
        attempt(key)
      }
    },
    details(): readonly Detail[] {
      return listed.flatMap((entry) => {
        const one = held.get(keyOf(entry))
        return one ? [one.detail] : []
      })
    },
    get(key: string): Detail | undefined {
      return held.get(key)?.detail
    },
    settled(key: string): Promise<Detail | undefined> {
      const one = held.get(key)
      if (!one || one.detail.state !== "loading") return Promise.resolve(one?.detail)
      return new Promise((resolve) => one.waiters.push(resolve))
    },
    retry(key: string) {
      const one = held.get(key)
      if (!one || disposed || one.detail.state !== "failed") return
      one.delayMs = REVIEW_RETRY_FIRST_MS
      one.detail = { state: "loading", entry: one.detail.entry }
      changed()
      attempt(key)
    },
    dispose() {
      disposed = true
      for (const one of held.values()) {
        settle(one)
        tell(one, undefined)
      }
      held.clear()
      listed = []
    },
  }
}

export function reviewDetails(options: {
  read: (review: string, signal: AbortSignal) => Promise<SessionPermission>
  changed: () => void
  timer?: ReviewDetailsTimer
}) {
  return interactionDetails<SessionReviewEntry, SessionPermission>({
    keyOf: (entry) => entry.reviewId,
    ...options,
  })
}
export function questionDetails(options: {
  read: (question: string, signal: AbortSignal) => Promise<SessionQuestion>
  changed: () => void
  timer?: ReviewDetailsTimer
}) {
  return interactionDetails<SessionQuestionEntry, SessionQuestion>({
    keyOf: (entry) => entry.questionSetId,
    ...options,
  })
}

export type ReviewDetails = ReturnType<typeof reviewDetails>
export type QuestionDetails = ReturnType<typeof questionDetails>
