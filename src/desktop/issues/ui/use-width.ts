import { useCallback, useEffect, useRef, useState } from "react"

export function useWidth() {
  const [width, setWidth] = useState<number | null>(null)
  const observer = useRef<ResizeObserver | null>(null)
  const ref = useCallback((element: HTMLDivElement | null) => {
    observer.current?.disconnect()
    observer.current = null
    if (!element) return
    const next = new ResizeObserver(([entry]) => {
      if (entry) setWidth(entry.contentRect.width)
    })
    next.observe(element)
    observer.current = next
  }, [])
  useEffect(() => () => observer.current?.disconnect(), [])
  return { ref, width }
}
