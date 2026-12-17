import { useCallback, useEffect, useRef } from "react"

export type VisibilityPollMode = "interval" | "after-settle"

export interface VisibilityPollOptions {
  readonly enabled: boolean
  readonly intervalMs: number
  readonly onPoll: () => void | Promise<void>
  readonly refreshOnFocus?: boolean
  readonly refreshOnVisible?: boolean
  readonly mode?: VisibilityPollMode
  readonly immediate?: boolean
}

function isHidden(): boolean {
  return typeof document !== "undefined" && document.visibilityState === "hidden"
}

function isPromiseLike(value: unknown): value is PromiseLike<unknown> {
  return (
    value !== null &&
    (typeof value === "object" || typeof value === "function") &&
    typeof (value as { then?: unknown }).then === "function"
  )
}

export function useVisibilityPoll({
  enabled,
  intervalMs,
  onPoll,
  refreshOnFocus = false,
  refreshOnVisible = true,
  mode = "interval",
  immediate = false,
}: VisibilityPollOptions): () => void {
  const onPollRef = useRef(onPoll)
  onPollRef.current = onPoll
  const nowRef = useRef<(() => void) | undefined>(undefined)

  useEffect(() => {
    if (!enabled) return

    let active = true
    let inFlight = false
    let timer: number | undefined

    const clearTimer = () => {
      if (timer === undefined) return
      if (mode === "after-settle") {
        window.clearTimeout(timer)
      } else {
        window.clearInterval(timer)
      }
      timer = undefined
    }

    const scheduleAfterSettle = () => {
      clearTimer()
      if (!active || inFlight || isHidden() || intervalMs <= 0) return
      timer = window.setTimeout(() => {
        timer = undefined
        runAfterSettle()
      }, intervalMs)
    }

    const runAfterSettle = () => {
      if (!active || inFlight || isHidden()) return
      inFlight = true
      let result: void | Promise<void>
      try {
        result = onPollRef.current()
      } catch {
        inFlight = false
        scheduleAfterSettle()
        return
      }
      if (!isPromiseLike(result)) {
        inFlight = false
        scheduleAfterSettle()
        return
      }
      Promise.resolve(result)
        .catch(() => undefined)
        .finally(() => {
          inFlight = false
          scheduleAfterSettle()
        })
    }

    const invokePoll = () => {
      try {
        const result = onPollRef.current()
        if (isPromiseLike(result)) {
          Promise.resolve(result).catch(() => undefined)
        }
      } catch {
        void 0
      }
    }

    const startInterval = () => {
      clearTimer()
      if (!active || isHidden() || intervalMs <= 0) return
      timer = window.setInterval(() => {
        if (!active || isHidden()) return
        invokePoll()
      }, intervalMs)
    }

    const start = () => {
      if (mode === "after-settle") {
        scheduleAfterSettle()
      } else {
        startInterval()
      }
    }

    const triggerNow = () => {
      if (!active || isHidden()) return
      if (mode === "after-settle") {
        clearTimer()
        runAfterSettle()
        return
      }
      invokePoll()
    }

    const onVisibilityChange = () => {
      if (!active) return
      if (isHidden()) {
        clearTimer()
        return
      }
      if (refreshOnVisible) {
        if (mode === "after-settle") {
          clearTimer()
          runAfterSettle()
        } else {
          clearTimer()
          invokePoll()
          startInterval()
        }
        return
      }
      start()
    }

    const onFocus = () => {
      triggerNow()
    }

    nowRef.current = triggerNow

    if (immediate) {
      triggerNow()
      if (mode === "interval") startInterval()
    } else {
      start()
    }

    const listenVisibility =
      typeof document !== "undefined" && (intervalMs > 0 || refreshOnVisible)
    if (listenVisibility) {
      document.addEventListener("visibilitychange", onVisibilityChange)
    }
    if (refreshOnFocus) {
      window.addEventListener("focus", onFocus)
    }

    return () => {
      active = false
      if (nowRef.current === triggerNow) nowRef.current = undefined
      clearTimer()
      if (listenVisibility) {
        document.removeEventListener("visibilitychange", onVisibilityChange)
      }
      if (refreshOnFocus) {
        window.removeEventListener("focus", onFocus)
      }
    }
  }, [enabled, intervalMs, refreshOnFocus, refreshOnVisible, mode, immediate])

  return useCallback(() => nowRef.current?.(), [])
}
