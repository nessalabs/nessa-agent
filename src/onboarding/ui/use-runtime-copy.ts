import * as React from "react"
import { onRuntimeCopy, runtimeCopy, type RuntimeCopy } from "../../host"

export function useRuntimeCopy(): RuntimeCopy | undefined {
  const [progress, setProgress] = React.useState<RuntimeCopy>()
  React.useEffect(() => {
    let stop = () => {}
    let cancelled = false
    let seen = false
    void (async () => {
      try {
        const unlisten = await onRuntimeCopy((next) => {
          seen = true
          if (!cancelled) setProgress(next)
        })
        if (cancelled) {
          unlisten()
          return
        }
        stop = unlisten
      } catch {
        if (cancelled) return
      }
      try {
        const snapshot = await runtimeCopy()
        if (!cancelled && !seen && snapshot) setProgress(snapshot)
      } catch (ignored) {
        void ignored
      }
    })()
    return () => {
      cancelled = true
      stop()
    }
  }, [])
  return progress
}
