export interface MountedVersion {
  readonly appId: string
  readonly digest: string | undefined
  readonly generation: number
}

export interface ListedApp {
  readonly pluginId: string
  readonly digest: string
}

export function unseenVersion(appId: string): MountedVersion {
  return { appId, digest: undefined, generation: 0 }
}

export function listedDigest(
  apps: readonly ListedApp[] | undefined,
  appId: string,
): string | undefined {
  return apps?.find((entry) => entry.pluginId === appId)?.digest
}

export function seeListedDigest(
  seen: MountedVersion,
  appId: string,
  listed: string | undefined,
): MountedVersion {
  if (seen.appId !== appId) return { appId, digest: listed, generation: 0 }
  if (listed === undefined || listed === seen.digest) return seen
  return {
    appId,
    digest: listed,
    generation: seen.digest === undefined ? seen.generation : seen.generation + 1,
  }
}
