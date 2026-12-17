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

/**
 * Per-site zoom, as browsers keep it: one factor per origin, for this run of
 * the app. A private tab reads it and never writes it.
 */
const siteZooms = new Map<string, number>()

function siteOf(url: string): string | null {
  return URL.canParse(url) ? new URL(url).origin : null
}

export function zoomOf(url: string): number {
  const site = siteOf(url)
  return (site && siteZooms.get(site)) || 1
}

const followers = new Set<(site: string) => void>()

export function rememberZoom(url: string, factor: number): void {
  const site = siteOf(url)
  if (!site) return
  if (factor === 1) siteZooms.delete(site)
  else siteZooms.set(site, factor)
  for (const follow of [...followers]) follow(site)
}

/** Every open page of a site follows a zoom set on any of them. */
export function followSiteZoom(follow: (site: string) => void): () => void {
  followers.add(follow)
  return () => {
    followers.delete(follow)
  }
}

export function sameSite(a: string, b: string): boolean {
  const site = siteOf(a)
  return site !== null && site === siteOf(b)
}
