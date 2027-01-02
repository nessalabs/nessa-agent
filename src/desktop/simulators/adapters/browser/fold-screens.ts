import { isFading, type Side } from "../../model/fold"

export interface FoldScreens {
  readonly paint: (from: HTMLCanvasElement, side: Side) => void
  readonly look: () => void
  readonly rest: (isAtRest: boolean) => void
  readonly seenAs: (high: number) => void
  readonly of: (side: Side) => HTMLCanvasElement | undefined
  readonly onShown: (told: (side: Side) => void) => () => void
}

const sampled = 16
const unmeasured = 720

function copy(from: HTMLCanvasElement, to: HTMLCanvasElement, high: number) {
  const pen = to.getContext("2d")
  if (!pen) return
  const part = Math.min(1, high / from.height)
  const width = Math.round(from.width * part)
  const height = Math.round(from.height * part)
  if (to.width !== width || to.height !== height) {
    to.width = width
    to.height = height
  }
  pen.imageSmoothingQuality = "high"
  pen.drawImage(from, 0, 0, width, height)
}

function lightMeter() {
  const small = document.createElement("canvas")
  small.width = sampled
  small.height = sampled
  const pen = small.getContext("2d", { willReadFrequently: true })
  return (picture: HTMLCanvasElement | undefined): number => {
    if (!pen || !picture) return 0
    pen.clearRect(0, 0, sampled, sampled)
    pen.drawImage(picture, 0, 0, sampled, sampled)
    const { data } = pen.getImageData(0, 0, sampled, sampled)
    let total = 0
    for (let at = 0; at < data.length; at += 4)
      total += (data[at] ?? 0) + (data[at + 1] ?? 0) + (data[at + 2] ?? 0)
    return total / (3 * sampled * sampled)
  }
}

export function foldScreens(elapsed: () => number): FoldScreens {
  const lightOf = lightMeter()
  const screens = new Map<Side, HTMLCanvasElement>()
  const readers = new Set<(side: Side) => void>()
  let high = unmeasured
  let isAtRest = true
  let latest: { from: HTMLCanvasElement; side: Side } | undefined
  let darkSince: number | undefined
  const lights = new Map<Side, number>()
  const show = (from: HTMLCanvasElement, side: Side) => {
    const screen = screens.get(side) ?? document.createElement("canvas")
    screens.set(side, screen)
    copy(from, screen, high)
    for (const tell of readers) tell(side)
  }
  const isFade = (from: HTMLCanvasElement, side: Side) => {
    const shown = lights.get(side) ?? lightOf(screens.get(side))
    const light = lightOf(from)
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
    rest: (next) => {
      if (next === isAtRest) return
      isAtRest = next
      darkSince = undefined
      lights.clear()
      if (isAtRest && latest) show(latest.from, latest.side)
    },
    seenAs: (next) => {
      if (next <= 0 || Math.round(next) === Math.round(high)) return
      high = next
      if (latest && darkSince === undefined) show(latest.from, latest.side)
    },
    of: (side) => screens.get(side),
    onShown: (told) => {
      readers.add(told)
      return () => void readers.delete(told)
    },
  }
}
