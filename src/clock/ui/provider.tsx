import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useSyncExternalStore,
  type ReactNode,
} from "react"

type Listener = () => void

type Clock = {
  now: () => number
  elapsed: () => number
  storeFor(interval: number): ClockStore
}

type ClockStore = {
  getSnapshot(): number
  subscribe(listener: Listener): () => void
}

const ClockContext = createContext<Clock | null>(null)

const MINUTE_ALIGNMENT_THRESHOLD_MS = 30_000

function isHidden(): boolean {
  return typeof document !== "undefined" && document.visibilityState === "hidden"
}

function nextDelay(interval: number, now: () => number): number {
  if (interval < MINUTE_ALIGNMENT_THRESHOLD_MS) return interval
  const current = now()
  if (!Number.isFinite(current) || current <= 0) return interval
  const aligned = interval - (current % interval)
  return aligned > 0 && aligned <= interval ? aligned : interval
}

export function createClockStore(interval: number, now: () => number): ClockStore {
  let revision = 0
  let activeListeners: Set<Listener> | undefined
  let timer: number | undefined
  let onVisibilityChange: (() => void) | undefined

  return {
    getSnapshot: () => revision,
    subscribe(listener) {
      if (!activeListeners) {
        const listeners = new Set<Listener>()
        activeListeners = listeners

        const clearTimer = () => {
          if (timer !== undefined) {
            window.clearTimeout(timer)
            timer = undefined
          }
        }

        const emit = () => {
          revision += 1
          listeners.forEach((each) => each())
        }

        const schedule = () => {
          if (activeListeners !== listeners) return
          clearTimer()
          if (isHidden()) return
          timer = window.setTimeout(
            () => {
              timer = undefined
              if (activeListeners !== listeners) return
              if (isHidden()) return
              emit()
              schedule()
            },
            nextDelay(interval, now),
          )
        }

        onVisibilityChange = () => {
          if (activeListeners !== listeners) return
          if (isHidden()) {
            clearTimer()
            return
          }
          if (timer === undefined) {
            emit()
            schedule()
          }
        }

        if (typeof document !== "undefined") {
          document.addEventListener("visibilitychange", onVisibilityChange)
        }
        schedule()
      }

      const listeners = activeListeners
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
        if (listeners.size > 0 || activeListeners !== listeners) return
        activeListeners = undefined
        if (timer !== undefined) {
          window.clearTimeout(timer)
          timer = undefined
        }
        if (onVisibilityChange && typeof document !== "undefined") {
          document.removeEventListener("visibilitychange", onVisibilityChange)
          onVisibilityChange = undefined
        }
      }
    },
  }
}

function createClock(now: () => number, elapsed: () => number): Clock {
  const stores = new Map<number, ClockStore>()
  return {
    now,
    elapsed,
    storeFor(interval) {
      let store = stores.get(interval)
      if (!store) {
        store = createClockStore(interval, now)
        stores.set(interval, store)
      }
      return store
    },
  }
}

/**
 * The process's monotonic elapsed time. Composition passes this for a
 * duration. A seeded workspace clock is a different clock and must not be
 * used in its place.
 */
export function monotonicElapsed(): () => number {
  return () => performance.now()
}

/**
 * Supplies the clocks below it. `now` is the workspace time, which a seeded
 * page freezes. `elapsed` is monotonic time for a duration; it is not `now`,
 * so a frozen workspace clock cannot pin a deadline open. Both are required:
 * omitting `elapsed` must not reach for the process clock from here.
 */
export function ClockProvider({
  now,
  elapsed,
  children,
}: {
  now: () => number
  elapsed: () => number
  children: ReactNode
}) {
  const clock = useMemo(() => createClock(now, elapsed), [now, elapsed])
  return <ClockContext.Provider value={clock}>{children}</ClockContext.Provider>
}

/** Monotonic time for a duration. It does not subscribe; a label uses `useNow`. */
export function useElapsed(): () => number {
  const clock = useContext(ClockContext)
  if (!clock)
    throw new Error("useElapsed needs a ClockProvider: the clock comes from composition")
  return clock.elapsed
}

/** The injected clock, without subscribing. A deadline reads it; a label uses `useNow`. */
export function useClock(): () => number {
  const clock = useContext(ClockContext)
  if (!clock)
    throw new Error("useClock needs a ClockProvider: the clock comes from composition")
  return clock.now
}

/** The injected time now, read again when the interval publishes a tick. */
export function useNow(interval: number): number {
  const clock = useContext(ClockContext)
  if (!clock)
    throw new Error("useNow needs a ClockProvider: the clock comes from composition")
  const store = clock.storeFor(interval)
  const subscribe = useCallback(
    (listener: Listener) => store.subscribe(listener),
    [store],
  )
  useSyncExternalStore(subscribe, store.getSnapshot)
  return clock.now()
}
