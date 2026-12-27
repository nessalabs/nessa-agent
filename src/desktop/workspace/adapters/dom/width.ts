import { useLayoutEffect, useState, type RefObject } from "react"
import { flushSync } from "react-dom"

export function useAtLeastWide(
  element: RefObject<HTMLElement | null>,
  min: number,
): boolean {
  const [wide, setWide] = useState(false)
  useLayoutEffect(() => {
    const target = element.current
    if (!target || typeof ResizeObserver === "undefined") return
    let last: boolean | null = null
    let latest = false
    let frame: number | null = null
    const observer = new ResizeObserver(([entry]) => {
      const next =
        (entry.borderBoxSize?.[0]?.inlineSize ?? entry.contentRect.width) >= min
      latest = next
      if (frame !== null || next === last) return
      frame = requestAnimationFrame(() => {
        frame = null
        if (latest === last) return
        last = latest
        flushSync(() => setWide(latest))
      })
    })
    observer.observe(target)
    return () => {
      observer.disconnect()
      if (frame !== null) cancelAnimationFrame(frame)
    }
  }, [element, min])
  return wide
}

export function useInlineSize(
  element: RefObject<HTMLElement | null>,
  on: boolean,
): number {
  const [size, setSize] = useState(0)
  useLayoutEffect(() => {
    const target = element.current
    if (!on || !target || typeof ResizeObserver === "undefined") {
      setSize(0)
      return
    }
    let latest = 0
    let frame: number | null = null
    const observer = new ResizeObserver(([entry]) => {
      latest = Math.round(entry.borderBoxSize?.[0]?.inlineSize ?? entry.contentRect.width)
      if (frame !== null) return
      frame = requestAnimationFrame(() => {
        frame = null
        setSize(latest)
      })
    })
    observer.observe(target)
    return () => {
      observer.disconnect()
      if (frame !== null) cancelAnimationFrame(frame)
    }
  }, [element, on])
  return size
}
