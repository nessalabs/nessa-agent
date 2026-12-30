import { useLayoutEffect, useRef } from "react"
import { useElapsed } from "../../clock"

export const ambientBlurPx = 80
export const ambientBlurPadPx = ambientBlurPx * 3

export function ambientScale(boxPx: number, texturePx: number): number {
  return (boxPx + ambientBlurPadPx * 2) / texturePx
}

export function transparentStop(color: string): string {
  const match = /^(oklch|oklab|lch|lab|hsl|hsla|rgb|rgba|color)\((.*)\)$/i.exec(
    color.trim(),
  )
  if (!match) return "rgba(0,0,0,0)"
  const slash = match[2].lastIndexOf("/")
  if (slash === -1) return "rgba(0,0,0,0)"
  return `${match[1]}(${match[2].slice(0, slash).trimEnd()} / 0)`
}

export function paintAmbientLight(
  canvas: HTMLCanvasElement,
  boxPx: number,
  texturePx: number,
  color: string,
): boolean {
  const ctx = canvas.getContext("2d")
  if (!ctx) return false
  const scale = ambientScale(boxPx, texturePx)
  if (canvas.width !== texturePx) canvas.width = texturePx
  if (canvas.height !== texturePx) canvas.height = texturePx
  ctx.clearRect(0, 0, texturePx, texturePx)
  ctx.filter = `blur(${ambientBlurPx / scale}px)`
  const center = texturePx / 2
  const radius = boxPx / scale / 2
  ctx.beginPath()
  ctx.arc(center, center, radius, 0, Math.PI * 2)
  const gradient = ctx.createRadialGradient(center, center, 0, center, center, radius)
  gradient.addColorStop(0, color)
  gradient.addColorStop(1, transparentStop(color))
  ctx.fillStyle = gradient
  ctx.fill()
  ctx.filter = "none"
  return true
}

const lightColorProperties = [
  "--desktop-light-high",
  "--desktop-light-low",
  "--desktop-light-edge",
] as const

export function isAmbientLightTransition(
  event: { target: EventTarget | null; propertyName: string },
  surface: EventTarget,
): boolean {
  return (
    event.target === surface &&
    (lightColorProperties as readonly string[]).includes(event.propertyName)
  )
}

export function ambientCirclePx(
  width = window.innerWidth,
  height = window.innerHeight,
): number {
  return Math.max(width, height) * 0.7
}

export function DesktopAmbient() {
  const host = useRef<HTMLDivElement>(null)
  const high = useRef<HTMLCanvasElement>(null)
  const low = useRef<HTMLCanvasElement>(null)
  const elapsed = useElapsed()

  useLayoutEffect(() => {
    const root = host.current
    const highLight = high.current
    const lowLight = low.current
    if (!root || !highLight || !lowLight) return
    const surface = root.closest<HTMLElement>("[data-desktop-theme]")
    let box = ambientCirclePx()
    let painted = ""
    let stop = false
    const paint = () => {
      const style = getComputedStyle(root)
      const texture = parseFloat(style.getPropertyValue("--ambient-texture"))
      const highColor = style.getPropertyValue("--desktop-light-high").trim()
      const lowColor = style.getPropertyValue("--desktop-light-low").trim()
      if (!box || !texture || !highColor || !lowColor) return
      const key = `${box}|${texture}|${highColor}|${lowColor}`
      if (key === painted) return
      painted = key
      root.style.setProperty("--ambient-scale", String(ambientScale(box, texture)))
      paintAmbientLight(highLight, box, texture, highColor)
      paintAmbientLight(lowLight, box, texture, lowColor)
    }
    paint()
    let until = 0
    let pending = false
    let frame = 0
    const follow = () => {
      pending = false
      if (stop) return
      paint()
      if (elapsed() < until) schedule()
    }
    const schedule = () => {
      if (pending || stop) return
      pending = true
      frame = requestAnimationFrame(follow)
    }
    const observer =
      typeof ResizeObserver === "undefined"
        ? null
        : new ResizeObserver(() => {
            const nextBox = ambientCirclePx()
            if (nextBox === box) return
            box = nextBox
            schedule()
          })
    observer?.observe(document.documentElement)
    const watch = () => {
      until = elapsed() + 900
      schedule()
    }
    const onTransition = (event: Event) => {
      if (!surface || !(event instanceof TransitionEvent)) return
      if (!isAmbientLightTransition(event, surface)) return
      watch()
    }
    surface?.addEventListener("transitionrun", onTransition)
    const mutations =
      surface === null || typeof MutationObserver === "undefined"
        ? null
        : new MutationObserver(watch)
    if (surface) {
      mutations?.observe(surface, {
        attributes: true,
        attributeFilter: ["data-desktop-theme", "data-tinted-from-picture"],
      })
    }
    return () => {
      stop = true
      if (frame) cancelAnimationFrame(frame)
      observer?.disconnect()
      mutations?.disconnect()
      surface?.removeEventListener("transitionrun", onTransition)
    }
  }, [elapsed])

  return (
    <div className="desktop-ambient" ref={host} aria-hidden="true">
      <canvas ref={high} className="desktop-ambient-light desktop-ambient-light-high" />
      <canvas ref={low} className="desktop-ambient-light desktop-ambient-light-low" />
      <span className="desktop-grain" />
    </div>
  )
}
