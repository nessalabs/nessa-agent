import { useEffect, useRef, type PointerEvent as ReactPointerEvent } from "react"

export function usePointerResize(
  axis: "x" | "y",
  {
    onStart,
    onMove,
  }: {
    onStart: () => void
    onMove: (delta: number) => void
  },
) {
  const start = useRef<number | null>(null)
  const frame = useRef(0)
  const at = (event: ReactPointerEvent<HTMLElement>) =>
    axis === "x" ? event.clientX : event.clientY
  const latest = useRef({ onMove })
  latest.current = { onMove }

  const end = useRef(() => {
    if (start.current === null) return
    start.current = null
    cancelAnimationFrame(frame.current)
    delete document.documentElement.dataset.desktopResizing
  })
  useEffect(() => {
    const finish = end.current
    return finish
  }, [])

  return {
    onPointerDown(event: ReactPointerEvent<HTMLElement>) {
      if (event.button !== 0) return
      event.preventDefault()
      onStart()
      event.currentTarget.setPointerCapture(event.pointerId)
      start.current = at(event)
      document.documentElement.dataset.desktopResizing = axis
    },
    onPointerMove(event: ReactPointerEvent<HTMLElement>) {
      if (start.current === null) return
      const delta = at(event) - start.current
      cancelAnimationFrame(frame.current)
      frame.current = requestAnimationFrame(() => latest.current.onMove(delta))
    },
    onPointerUp(event: ReactPointerEvent<HTMLElement>) {
      if (start.current === null) return
      const delta = at(event) - start.current
      cancelAnimationFrame(frame.current)
      latest.current.onMove(delta)
      if (event.currentTarget.hasPointerCapture(event.pointerId))
        event.currentTarget.releasePointerCapture(event.pointerId)
      end.current()
    },
    onPointerCancel: () => end.current(),
    onLostPointerCapture: () => end.current(),
  }
}
