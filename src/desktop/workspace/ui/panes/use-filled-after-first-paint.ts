import { startTransition, useEffect, useState } from "react"

export function useFilledAfterFirstPaint(): boolean {
  const [filled, setFilled] = useState(false)
  useEffect(() => {
    const handle = requestAnimationFrame(() => startTransition(() => setFilled(true)))
    return () => cancelAnimationFrame(handle)
  }, [])
  return filled
}
