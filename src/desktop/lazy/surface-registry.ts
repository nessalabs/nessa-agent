import type { SurfaceLoad } from "./surface-load"

export interface Preloadable {
  readonly name: string
  readonly preload: () => Promise<void>
  readonly load: () => SurfaceLoad
}

const registered: Preloadable[] = []

export function registerSurface(surface: Preloadable) {
  registered.push(surface)
}

export function everySurface(): readonly Preloadable[] {
  return registered
}

export async function preloadInTurn(surfaces: readonly Preloadable[]): Promise<void> {
  for (const surface of surfaces) await surface.preload()
}
