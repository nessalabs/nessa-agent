import type { ReadCause } from "./page-reads"

export type PageInk = "light" | "dark"

export type PageTint =
  | { kind: "none" }
  | { kind: "tinted"; from: string; color: string; ink: PageInk; unanswered: number }

export type PageTintEvent =
  { kind: "read"; url: string; color: string | null; cause: ReadCause } | { kind: "gone" }

export const noTint: PageTint = { kind: "none" }

export const heldReads = 3

const hex = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i

function channels(color: string): number[] | null {
  const parts = hex.exec(color)
  return parts ? parts.slice(1).map((part) => parseInt(part, 16) / 255) : null
}

function brightness(parts: readonly number[]): number {
  const [red, green, blue] = parts.map((share) => {
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4
  }) as [number, number, number]
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue
}

function luminance(color: string): number | null {
  const parts = channels(color)
  return parts && brightness(parts)
}

export function inkContrast(color: string, ink: PageInk): number | null {
  const under = luminance(color)
  if (under === null) return null
  return ink === "light" ? 1.05 / (under + 0.05) : (under + 0.05) / 0.05
}

export function inkOn(color: string): PageInk | null {
  const light = inkContrast(color, "light")
  const dark = inkContrast(color, "dark")
  if (light === null || dark === null) return null
  return light >= dark ? "light" : "dark"
}

export const readable = 4.5
export const quietShare = 0.72
export const shadeShare = 0.07

export function quietContrast(color: string, ink: PageInk): number | null {
  const page = channels(color)
  if (page === null) return null
  const full = ink === "light" ? 1 : 0
  const toward = (parts: readonly number[], share: number) =>
    parts.map((part) => part + (full - part) * share)
  const shaded = toward(page, shadeShare)
  const under = brightness(shaded)
  const text = brightness(toward(shaded, quietShare))
  return (Math.max(under, text) + 0.05) / (Math.min(under, text) + 0.05)
}

export function quietInk(color: string, ink: PageInk): "dimmed" | "full" {
  const contrast = quietContrast(color, ink)
  return contrast !== null && contrast >= readable ? "dimmed" : "full"
}

export function stepTint(tint: PageTint, event: PageTintEvent): PageTint {
  if (event.kind === "gone") return tint.kind === "none" ? tint : noTint
  const ink = event.color === null ? null : inkOn(event.color)
  if (event.color !== null && ink !== null) {
    if (
      tint.kind === "tinted" &&
      tint.from === event.url &&
      tint.color === event.color &&
      tint.unanswered === 0
    )
      return tint
    return { kind: "tinted", from: event.url, color: event.color, ink, unanswered: 0 }
  }
  if (tint.kind === "none") return tint
  if (tint.from === event.url)
    return tint.unanswered === 0 ? tint : { ...tint, unanswered: 0 }
  if (event.cause === "page") return tint
  const unanswered = tint.unanswered + 1
  return unanswered >= heldReads ? noTint : { ...tint, unanswered }
}
