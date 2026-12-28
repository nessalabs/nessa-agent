export const headerImageMaxBytes = 25 * 1024 * 1024

export type HeaderImageRefusal = "not-an-image" | "too-large"

export type HeaderImageCheck = { ok: true } | { ok: false; reason: HeaderImageRefusal }

export function checkHeaderImage(file: { type: string; size: number }): HeaderImageCheck {
  if (!file.type.startsWith("image/")) return { ok: false, reason: "not-an-image" }
  if (file.size > headerImageMaxBytes) return { ok: false, reason: "too-large" }
  return { ok: true }
}

export const headerImageRefusalMs = 4000

export const headerImageRefusalText: Record<HeaderImageRefusal, string> = {
  "not-an-image": "That file isn’t an image",
  "too-large": "Images up to 25 MB",
}

export interface HeaderFraming {
  x: number
  y: number
  zoom: number
}

export const headerZoomRange = { min: 1, max: 3 } as const

export const defaultHeaderFraming: HeaderFraming = { x: 0.5, y: 0.5, zoom: 1 }

type Size = { width: number; height: number }

export interface HeaderPlacement {
  width: number
  height: number
  left: number
  top: number
}

function within(value: number, low: number, high: number) {
  return low > high ? (low + high) / 2 : Math.min(high, Math.max(low, value))
}

export function clampHeaderFraming(
  framing: HeaderFraming,
  frame: Size,
  picture: Size,
): HeaderFraming {
  const zoom = within(framing.zoom, headerZoomRange.min, headerZoomRange.max)
  const { width, height } = placeHeaderImage({ ...framing, zoom }, frame, picture, false)
  if (width <= 0 || height <= 0) return { ...defaultHeaderFraming, zoom }
  const halfX = frame.width / 2 / width
  const halfY = frame.height / 2 / height
  return {
    x: within(framing.x, halfX, 1 - halfX),
    y: within(framing.y, halfY, 1 - halfY),
    zoom,
  }
}

export function placeHeaderImage(
  framing: HeaderFraming,
  frame: Size,
  picture: Size,
  clamp = true,
): HeaderPlacement {
  if (picture.width <= 0 || picture.height <= 0) {
    return { width: frame.width, height: frame.height, left: 0, top: 0 }
  }
  const f = clamp ? clampHeaderFraming(framing, frame, picture) : framing
  const cover = Math.max(frame.width / picture.width, frame.height / picture.height)
  const width = picture.width * cover * f.zoom
  const height = picture.height * cover * f.zoom
  return {
    width,
    height,
    left: frame.width / 2 - f.x * width,
    top: frame.height / 2 - f.y * height,
  }
}

export function panHeaderFraming(
  framing: HeaderFraming,
  dx: number,
  dy: number,
  frame: Size,
  picture: Size,
): HeaderFraming {
  const { width, height } = placeHeaderImage(framing, frame, picture)
  if (width <= 0 || height <= 0) return framing
  return clampHeaderFraming(
    { ...framing, x: framing.x - dx / width, y: framing.y - dy / height },
    frame,
    picture,
  )
}

export function parseHeaderFraming(value: unknown): HeaderFraming {
  if (typeof value !== "object" || value === null) return defaultHeaderFraming
  const { x, y, zoom } = value as Record<string, unknown>
  const finite = (n: unknown): n is number => typeof n === "number" && Number.isFinite(n)
  if (!finite(x) || !finite(y) || !finite(zoom)) return defaultHeaderFraming
  return {
    x: within(x, 0, 1),
    y: within(y, 0, 1),
    zoom: within(zoom, headerZoomRange.min, headerZoomRange.max),
  }
}
