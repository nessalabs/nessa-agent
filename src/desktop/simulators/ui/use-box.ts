import { useLayoutEffect, useState, type RefObject } from "react"
import type { Box } from "../model/fold-space"

const unmeasured: Box = { width: 0, height: 0 }

export function useBox(of: RefObject<HTMLElement | null>): Box {
  const [box, setBox] = useState(unmeasured)
  useLayoutEffect(() => {
    const element = of.current
    if (!element) return
    const measure = () => {
      const { offsetWidth: width, offsetHeight: height } = element
      setBox((last) =>
        last.width === width && last.height === height ? last : { width, height },
      )
    }
    measure()
    if (typeof ResizeObserver === "undefined") return
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    return () => observer.disconnect()
  }, [of])
  return box
}
