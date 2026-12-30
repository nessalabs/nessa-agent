import { isFading, type Side } from "../../model/fold"

export interface FoldFaces {
  outside: HTMLCanvasElement | null
  left: HTMLCanvasElement | null
  right: HTMLCanvasElement | null
}

export interface FacePainter {
  readonly paint: (from: HTMLCanvasElement, side: Side) => void
  readonly look: () => void
  readonly rest: (isAtRest: boolean) => void
  readonly sized: () => void
}

const sampled = 16
const leastDense = 2

const sizeOn = (face: HTMLCanvasElement, width: number, height: number) => {
  const dots = Math.max(leastDense, devicePixelRatio) * face.offsetWidth
  const part = dots > 0 ? Math.min(1, dots / width) : 1
  return { width: Math.round(width * part), height: Math.round(height * part) }
}

function copy(
  from: HTMLCanvasElement,
  to: HTMLCanvasElement | null,
  left = 0,
  width = from.width,
) {
  const pen = to?.getContext("2d")
  if (!to || !pen) return
  const size = sizeOn(to, width, from.height)
  if (to.width !== size.width || to.height !== size.height) {
    to.width = size.width
    to.height = size.height
  }
  pen.imageSmoothingQuality = "high"
  pen.drawImage(from, left, 0, width, from.height, 0, 0, size.width, size.height)
}

function lightMeter() {
  const small = document.createElement("canvas")
  small.width = sampled
  small.height = sampled
  const pen = small.getContext("2d", { willReadFrequently: true })
  return (pictures: readonly (HTMLCanvasElement | null)[]): number => {
    const seen = pictures.filter((picture) => picture !== null)
    if (!pen || seen.length === 0) return 0
    let total = 0
    for (const picture of seen) {
      pen.clearRect(0, 0, sampled, sampled)
      pen.drawImage(picture, 0, 0, sampled, sampled)
      const { data } = pen.getImageData(0, 0, sampled, sampled)
      for (let at = 0; at < data.length; at += 4)
        total += (data[at] ?? 0) + (data[at + 1] ?? 0) + (data[at + 2] ?? 0)
    }
    return total / (3 * sampled * sampled * seen.length)
  }
}

export function facePainter(faces: FoldFaces, elapsed: () => number): FacePainter {
  const lightOf = lightMeter()
  let isAtRest = true
  let latest: { from: HTMLCanvasElement; side: Side } | undefined
  let darkSince: number | undefined
  const lights = new Map<Side, number>()
  const show = (from: HTMLCanvasElement, side: Side) => {
    if (side === "outside") return copy(from, faces.outside)
    const half = Math.ceil(from.width / 2)
    copy(from, faces.left, 0, half)
    copy(from, faces.right, from.width - half, half)
  }
  const isFade = (from: HTMLCanvasElement, side: Side) => {
    const shown =
      lights.get(side) ??
      lightOf(side === "outside" ? [faces.outside] : [faces.left, faces.right])
    const light = lightOf([from])
    const now = elapsed()
    const isDark = isFading(shown, light, now - (darkSince ?? now))
    const isAccepted = !isDark && darkSince !== undefined && isFading(shown, light, 0)
    darkSince = isDark ? (darkSince ?? now) : undefined
    lights.set(side, isDark ? shown : isAccepted ? light : Math.max(shown, light))
    return isDark
  }
  const paint = (from: HTMLCanvasElement, side: Side) => {
    if (side !== latest?.side) darkSince = undefined
    latest = { from, side }
    if (isAtRest || !isFade(from, side)) show(from, side)
  }
  return {
    paint,
    look: () => {
      if (latest && darkSince !== undefined) paint(latest.from, latest.side)
    },
    sized: () => {
      if (latest && darkSince === undefined) show(latest.from, latest.side)
    },
    rest: (next) => {
      if (next === isAtRest) return
      isAtRest = next
      darkSince = undefined
      lights.clear()
      if (isAtRest && latest) show(latest.from, latest.side)
    },
  }
}
