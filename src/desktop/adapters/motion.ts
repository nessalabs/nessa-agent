export function motionToken(element: Element, name: string): string | null {
  const value = getComputedStyle(element).getPropertyValue(name).trim()
  return value === "" ? null : value
}

export function durationOf(value: string): number {
  const token = value.trim()
  const parsed = token.endsWith("ms")
    ? Number.parseFloat(token)
    : token.endsWith("s")
      ? Number.parseFloat(token) * 1000
      : Number.NaN
  return Number.isFinite(parsed) ? parsed : 0
}

export function durationToken(element: Element, name: string): number {
  return durationOf(getComputedStyle(element).getPropertyValue(name))
}

export function curveToken(element: Element, name: string): (t: number) => number {
  const match = /^cubic-bezier\(([^)]*)\)$/.exec(motionToken(element, name) ?? "")
  const points = match?.[1].split(",").map((part) => Number.parseFloat(part))
  if (!points || points.length !== 4 || points.some((point) => !Number.isFinite(point)))
    return (t) => t
  const [x1, y1, x2, y2] = points
  const along = (a: number, b: number, s: number) =>
    3 * a * s * (1 - s) ** 2 + 3 * b * s ** 2 * (1 - s) + s ** 3
  return (t) => {
    if (t <= 0) return 0
    if (t >= 1) return 1
    let low = 0
    let high = 1
    for (let step = 0; step < 24; step++) {
      const middle = (low + high) / 2
      if (along(x1, x2, middle) < t) low = middle
      else high = middle
    }
    return along(y1, y2, (low + high) / 2)
  }
}
