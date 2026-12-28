import { HeldFileReadError, type HeldFileReader } from "../../application/ports"
import type { HeldFile, HeldFileFailure } from "../../model"

export type HeldFileShown =
  | { readonly state: "loading" }
  | { readonly state: "shown"; readonly url: string; readonly bytes: Blob }
  | { readonly state: "failed"; readonly reason: HeldFileFailure }

export type ObjectUrls = {
  create(bytes: Blob): string
  revoke(url: string): void
}

export type HeldFileTimer = (ms: number, elapsed: () => void) => () => void

const pageUrls: ObjectUrls = {
  create: (bytes) => URL.createObjectURL(bytes),
  revoke: (url) => URL.revokeObjectURL(url),
}

const pageTimer: HeldFileTimer = (ms, elapsed) => {
  const id = setTimeout(elapsed, ms)
  return () => clearTimeout(id)
}

export const HELD_FILE_READS_AT_ONCE = 2

export const HELD_FILE_RETRY_DELAYS_MS: readonly number[] = Object.freeze([
  1_000, 2_000, 5_000, 10_000, 30_000,
])

const loading: HeldFileShown = Object.freeze({ state: "loading" })

function unlessAborted<T>(waiting: Promise<T>, signal: AbortSignal): Promise<T> {
  if (signal.aborted)
    return Promise.reject(new HeldFileReadError("unavailable", signal.reason))
  return new Promise((resolve, reject) => {
    const abandon = () => reject(new HeldFileReadError("unavailable", signal.reason))
    signal.addEventListener("abort", abandon, { once: true })
    waiting
      .then(resolve, reject)
      .finally(() => signal.removeEventListener("abort", abandon))
  })
}

const settledFailures: ReadonlySet<HeldFileFailure> = new Set([
  "not-held",
  "deleted",
  "damaged",
])

const reasonOf = (error: unknown): HeldFileFailure =>
  error instanceof HeldFileReadError ? error.reason : "unavailable"

export function heldFileUrls(
  read: HeldFileReader,
  {
    urls = pageUrls,
    timer = pageTimer,
    readsAtOnce = HELD_FILE_READS_AT_ONCE,
  }: { urls?: ObjectUrls; timer?: HeldFileTimer; readsAtOnce?: number } = {},
) {
  type Entry = {
    shown: HeldFileShown
    holders: number
    listeners: Set<() => void>
    reading: AbortController
    arriving: Promise<Blob> | undefined
    failures: number
    stopWaiting: (() => void) | undefined
  }
  const entries = new Map<string, Entry>()
  const keyOf = (conversationId: string, file: HeldFile) =>
    JSON.stringify([conversationId, file.digest, file.mediaType, file.size])

  const waiting: (() => void)[] = []
  let going = 0
  const startNext = () => {
    while (going < readsAtOnce && waiting.length > 0) waiting.shift()?.()
  }
  const queued = (conversationId: string, file: HeldFile, signal: AbortSignal) =>
    new Promise<Blob>((resolve, reject) => {
      const start = () => {
        signal.removeEventListener("abort", leave)
        going += 1
        read(conversationId, file, signal)
          .then(resolve, reject)
          .finally(() => {
            going -= 1
            startNext()
          })
      }
      const leave = () => {
        const at = waiting.indexOf(start)
        if (at >= 0) waiting.splice(at, 1)
        reject(new HeldFileReadError("unavailable", signal.reason))
      }
      if (signal.aborted) return leave()
      signal.addEventListener("abort", leave, { once: true })
      waiting.push(start)
      startNext()
    })

  const settle = (entry: Entry, shown: HeldFileShown) => {
    entry.shown = shown
    for (const listener of entry.listeners) listener()
  }
  const load = (key: string, entry: Entry, conversationId: string, file: HeldFile) => {
    entry.stopWaiting?.()
    entry.stopWaiting = undefined
    const reading = new AbortController()
    entry.reading = reading
    const arriving = queued(conversationId, file, reading.signal)
    entry.arriving = arriving
    arriving.then(
      (bytes) => {
        if (reading.signal.aborted) return
        entry.arriving = undefined
        entry.failures = 0
        settle(entry, { state: "shown", url: urls.create(bytes), bytes })
      },
      (error: unknown) => {
        if (reading.signal.aborted) return
        entry.arriving = undefined
        const reason = reasonOf(error)
        settle(entry, { state: "failed", reason })
        if (settledFailures.has(reason)) return
        const delays = HELD_FILE_RETRY_DELAYS_MS
        const delay = delays[Math.min(entry.failures, delays.length - 1)] ?? 0
        entry.failures += 1
        entry.stopWaiting = timer(delay, () => {
          entry.stopWaiting = undefined
          if (entries.get(key) === entry) load(key, entry, conversationId, file)
        })
      },
    )
  }
  const askAgain = (
    key: string,
    entry: Entry,
    conversationId: string,
    file: HeldFile,
  ) => {
    if (entry.shown.state !== "failed" || settledFailures.has(entry.shown.reason)) return
    settle(entry, loading)
    load(key, entry, conversationId, file)
  }
  const release = (key: string, entry: Entry) => {
    if (entry.holders > 0 || entries.get(key) !== entry) return
    entries.delete(key)
    entry.reading.abort()
    entry.stopWaiting?.()
    if (entry.shown.state === "shown") urls.revoke(entry.shown.url)
  }
  return {
    current(conversationId: string, file: HeldFile): HeldFileShown {
      return entries.get(keyOf(conversationId, file))?.shown ?? loading
    },
    watch(conversationId: string, file: HeldFile, listener: () => void): () => void {
      const key = keyOf(conversationId, file)
      let entry = entries.get(key)
      if (!entry) {
        const created: Entry = {
          shown: loading,
          holders: 0,
          listeners: new Set(),
          reading: new AbortController(),
          arriving: undefined,
          failures: 0,
          stopWaiting: undefined,
        }
        entry = created
        entries.set(key, created)
        load(key, created, conversationId, file)
      }
      const held = entry
      held.holders += 1
      held.listeners.add(listener)
      let stopped = false
      return () => {
        if (stopped) return
        stopped = true
        held.holders -= 1
        held.listeners.delete(listener)
        void Promise.resolve().then(() => release(key, held))
      }
    },
    retry(conversationId: string, file: HeldFile) {
      const key = keyOf(conversationId, file)
      const entry = entries.get(key)
      if (entry) askAgain(key, entry, conversationId, file)
    },
    async bytes(conversationId: string, file: HeldFile, signal: AbortSignal) {
      const key = keyOf(conversationId, file)
      const entry = entries.get(key)
      if (entry?.shown.state === "shown") return entry.shown.bytes
      if (entry?.shown.state === "failed") {
        if (settledFailures.has(entry.shown.reason))
          throw new HeldFileReadError(entry.shown.reason)
        askAgain(key, entry, conversationId, file)
      }
      if (entry?.arriving) return unlessAborted(entry.arriving, signal)
      return queued(conversationId, file, signal)
    },
  }
}

export type HeldFileUrls = ReturnType<typeof heldFileUrls>
