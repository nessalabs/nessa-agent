import { useLayoutEffect, useRef } from "react"

export function useFitOnResize(
  windowWidth: number,
  columns: number,
  fit: (windowWidth: number) => void,
  active = true,
) {
  const latest = useRef(fit)
  latest.current = fit
  const seen = useRef<{ width: number; columns: number } | null>(null)
  useLayoutEffect(() => {
    if (!active) return
    const previous = seen.current
    seen.current = { width: windowWidth, columns }
    if (previous === null || previous.width !== windowWidth) {
      latest.current(windowWidth)
      return
    }
    if (previous.columns === columns) return
    const id = requestAnimationFrame(() => latest.current(windowWidth))
    return () => cancelAnimationFrame(id)
  }, [windowWidth, columns, active])
}
