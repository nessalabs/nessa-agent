export type PageInk = "light" | "dark"

export type PageTint =
  | { kind: "none" }
  | { kind: "tinted"; from: string; color: string; ink: PageInk; unanswered: number }

export type PageTintEvent =
  { kind: "read"; url: string; color: string | null } | { kind: "gone" }

export const noTint: PageTint = { kind: "none" }

export const heldReads = 3

const hex = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i

function luminance(color: string): number | null {
  const parts = hex.exec(color)
  if (!parts) return null
  const [red, green, blue] = parts.slice(1).map((part) => {
    const share = parseInt(part, 16) / 255
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4
  }) as [number, number, number]
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue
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
  const unanswered = tint.unanswered + 1
  return unanswered >= heldReads ? noTint : { ...tint, unanswered }
}
