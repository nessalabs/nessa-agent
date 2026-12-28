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

function siteOf(url: string): string | null {
  return URL.canParse(url) ? new URL(url).origin : null
}

export function sameOrigin(a: string, b: string): boolean {
  const site = siteOf(a)
  return site !== null && site === siteOf(b)
}

export interface PageZoomStore {
  of(url: string): number
  remember(url: string, factor: number): void
  follow(listener: (site: string) => void): () => void
}

export function createPageZoom(): PageZoomStore {
  const siteZooms = new Map<string, number>()
  const followers = new Set<(site: string) => void>()

  return {
    of(url: string): number {
      const site = siteOf(url)
      return (site && siteZooms.get(site)) || 1
    },
    remember(url: string, factor: number): void {
      const site = siteOf(url)
      if (!site) return
      if (factor === 1) siteZooms.delete(site)
      else siteZooms.set(site, factor)
      for (const follow of [...followers]) follow(site)
    },
    follow(listener: (site: string) => void): () => void {
      followers.add(listener)
      return () => {
        followers.delete(listener)
      }
    },
  }
}
