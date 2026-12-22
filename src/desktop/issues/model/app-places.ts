export interface PlacedApp {
  readonly appId: string
  readonly mountedSidebar?: boolean
}

export interface HeldPlace {
  readonly appId: string
  readonly tabs: number
}

export function listedApps<A extends PlacedApp>(
  apps: readonly A[],
  held: readonly HeldPlace[],
): readonly A[] {
  const open = new Set(held.filter((place) => place.tabs > 0).map((place) => place.appId))
  return apps.filter((app) => app.mountedSidebar === true || open.has(app.appId))
}

export function placesEnded(
  apps: readonly PlacedApp[],
  held: readonly HeldPlace[],
): readonly string[] {
  const listed = new Set(listedApps(apps, held).map((app) => app.appId))
  return held.flatMap(({ appId }) => (listed.has(appId) ? [] : [appId]))
}
