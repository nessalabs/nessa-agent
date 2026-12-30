export type Ink = "light" | "dark"

const hex = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i

export function channels(color: string): number[] | null {
  const parts = hex.exec(color)
  return parts ? parts.slice(1).map((part) => parseInt(part, 16) / 255) : null
}

export function brightness(parts: readonly number[]): number {
  const [red, green, blue] = parts.map((share) => {
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4
  }) as [number, number, number]
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue
}

function luminance(color: string): number | null {
  const parts = channels(color)
  return parts && brightness(parts)
}

export function inkContrast(color: string, ink: Ink): number | null {
  const under = luminance(color)
  if (under === null) return null
  return ink === "light" ? 1.05 / (under + 0.05) : (under + 0.05) / 0.05
}

export function inkOn(color: string): Ink | null {
  const light = inkContrast(color, "light")
  const dark = inkContrast(color, "dark")
  if (light === null || dark === null) return null
  return light >= dark ? "light" : "dark"
}
