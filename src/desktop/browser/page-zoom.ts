/** A browser's zoom steps, as Safari and Chrome step them. */
const steps = [0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3] as const

function nearest(factor: number): number {
  let at = 0
  for (let index = 1; index < steps.length; index++)
    if (Math.abs(steps[index] - factor) < Math.abs(steps[at] - factor)) at = index
  return at
}

export const pageZoom = {
  in(factor: number): number {
    return steps[Math.min(nearest(factor) + 1, steps.length - 1)]
  },
  out(factor: number): number {
    return steps[Math.max(nearest(factor) - 1, 0)]
  },
} as const

export function zoomLabel(factor: number): string {
  return `${Math.round(factor * 100)}%`
}
