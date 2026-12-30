import { brightness, channels, inkOn, type Ink } from "../../../contrast"
import type { ReadCause } from "./page-reads"

export type PageTint =
  | { kind: "none" }
  | { kind: "tinted"; from: string; color: string; ink: Ink; unanswered: number }

export type PageTintEvent =
  { kind: "read"; url: string; color: string | null; cause: ReadCause } | { kind: "gone" }

export const noTint: PageTint = { kind: "none" }

export const heldReads = 3

export const readable = 4.5
export const quietShare = 0.72
export const shadeShare = 0.07

export function quietContrast(color: string, ink: Ink): number | null {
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

export function quietInk(color: string, ink: Ink): "dimmed" | "full" {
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
