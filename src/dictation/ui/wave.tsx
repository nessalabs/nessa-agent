import { useEffect, useRef } from "react"

const BAR_STEP = 5
const BAR_WIDTH = 2.5
const BAR_EVERY_MS = 55
const LOUD = 0.12

export function Wave({ level, className }: { level: () => number; className: string }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const latest = useRef(level)
  latest.current = level
  useEffect(() => {
    const drawn = canvas.current
    const pen = drawn?.getContext("2d")
    if (!drawn || !pen) return
    let bars: number[] = []
    let last = 0
    let frame = 0
    const paint = (now: number) => {
      frame = requestAnimationFrame(paint)
      if (now - last < BAR_EVERY_MS) return
      last = now
      const { clientWidth: width, clientHeight: height } = drawn
      const count = Math.floor(width / BAR_STEP)
      const isStill = document.documentElement.dataset.motion === "reduced"
      const loudness = isStill ? 0.2 : Math.min(1, latest.current() / LOUD)
      bars = [...bars, loudness].slice(-count)
      const ratio = window.devicePixelRatio || 1
      const wide = Math.round(width * ratio)
      if (drawn.width !== wide) {
        drawn.width = wide
        drawn.height = Math.round(height * ratio)
      }
      pen.setTransform(ratio, 0, 0, ratio, 0, 0)
      pen.clearRect(0, 0, width, height)
      pen.fillStyle = getComputedStyle(drawn).color
      for (let index = 0; index < count; index += 1) {
        const bar = bars[bars.length - count + index]
        const tall = Math.max(2, (bar ?? 0) * 20)
        pen.globalAlpha = bar === undefined ? 0.16 : 0.3 + (0.6 * index) / count
        pen.beginPath()
        pen.roundRect(index * BAR_STEP, (height - tall) / 2, BAR_WIDTH, tall, 1.25)
        pen.fill()
      }
    }
    frame = requestAnimationFrame(paint)
    return () => cancelAnimationFrame(frame)
  }, [])
  return <canvas ref={canvas} className={className} aria-hidden="true" />
}
