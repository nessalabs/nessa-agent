import { useEffect, useState } from "react"
import { useClock, useElapsed } from "../../../../clock"

export const workingShowAfterMs = 300
export const workingHoldMs = 600

export function useSettledWorking(working: boolean, startedAt?: number): boolean {
  const now = useClock()
  const elapsed = useElapsed()
  const lasted = () => startedAt !== undefined && now() - startedAt >= workingShowAfterMs
  const [shown, setShown] = useState(() => working && lasted())
  const [shownAt, setShownAt] = useState(() => elapsed())
  useEffect(() => {
    if (working && !shown) {
      const wait =
        startedAt === undefined
          ? workingShowAfterMs
          : Math.max(0, startedAt + workingShowAfterMs - now())
      const timer = window.setTimeout(() => {
        setShown(true)
        setShownAt(elapsed())
      }, wait)
      return () => window.clearTimeout(timer)
    }
    if (!working && shown) {
      const left = Math.max(0, shownAt + workingHoldMs - elapsed())
      const timer = window.setTimeout(() => setShown(false), left)
      return () => window.clearTimeout(timer)
    }
    return undefined
  }, [working, shown, shownAt, startedAt, now, elapsed])
  return shown || (working && lasted())
}
